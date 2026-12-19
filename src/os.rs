use crate::{host::wide, index, system};
use std::{
    ffi::OsString,
    fs,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
};
use windows::{
    core::{GUID, PCWSTR},
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Com::*, DataExchange::*, Memory::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
pub fn known(id: &GUID) -> PathBuf {
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) {
            let path = PathBuf::from(OsString::from_wide(p.as_wide()));
            CoTaskMemFree(Some(p.as_ptr().cast()));
            return path;
        }
        PathBuf::new()
    }
}
pub fn folders() -> [PathBuf; 5] {
    let doc = known(&FOLDERID_Documents);
    [
        known(&FOLDERID_Downloads),
        doc.clone(),
        known(&FOLDERID_Videos),
        doc.join("Codex"),
        known(&FOLDERID_LocalAppData),
    ]
}
pub fn select(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dlg.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR)
            .ok()?;
        dlg.Show(hwnd).ok()?;
        let p = dlg
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let path = PathBuf::from(OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.as_ptr().cast()));
        Some(path)
    }
}
pub fn open(path: &str) {
    unsafe {
        ShellExecuteW(
            None,
            windows::core::w!("open"),
            PCWSTR(wide(path).as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
pub fn reveal(p: &Path) {
    if p.exists() {
        let _ = std::process::Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("explorer.exe"),
        )
        .raw_arg(format!("/select,\"{}\"", p.display()))
        .spawn();
    }
}
use std::os::windows::process::CommandExt;
pub fn clipboard(hwnd: HWND, text: Option<&str>) -> String {
    unsafe {
        let mut s = String::new();
        if OpenClipboard(hwnd).is_ok() {
            if let Some(text) = text {
                let data = wide(text);
                if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, 2 * data.len()) {
                    let dst = GlobalLock(mem) as *mut u16;
                    if !dst.is_null() {
                        std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
                        let _ = GlobalUnlock(mem);
                        if EmptyClipboard().is_err() || SetClipboardData(13, HANDLE(mem.0)).is_err()
                        {
                            let _ = GlobalFree(mem);
                        }
                    } else {
                        let _ = GlobalFree(mem);
                    }
                }
            } else if let Ok(h) = GetClipboardData(13) {
                let mem = HGLOBAL(h.0);
                let ptr = GlobalLock(mem) as *const u16;
                if !ptr.is_null() {
                    let buf = std::slice::from_raw_parts(ptr, GlobalSize(mem) / 2);
                    s = String::from_utf16_lossy(
                        &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
                    );
                    let _ = GlobalUnlock(mem);
                }
            }
            let _ = CloseClipboard();
        }
        s
    }
}
#[derive(Default, Clone)]
pub struct Disk {
    pub path: PathBuf,
    pub free: u64,
    pub total: u64,
}
pub fn disk(p: &Path) -> Option<Disk> {
    unsafe {
        let mut total = 0;
        let mut free = 0;
        GetDiskFreeSpaceExW(
            PCWSTR(wide(p).as_ptr()),
            Some(&mut free),
            Some(&mut total),
            None,
        )
        .ok()?;
        Some(Disk {
            path: p.to_owned(),
            free,
            total,
        })
    }
}
pub fn drives() -> Vec<Disk> {
    unsafe {
        let set = GetLogicalDrives();
        (0..26)
            .filter_map(|i| {
                if (set >> i) & 1 == 0 {
                    return None;
                }
                let path = PathBuf::from(format!("{}:\\", (65 + i as u8) as char));
                if matches!(GetDriveTypeW(PCWSTR(wide(&path).as_ptr())), 2 | 3) {
                    disk(&path)
                } else {
                    None
                }
            })
            .collect()
    }
}
pub fn installed() -> Vec<(String, i64)> {
    let mut v = Vec::new();
    system::installed(|s, n| v.push((unsafe { PCWSTR(s).to_string().unwrap_or_default() }, n)));
    v.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    v
}
pub fn plans() -> Vec<(system::Guid, String)> {
    let mut a = system::Guid::default();
    let mut list = vec![];
    if system::plans(
        |i, name| list.push((*i, unsafe { PCWSTR(name).to_string().unwrap_or_default() })),
        &mut a,
    ) != 0
    {
        return vec![];
    }
    list.sort_by_key(|p| p.0 != a);
    if list.first().is_none_or(|p| p.0 != a) {
        list.clear()
    }
    list
}
pub fn path(i: &index::Item) -> PathBuf {
    PathBuf::from(OsString::from_wide(&i.path))
}
pub fn cutoff() -> i64 {
    (crate::stamp() / 100) as i64 + 116444736000000000 - 7 * 864000000000
}
pub fn valid(file: &index::Item, root: &Path) -> bool {
    let p = path(file);
    if !p.is_absolute()
        || !p.starts_with(root)
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    let Ok(meta) = p.symlink_metadata() else {
        return false;
    };
    meta.is_file()
        && meta.file_attributes() & 0x407 == 0
        && meta.file_size() == file.size as u64
        && file.size > 0
        && meta.last_write_time() == file.stamp as u64
        && file.stamp < cutoff()
        && p.ancestors().skip(1).all(|d| {
            d.symlink_metadata()
                .is_ok_and(|m| m.file_attributes() & 1024 == 0)
        })
}
pub fn recycle(file: &index::Item, root: &Path) -> bool {
    if !valid(file, root) {
        return false;
    }
    let p = path(file);
    let drive = p.ancestors().last().unwrap();
    unsafe {
        if GetDriveTypeW(PCWSTR(wide(drive).as_ptr())) != 3 {
            return false;
        }
        let result = (|| -> windows::core::Result<()> {
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(&p).as_ptr()), None)?;
            let parent = item.GetParent()?;
            let bin: IShellItem = SHCreateItemFromParsingName(
                windows::core::w!("::{645FF040-5081-101B-9F08-00AA002F954E}"),
                None,
            )?;
            let handler: ITransferSource = parent.BindToHandler(
                None,
                &GUID::from_u128(0xd5e346a1_f753_4932_b403_4574800e2498),
            )?;
            let _recycled = handler.RecycleItem(&item, &bin, 0)?;
            Ok(())
        })();
        result.is_ok()
            && matches!(fs::symlink_metadata(p),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
    }
}
pub fn date() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut u16);
    }
    let mut d = [0u16; 8];
    unsafe { GetLocalTime(d.as_mut_ptr()) }
    let days = [
        "Domingo",
        "Segunda-feira",
        "Terça-feira",
        "Quarta-feira",
        "Quinta-feira",
        "Sexta-feira",
        "Sábado",
    ];
    let months = [
        "",
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ];
    format!(
        "{}, {} de {}",
        days[d[2] as usize], d[3], months[d[1] as usize]
    )
}
pub fn save_cfg(
    file: &Path,
    dest: &Path,
    motion: bool,
    drive: &Path,
    opaque: bool,
) -> std::io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    fs::write(
        file,
        format!(
            "{}\r\n{}\r\n{}\r\n{}\r\n",
            dest.display(),
            motion as u8,
            drive.display(),
            opaque as u8
        ),
    )
}
