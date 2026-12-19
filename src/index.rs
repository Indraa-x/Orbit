//! Read-only index of logical file sizes. A scan owns one reusable UTF-16
//! path and one WIN32_FIND_DATAW. The UI only receives rows it displays.
use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    ptr::null_mut,
};

const MB: i64 = 1 << 20;
const SLASH: u16 = 92;
type Handle = *mut c_void;
type Progress<'a> = &'a dyn Fn(u64) -> i32;

#[repr(C)]
struct Data {
    attr: u32,
    created: [u32; 2],
    access: [u32; 2],
    write: [u32; 2],
    high: u32,
    low: u32,
    reserved: [u32; 2],
    name: [u16; 260],
    alt: [u16; 14],
}
#[link(name = "kernel32")]
extern "system" {
    fn FindFirstFileExW(
        path: *const u16,
        level: i32,
        data: *mut Data,
        op: i32,
        filter: Handle,
        flags: u32,
    ) -> Handle;
    fn FindNextFileW(h: Handle, data: *mut Data) -> i32;
    fn FindClose(h: Handle) -> i32;
    fn GetLastError() -> u32;
    fn FindStringOrdinal(
        flags: u32,
        src: *const u16,
        n: i32,
        sub: *const u16,
        m: i32,
        ignore: i32,
    ) -> i32;
}
struct Search(Handle);
impl Drop for Search {
    fn drop(&mut self) {
        unsafe {
            FindClose(self.0);
        }
    }
}

pub fn kind(name: &[u16]) -> i32 {
    let ext = match name
        .iter()
        .rposition(|&ch| ch == 46)
        .map(|pos| &name[pos + 1..])
    {
        Some(ext) if ext.len() <= 5 => ext,
        _ => return 5,
    };
    let mut lower = [0u8; 5];
    for (dst, &c) in lower.iter_mut().zip(ext) {
        if c > 127 {
            return 5;
        }
        *dst = (c as u8).to_ascii_lowercase();
    }
    match &lower[..ext.len()] {
        b"mp4" | b"mov" | b"webm" | b"mkv" | b"avi" | b"m4v" | b"wmv" | b"ts" | b"mpg" => 0,
        b"iso" | b"zip" | b"7z" | b"rar" | b"tar" | b"gz" | b"img" | b"nup" | b"pkg" | b"vhd"
        | b"vhdx" => 1,
        b"png" | b"jpg" | b"jpeg" | b"gif" | b"webp" | b"heic" | b"tif" | b"tiff" | b"psd"
        | b"bmp" | b"raw" => 2,
        b"exe" | b"msi" | b"dll" | b"sys" | b"cab" | b"msix" | b"appx" => 3,
        b"mp3" | b"wav" | b"m4a" | b"ogg" | b"flac" | b"aac" | b"opus" => 4,
        _ => 5,
    }
}
#[derive(Default)]
#[repr(C)]
pub struct Summary {
    pub count: u64,
    pub skipped: u64,
    pub links: u64,
    pub totals: [i64; 6],
}
#[derive(Debug, Clone)]
pub struct Item {
    pub path: Box<[u16]>,
    pub size: i64,
    pub stamp: i64,
    pub prior: i64,
    pub category: i32,
    pub dir: bool,
    pub direct: bool,
}
pub struct Index {
    pub rows: Vec<Item>,
}
#[derive(Default)]
struct Bucket {
    rows: Vec<Item>,
    cut: i64,
}
impl Bucket {
    fn trim(&mut self) {
        self.rows
            .sort_unstable_by_key(|i| std::cmp::Reverse(i.size));
        self.rows.truncate(100);
        if self.rows.len() == 100 {
            self.cut = self.rows[99].size
        }
    }
}
struct Walker<'a> {
    info: Box<Data>,
    path: Vec<u16>,
    skip: usize,
    buckets: [Bucket; 6],
    rows: Vec<Item>,
    stats: &'a mut Summary,
    progress: Progress<'a>,
    cutoff: i64,
}
impl Walker<'_> {
    fn keep(&mut self, direct: bool, dir: bool, size: i64, stamp: i64, category: i32) {
        let small = self.cutoff == 0 && !direct && size < MB;
        if small && (dir || size <= self.buckets[category as usize].cut) {
            return;
        }
        let item = Item {
            path: self.path[self.skip..].into(),
            size,
            stamp,
            prior: -1,
            category,
            dir,
            direct,
        };
        if small {
            let b = &mut self.buckets[category as usize];
            b.rows.push(item);
            if b.rows.len() == 256 {
                b.trim()
            }
        } else {
            self.rows.push(item)
        }
    }
    fn walk(&mut self, depth: u32) -> Result<i64, ()> {
        if (self.progress)(self.stats.count) != 0 {
            return Err(());
        }
        if depth > 240 {
            self.stats.skipped += 1;
            return Ok(0);
        }
        let base = self.path.len();
        if self.path.last() != Some(&SLASH) {
            self.path.push(SLASH)
        }
        let prefix = self.path.len();
        self.path.extend([42, 0]);
        let h =
            unsafe { FindFirstFileExW(self.path.as_ptr(), 1, &mut *self.info, 0, null_mut(), 2) };
        if h as isize == -1 {
            if unsafe { GetLastError() } != 2 {
                self.stats.skipped += 1
            }
            self.path.truncate(base);
            return Ok(0);
        }
        let search = Search(h);
        let mut sum = 0;
        loop {
            let attr = self.info.attr;
            let name =
                &self.info.name[..self.info.name.iter().position(|&c| c == 0).unwrap_or(260)];
            if name != [46] && name != [46, 46] {
                if attr & 0x400 != 0 {
                    self.stats.links += 1
                } else {
                    self.path.truncate(prefix);
                    self.path.extend_from_slice(name);
                    if attr & 16 != 0 {
                        let n = self.walk(depth + 1)?;
                        sum += n;
                        if self.cutoff == 0 {
                            self.keep(depth == 0, true, n, 0, -1)
                        }
                    } else {
                        self.stats.count += 1;
                        if self.stats.count & 511 == 0 && (self.progress)(self.stats.count) != 0 {
                            return Err(());
                        }
                        let n = ((self.info.high as i64) << 32) | self.info.low as i64;
                        let stamp = ((self.info.write[1] as i64) << 32) | self.info.write[0] as i64;
                        sum += n;
                        if self.cutoff == 0 {
                            let k = kind(name);
                            self.stats.totals[k as usize] += n;
                            self.keep(depth == 0, false, n, stamp, k);
                        } else if stamp < self.cutoff && n > 0 && attr & 7 == 0 {
                            self.keep(depth == 0, false, n, stamp, kind(name));
                        }
                    }
                }
            }
            if unsafe { FindNextFileW(search.0, &mut *self.info) } == 0 {
                if unsafe { GetLastError() } != 18 {
                    self.stats.skipped += 1
                }
                break;
            }
        }
        self.path.truncate(base);
        Ok(sum)
    }
}
pub fn build<'a>(
    root: &[u16],
    cutoff: i64,
    progress: Progress<'a>,
    stats: &mut Summary,
    previous: Option<&Index>,
) -> Option<Index> {
    let unc = root.starts_with(&[SLASH, SLASH]);
    let prefix = if unc { r"\\?\UNC\" } else { r"\\?\" };
    let mut path: Vec<_> = prefix.encode_utf16().collect();
    let skip = path.len() - if unc { 2 } else { 0 };
    path.extend_from_slice(&root[if unc { 2 } else { 0 }..]);
    // Restore the two leading separators of UNC paths after enumeration.
    let mut walker = Walker {
        path,
        skip,
        stats,
        progress,
        cutoff,
        rows: Vec::new(),
        info: Box::new(unsafe { std::mem::zeroed() }),
        buckets: Default::default(),
    };
    walker.walk(0).ok()?;
    let mut rows = walker.rows;
    for mut b in walker.buckets {
        b.trim();
        rows.extend(b.rows)
    }
    if unc {
        for row in &mut rows {
            row.path[0] = SLASH;
            row.path[1] = SLASH
        }
    }
    rows.sort_unstable_by(|a, b| b.size.cmp(&a.size).then(a.path.len().cmp(&b.path.len())));
    if let Some(old) = previous {
        let sizes: HashMap<&[u16], i64> =
            old.rows.iter().map(|r| (r.path.as_ref(), r.size)).collect();
        for row in &mut rows {
            if let Some(size) = sizes.get(row.path.as_ref()) {
                row.prior = *size
            }
        }
    }
    if progress(stats.count) != 0 {
        return None;
    }
    Some(Index { rows })
}

fn contains(path: &[u16], query: &[u16]) -> bool {
    query.is_empty()
        || (path.len() >= query.len()
            && unsafe {
                FindStringOrdinal(
                    0x00400000,
                    path.as_ptr(),
                    path.len() as i32,
                    query.as_ptr(),
                    query.len() as i32,
                    1,
                ) >= 0
            })
}
fn hide(path: &[u16], user: &[u16]) -> bool {
    let name = path.rsplit(|&c| c == SLASH).next().unwrap_or_default();
    if name.len() == user.len() && contains(name, user) {
        return true;
    }
    [
        "Users",
        "Program Files",
        "Program Files (x86)",
        "ProgramData",
        "AppData",
        "Local",
        "Roaming",
        "LocalLow",
        "Documents",
        "Desktop",
        "Downloads",
        "Steam",
        "steamapps",
        "common",
        "Recomp Library",
        "Packages",
        "Programs",
        "XboxGames",
    ]
    .iter()
    .any(|s| {
        s.len() == name.len()
            && s.bytes()
                .zip(name)
                .all(|(a, &c)| c < 128 && a.eq_ignore_ascii_case(&(c as u8)))
    })
}
impl Index {
    pub fn rank(
        &self,
        mode: i32,
        category: i32,
        limit: i32,
        query: &[u16],
        user: &[u16],
        mut emit: impl FnMut(&Item),
    ) {
        let mut groups = HashSet::<&[u16]>::new();
        let mut shown = 0;
        for item in &self.rows {
            if shown >= limit {
                break;
            }
            if (category >= 0 && item.category != category)
                || (mode == 1 && item.dir)
                || (mode == 2 && !item.dir)
                || (mode == 3 && !item.direct)
                || !contains(&item.path, query)
            {
                continue;
            }
            if mode == 0 || mode == 2 {
                if mode == 0 && item.dir && query.is_empty() && hide(&item.path, user) {
                    continue;
                }
                if !groups.is_empty()
                    && item
                        .path
                        .iter()
                        .enumerate()
                        .rev()
                        .any(|(i, &c)| c == SLASH && groups.contains(&item.path[..i]))
                {
                    continue;
                }
                if item.dir {
                    groups.insert(&item.path);
                }
            }
            emit(item);
            shown += 1;
        }
    }
}
#[cfg(test)]
mod tests;
