//! Read installed software and power schemes directly from Windows.
//! No registry writes. Activation is a separate path reached only after confirmation.
use crate::host::wide;
use std::{
    collections::HashSet,
    ptr::{null, null_mut},
};

type Key = isize;
const HKLM: Key = 0x80000002u32 as i32 as isize;
const HKCU: Key = 0x80000001u32 as i32 as isize;
#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: Key, sub: *const u16, options: u32, access: u32, out: *mut Key) -> i32;
    fn RegCloseKey(key: Key) -> i32;
    fn RegEnumKeyExW(
        key: Key,
        index: u32,
        name: *mut u16,
        size: *mut u32,
        reserved: *mut u32,
        class: *mut u16,
        class_size: *mut u32,
        time: *mut u64,
    ) -> i32;
    fn RegGetValueW(
        key: Key,
        sub: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut u16,
        size: *mut u32,
    ) -> i32;
}
struct Registry(Key);
impl Registry {
    fn open(root: Key, path: &[u16]) -> Option<Self> {
        let mut k = 0;
        let status = unsafe { RegOpenKeyExW(root, path.as_ptr(), 0, 0x20019, &mut k) };
        if status == 0 {
            Some(Self(k))
        } else {
            None
        }
    }
    fn read(&self, name: &[u16], data: &mut [u16]) -> Option<String> {
        let mut size = std::mem::size_of_val(data) as u32;
        let mut kind = 0;
        if unsafe {
            RegGetValueW(
                self.0,
                null(),
                name.as_ptr(),
                0x5e,
                &mut kind,
                data.as_mut_ptr(),
                &mut size,
            )
        } != 0
        {
            return None;
        }
        match kind {
            1 | 2 => Some(
                String::from_utf16_lossy(&data[..size as usize / 2])
                    .trim_end_matches('\0')
                    .to_owned(),
            ),
            4 if size == 4 => Some(((data[0] as i32) | ((data[1] as i32) << 16)).to_string()),
            11 if size == 8 => Some(
                data[..4]
                    .iter()
                    .rev()
                    .fold(0i64, |acc, &part| (acc << 16) | part as i64)
                    .to_string(),
            ),
            _ => None,
        }
    }
}
impl Drop for Registry {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

pub fn installed(mut emit: impl FnMut(*const u16, i64)) {
    let [display, system, size] = ["DisplayName", "SystemComponent", "EstimatedSize"].map(wide);
    let mut seen = HashSet::new();
    let mut buf = vec![0u16; 32768];
    for hive in [HKLM, HKCU] {
        for path in [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Some(top) = Registry::open(hive, &wide(path)) else {
                continue;
            };
            for i in 0..u32::MAX {
                let mut key = [0u16; 256];
                let mut length = 256;
                if unsafe {
                    RegEnumKeyExW(
                        top.0,
                        i,
                        key.as_mut_ptr(),
                        &mut length,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    )
                } != 0
                {
                    break;
                }
                let Some(entry) = Registry::open(top.0, &key) else {
                    continue;
                };
                let Some(name) = entry.read(&display, &mut buf) else {
                    continue;
                };
                if name.trim().is_empty()
                    || entry.read(&system, &mut buf).as_deref() == Some("1")
                    || seen.contains(&name)
                {
                    continue;
                }
                let kb = entry
                    .read(&size, &mut buf)
                    .and_then(|n| n.trim().parse::<i64>().ok())
                    .filter(|n| (0..=1 << 40).contains(n))
                    .unwrap_or(0);
                emit(wide(&name).as_ptr(), kb * 1024);
                seen.insert(name);
            }
        }
    }
}
#[repr(C)]
#[derive(Default, PartialEq, Eq, Copy, Clone)]
pub struct Guid(u32, u16, u16, [u8; 8]);
type Enumerate =
    unsafe extern "system" fn(Key, *const Guid, *const Guid, u32, u32, *mut Guid, *mut u32) -> u32;
type Current = unsafe extern "system" fn(Key, *mut *mut Guid) -> u32;
type Name = unsafe extern "system" fn(
    Key,
    *const Guid,
    *const Guid,
    *const Guid,
    *mut u16,
    *mut u32,
) -> u32;
type Activate = unsafe extern "system" fn(Key, *const Guid) -> u32;
struct Power {
    list: Enumerate,
    current: Current,
    name: Name,
    activate: Activate,
}
fn power() -> Option<&'static Power> {
    use crate::host::{GetProcAddress, LoadLibraryExW};
    use std::sync::OnceLock;
    static POWER: OnceLock<Option<Power>> = OnceLock::new();
    POWER
        .get_or_init(|| unsafe {
            let m = LoadLibraryExW(wide("powrprof.dll").as_ptr(), null_mut(), 0x800);
            if m.is_null() {
                return None;
            }
            let func = |name: &std::ffi::CStr| {
                let p = GetProcAddress(m, name.as_ptr().cast());
                (!p.is_null()).then_some(p)
            };
            Some(Power {
                list: std::mem::transmute::<_, Enumerate>(func(c"PowerEnumerate")?),
                current: std::mem::transmute::<_, Current>(func(c"PowerGetActiveScheme")?),
                name: std::mem::transmute::<_, Name>(func(c"PowerReadFriendlyName")?),
                activate: std::mem::transmute::<_, Activate>(func(c"PowerSetActiveScheme")?),
            })
        })
        .as_ref()
}
#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(mem: *mut Guid) -> *mut Guid;
}
pub fn plans(mut emit: impl FnMut(&Guid, *const u16), active: &mut Guid) -> u32 {
    let Some(api) = power() else { return 127 };
    let mut ptr = null_mut();
    let status = unsafe { (api.current)(0, &mut ptr) };
    if status != 0 {
        return status;
    }
    if ptr.is_null() {
        return 13;
    }
    unsafe {
        *active = *ptr;
        LocalFree(ptr);
    }
    let mut buf = vec![0u16; 32768];
    for i in 0..u32::MAX {
        let mut id = Guid::default();
        let mut length = 16;
        let status = unsafe { (api.list)(0, null(), null(), 16, i, &mut id, &mut length) };
        if status == 259 {
            return 0;
        }
        if status != 0 {
            return status;
        }
        let mut len = 65534;
        if unsafe { (api.name)(0, &id, null(), null(), buf.as_mut_ptr(), &mut len) } == 0 {
            buf[len as usize / 2] = 0;
            emit(&id, buf.as_ptr());
        }
    }
    0
}
pub extern "system" fn activate(id: &Guid) -> u32 {
    if *id == Guid::default() {
        return 87;
    }
    let Some(api) = power() else { return 127 };
    unsafe { (api.activate)(0, id) }
}

#[cfg(any(test, feature = "checks"))]
pub fn test_scheme(i: u32) -> Guid {
    Guid(i, 0, 0, [0; 8])
}
