//! Copy only the hash-verified media payloads, icon, manifest and version.
//! The source PE is opened as data and never executed.
use sha2::{Digest, Sha256};
use std::{env, ffi::c_void, fs, os::windows::ffi::OsStrExt, path::Path};
type Ptr = *mut c_void;
#[link(name = "kernel32")]
extern "system" {
    fn BeginUpdateResourceW(p: *const u16, clear: i32) -> Ptr;
    fn UpdateResourceW(h: Ptr, kind: usize, id: usize, lang: u16, p: *const u8, size: u32) -> i32;
    fn EndUpdateResourceW(h: Ptr, discard: i32) -> i32;
    fn LoadLibraryExW(name: *const u16, file: usize, flags: u32) -> Ptr;
    fn FindResourceW(h: Ptr, id: usize, kind: usize) -> Ptr;
    fn LoadResource(h: Ptr, r: Ptr) -> Ptr;
    fn LockResource(h: Ptr) -> *const u8;
    fn SizeofResource(h: Ptr, r: Ptr) -> u32;
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
fn main() {
    let dir = env::current_exe().unwrap().parent().unwrap().to_owned();
    let dest = dir.join("Orbit-2.0.0-alpha.10.exe");
    let version = version_info();
    let ico = include_bytes!("../../assets/Orbit.ico");
    let mut group = ico[..6].to_vec();
    let mut data: Vec<(usize, usize, &[u8])> = vec![
        (16, 1, &version),
        (24, 1, include_bytes!("../../assets/app.manifest")),
    ];
    for i in 0..ico[4] as usize {
        let ent = &ico[6 + 16 * i..];
        let n = u32::from_le_bytes(ent[8..12].try_into().unwrap()) as usize;
        let p = u32::from_le_bytes(ent[12..16].try_into().unwrap()) as usize;
        data.push((3, i + 1, &ico[p..p + n]));
        group.extend(&ent[..12]);
        group.extend(((i + 1) as u16).to_le_bytes());
    }
    data.push((14, 1, &group));
    unsafe {
        if let Some(p) = env::args_os().nth(1) {
            let source = fs::canonicalize(p).unwrap();
            assert_ne!(source, dest);
            let h = LoadLibraryExW(wide(&source).as_ptr(), 0, 2);
            assert!(!h.is_null());
            for (i, line) in include_str!("../../assets/Packages.txt")
                .lines()
                .enumerate()
            {
                let id = 101 + i;
                let res = FindResourceW(h, id, 10);
                assert!(!res.is_null());
                let p = LockResource(LoadResource(h, res));
                assert!(!p.is_null());
                let bytes = std::slice::from_raw_parts(p, SizeofResource(h, res) as usize);
                assert_eq!(
                    format!("{:x}", Sha256::digest(bytes)),
                    line.split('|').nth(1).unwrap()
                );
                data.push((10, id, bytes))
            }
        }
        fs::copy(dir.join("orbit.exe"), &dest).unwrap();
        let handle = BeginUpdateResourceW(wide(&dest).as_ptr(), 1);
        assert!(!handle.is_null());
        for (ty, id, blob) in data {
            assert_ne!(
                UpdateResourceW(handle, ty, id, 0, blob.as_ptr(), blob.len() as u32),
                0
            )
        }
        assert_ne!(EndUpdateResourceW(handle, 0), 0)
    }
    println!("{}", dest.display())
}

// Encode VS_VERSION_INFO without invoking a managed resource compiler.
fn version_info() -> Vec<u8> {
    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    }
    fn align(b: &mut Vec<u8>) {
        while b.len() % 4 != 0 {
            b.push(0)
        }
    }
    fn block(key: &str, is_text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0u8; 2];
        let n = if is_text {
            value.len() / 2
        } else {
            value.len()
        };
        b.extend((n as u16).to_le_bytes());
        b.extend((is_text as u16).to_le_bytes());
        b.extend(wide(key));
        align(&mut b);
        b.extend(value);
        for child in children {
            align(&mut b);
            b.extend(child)
        }
        let len = b.len() as u16;
        b[..2].copy_from_slice(&len.to_le_bytes());
        b
    }
    let v = env!("CARGO_PKG_VERSION");
    let values = [
        ("ProductName", "Orbit"),
        ("FileDescription", "Orbit"),
        ("InternalName", "Orbit"),
        ("OriginalFilename", "Orbit-2.0.0-alpha.10.exe"),
        ("FileVersion", "2.0.0.0"),
        ("ProductVersion", v),
    ];
    let strings: Vec<_> = values
        .into_iter()
        .map(|(k, v)| block(k, true, &wide(v), &[]))
        .collect();
    let info = block(
        "StringFileInfo",
        true,
        &[],
        &[block("041604B0", true, &[], &strings)],
    );
    let lang = block(
        "VarFileInfo",
        true,
        &[],
        &[block("Translation", false, &[0x16, 0x04, 0xb0, 0x04], &[])],
    );
    let fixed: Vec<u8> = [
        0xfeef04bdu32,
        0x10000,
        0x20000,
        0,
        0x20000,
        0,
        0x3f,
        2,
        0x40004,
        1,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    block("VS_VERSION_INFO", false, &fixed, &[info, lang])
}
