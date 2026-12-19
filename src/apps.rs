//! Local assistant routing and application catalog. A request only opens
//! a view. WinGet is called separately after the existing consent dialog.

use std::{os::windows::process::CommandExt, path::PathBuf, process::Command, sync::OnceLock};

pub const CATALOG: &str = include_str!("catalog.txt");
fn apps() -> &'static [(usize, String)] {
    static NAMES: OnceLock<Vec<(usize, String)>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names: Vec<_> = CATALOG
            .lines()
            .enumerate()
            .map(|(i, line)| (i, line.split('|').nth(1).unwrap().to_lowercase()))
            .collect();
        names.sort_by_key(|(_, s)| std::cmp::Reverse(s.len()));
        names
    })
}
fn word(s: &str, sub: &str) -> bool {
    fn valid(c: char) -> bool {
        !c.is_alphanumeric() && c != '_'
    }
    s.match_indices(sub).any(|(p, _)| {
        s[..p].chars().next_back().is_none_or(valid)
            && s[p + sub.len()..].chars().next().is_none_or(valid)
    })
}
#[derive(Default, Debug)]
#[repr(C)]
pub struct Route {
    pub action: i32,
    pub app: i32,
    pub limit: i32,
    pub root: i32,
    pub mode: i32,
}
pub fn route(s: &str) -> Route {
    let mut r = Route {
        app: -1,
        ..Route::default()
    };
    let has = |keys: &[&str]| keys.iter().any(|k| s.contains(k));
    if s.is_empty() {
        return r;
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        r.action = 1;
        return r;
    }
    if has(&["instalar", "baixar"]) {
        if let Some((i, _)) = apps().iter().find(|(_, n)| n.len() >= 3 && s.contains(n)) {
            r.app = *i as i32;
            r.action = 2;
            return r;
        }
    }
    r.action = if has(&[
        "apagar",
        "excluir",
        "deletar",
        "energia",
        "desempenho",
        "limpar",
        "limpeza",
        "otimiz",
        "temporario",
        "inicializ",
    ]) {
        3
    } else if has(&["memoria", "cpu", "processador"]) || word(s, "ram") {
        4
    } else if has(&["livre", "disponivel", "quanto espaco", "capacidade"]) {
        5
    } else if has(&["youtube", "video", "mp3", "download", "link"])
        && !has(&["pasta", "pesad", "espaco", "arquiv", "ocupa"])
    {
        6
    } else if has(&["instalado", "apps pesados", "programas pesados"]) {
        7
    } else if has(&[
        "arquiv",
        "pastas",
        "pesad",
        "espaco",
        "armazenamento",
        "disco",
        "analis",
        "ocupa",
        "maiores",
        "codex",
    ]) {
        r.limit = if s.contains("100") { 100 } else { 20 };
        r.root = if s.contains("downloads") {
            2
        } else if s.contains("codex") {
            1
        } else {
            0
        };
        r.mode = match (s.contains("arquiv"), s.contains("pastas")) {
            (true, false) => 1,
            _ if r.root != 0 => 3,
            (false, true) => 2,
            _ => 0,
        };
        8
    } else if has(&["prefer", "configura"]) {
        9
    } else if let Some((i, _)) = apps().iter().find(|(_, name)| word(s, name)) {
        r.app = *i as i32;
        2
    } else if has(&["instalar", "baixar", "app", "programa"]) {
        2
    } else {
        10
    };
    r
}
fn install_id(i: i32) -> Option<&'static str> {
    CATALOG.lines().nth(i.try_into().ok()?)?.split('|').nth(2)
}
pub extern "system" fn install(index: i32, code: &mut i32) -> i32 {
    let Some(id) = install_id(index) else {
        return 87;
    };
    let (Some(local), Some(win)) = (
        std::env::var_os("LOCALAPPDATA"),
        std::env::var_os("SystemRoot"),
    ) else {
        return 2;
    };
    let result = Command::new(PathBuf::from(local).join(r"Microsoft\WindowsApps\winget.exe"))
        .creation_flags(0x08000000)
        .current_dir(PathBuf::from(win).join("System32"))
        .args([
            "install",
            "--id",
            id,
            "--exact",
            "--source",
            "winget",
            "--accept-source-agreements",
            "--accept-package-agreements",
            "--disable-interactivity",
        ])
        .status();
    match result {
        Ok(status) => {
            *code = status.code().unwrap_or(-1);
            0
        }
        Err(e) => e.raw_os_error().unwrap_or(2),
    }
}
#[test]
fn assistant() {
    assert_eq!(apps().len(), 107);
    assert!(install_id(-1).is_none() && install_id(107).is_none());
    assert_eq!(route("qual o uso de ram?").action, 4);
    assert_eq!(route("quais programas pesados estao instalados?").action, 7);
    assert_eq!(route("https://exemplo.com/steam").action, 1);
    let r = route("100 arquivos pesados em downloads");
    assert_eq!((r.action, r.root, r.mode, r.limit), (8, 2, 1, 100));
    let hit = route("quero instalar roblox studio");
    assert!(CATALOG
        .lines()
        .nth(hit.app as usize)
        .unwrap()
        .contains("|Roblox Studio|"));
}
