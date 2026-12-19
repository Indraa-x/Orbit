use std::{
    ffi::{c_void, OsStr},
    os::windows::ffi::OsStrExt,
    ptr::null_mut,
};
type Ptr = *mut c_void;
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

#[link(name = "kernel32")]
extern "system" {
    fn FindResourceW(module: Ptr, name: usize, kind: usize) -> Ptr;
    fn SizeofResource(module: Ptr, res: Ptr) -> u32;
    fn LoadResource(module: Ptr, res: Ptr) -> Ptr;
    fn LockResource(handle: Ptr) -> *const u8;
    pub(crate) fn LoadLibraryExW(name: *const u16, file: Ptr, flags: u32) -> Ptr;
    pub(crate) fn GetProcAddress(module: Ptr, name: *const u8) -> Ptr;
}
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: Ptr, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

pub fn alert(text: &str) {
    unsafe {
        MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Orbit").as_ptr(), 16);
    }
}

// Resources are read-only PE sections. Payloads are paged in only on demand.
pub fn resource(id: usize) -> Option<&'static [u8]> {
    unsafe {
        let res = FindResourceW(null_mut(), id, 10);
        if res.is_null() {
            return None;
        }
        let len = SizeofResource(null_mut(), res);
        let data = LockResource(LoadResource(null_mut(), res));
        if data.is_null() || len == 0 {
            return None;
        }
        Some(std::slice::from_raw_parts(data, len as usize))
    }
}
