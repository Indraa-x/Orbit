use super::*;
use std::{fs, os::windows::ffi::OsStrExt};
fn ok(_: u64) -> i32 {
    0
}
fn cancel(_: u64) -> i32 {
    1
}
#[test]
fn unicode_grouping_refresh_limit_and_cancellation() {
    let path = std::env::temp_dir().join(format!(
        "orbit-index-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let child = path.join("café");
    fs::create_dir(&child).unwrap();
    let bin = child.join("áudio.MP3");
    fs::File::create(&bin)
        .unwrap()
        .set_len(2 * MB as u64)
        .unwrap();
    let link = path.join("link");
    let linked = std::os::windows::fs::symlink_file(&bin, &link).is_ok();
    fs::write(path.join("index.txt"), b"test").unwrap();
    for i in 1..=275 {
        fs::write(child.join(format!("f{i}.png")), vec![0u8; i]).unwrap()
    }
    let root: Vec<_> = path.as_os_str().encode_wide().collect();
    let mut stats = Summary::default();
    let old = build(&root, 0, &ok, &mut stats, None).unwrap();
    assert_eq!(stats.count, 277);
    assert_eq!(stats.links, linked as u64);
    assert_eq!(stats.totals, [0, 0, 37950, 0, 2 * MB, 4]);
    assert_eq!(old.rows.len(), 103);
    let mut visible = vec![];
    old.rank(0, -1, 20, &[], &[], |item| visible.push(item.size));
    assert_eq!(visible, vec![2 * MB + 37950, 4]);
    visible.clear();
    old.rank(1, 2, 150, &[], &[], |item| visible.push(item.size));
    assert_eq!(visible.len(), 100);
    assert_eq!(visible[99], 176);
    let q: Vec<_> = "ÁUDIO".encode_utf16().collect();
    visible.clear();
    old.rank(1, 4, 2, &q, &[], |i| visible.push(i.size));
    assert_eq!(visible.len(), 1);
    fs::File::create(&bin)
        .unwrap()
        .set_len(3 * MB as u64)
        .unwrap();
    let refreshed = build(&root, 0, &ok, &mut Summary::default(), Some(&old)).unwrap();
    assert_eq!(refreshed.rows[1].prior, 2 * MB);
    assert!(build(&root, 0, &cancel, &mut Summary::default(), None).is_none());
    if linked {
        fs::remove_file(link).unwrap()
    }
    for i in 1..=275 {
        fs::remove_file(child.join(format!("f{i}.png"))).unwrap()
    }
    fs::remove_file(path.join("index.txt")).unwrap();
    fs::remove_file(bin).unwrap();
    fs::remove_dir(child).unwrap();
    fs::remove_dir(path).unwrap();
}
#[test]
fn checks_extensions_and_container_names() {
    let to_wide = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    assert_eq!(kind(&to_wide("Photo.JpEG")), 2);
    assert_eq!(kind(&to_wide("sample.tar.GZ")), 1);
    assert_eq!(kind(&to_wide("test.🐈")), 5);
    assert!(hide(&to_wide(r"C:\Program Files"), &[]));
    assert!(hide(&to_wide(r"C:\Users\Carol"), &to_wide("carol")));
}
