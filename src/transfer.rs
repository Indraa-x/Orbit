use crate::{
    host::{resource, wide},
    media,
    progress::{Transfer, Update},
};
use sha2::{Digest, Sha256};
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{self, Cursor, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr::null,
    time::Instant,
};
use url::Url;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type H = *mut c_void;
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, p: *const u16, b: *const u16, flags: u32) -> H;
    fn WinHttpConnect(session: H, host: *const u16, port: u16, res: u32) -> H;
    fn WinHttpOpenRequest(
        server: H,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> H;
    fn WinHttpSendRequest(
        req: H,
        h: *const u16,
        n: u32,
        data: usize,
        size: u32,
        total: u32,
        ctx: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(req: H, res: usize) -> i32;
    fn WinHttpQueryHeaders(
        req: H,
        level: u32,
        key: *const u16,
        dst: *mut c_void,
        size: *mut u32,
        i: usize,
    ) -> i32;
    fn WinHttpReadData(req: H, buf: *mut u8, n: u32, got: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: H) -> i32;
    fn WinHttpSetTimeouts(h: H, a: i32, b: i32, c: i32, d: i32) -> i32;
}
struct Web(H);
impl Drop for Web {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn web(h: H) -> io::Result<Web> {
    if h.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(Web(h))
    }
}
fn ok(n: i32) -> io::Result<()> {
    if n == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn parse(s: &str) -> Result<Url> {
    let u = Url::parse(s.trim())?;
    if !matches!(u.scheme(), "http" | "https")
        || !u.has_host()
        || u.password().is_some()
        || !u.username().is_empty()
        || s.contains('"')
        || s.chars().any(char::is_control)
    {
        return Err("Informe um endereço HTTP ou HTTPS válido.".into());
    }
    Ok(u)
}
fn fetch(
    u: &Url,
    mut dest: impl Write,
    limit: u64,
    send: &dyn Fn(Update),
    stop: &dyn Fn() -> bool,
) -> Result<()> {
    unsafe {
        let session = web(WinHttpOpen(
            wide("OrbitPC/2.0.0").as_ptr(),
            4,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10000, 15000, 15000, 30000);
        let server = web(WinHttpConnect(
            session.0,
            wide(u.host_str().ok_or("URL inválida")?).as_ptr(),
            u.port_or_known_default().unwrap(),
            0,
        ))?;
        let path = &u[url::Position::BeforePath..url::Position::AfterQuery];
        let req = web(WinHttpOpenRequest(
            server.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            if u.scheme() == "https" { 0x800000 } else { 0 },
        ))?;
        ok(WinHttpSendRequest(req.0, null(), 0, 0, 0, 0, 0))?;
        ok(WinHttpReceiveResponse(req.0, 0))?;
        let mut code = 0u32;
        ok(WinHttpQueryHeaders(
            req.0,
            19 | 0x20000000,
            null(),
            (&mut code as *mut u32).cast(),
            &mut 4,
            0,
        ))?;
        if !(200..300).contains(&code) {
            return Err(format!("HTTP {code}").into());
        }
        let mut hdr = [0u16; 32];
        let mut len = 64;
        let total =
            if WinHttpQueryHeaders(req.0, 5, null(), hdr.as_mut_ptr().cast(), &mut len, 0) != 0 {
                String::from_utf16_lossy(&hdr[..len as usize / 2])
                    .trim_end_matches('\0')
                    .parse()
                    .unwrap_or(0u64)
            } else {
                0
            };
        let mut buf = vec![0u8; 81920];
        let mut got = 0u64;
        let start = Instant::now();
        let mut stamp = start;
        loop {
            if stop() {
                return Err("Cancelado".into());
            }
            let mut n = 0;
            ok(WinHttpReadData(
                req.0,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut n,
            ))?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > limit {
                return Err("Resposta maior que o limite.".into());
            }
            dest.write_all(&buf[..n as usize])?;
            if stamp.elapsed().as_millis() >= 240 {
                send(Update::Bytes(Transfer::direct(
                    got,
                    total,
                    start.elapsed().as_secs_f64(),
                )));
                stamp = Instant::now()
            }
        }
        if got == 0 || total > 0 && got != total {
            return Err("O servidor não enviou o arquivo completo.".into());
        }
    }
    Ok(())
}
fn safe_name(u: &Url) -> String {
    let p = u.path().rsplit('/').next().unwrap_or("");
    let mut bytes = Vec::new();
    let mut i = 0;
    while i < p.len() {
        if p.as_bytes()[i] == 37 && i + 2 < p.len() {
            if let Ok(b) = u8::from_str_radix(&p[i + 1..i + 3], 16) {
                bytes.push(b);
                i += 3;
                continue;
            }
        }
        bytes.push(p.as_bytes()[i]);
        i += 1
    }
    let mut name = String::from_utf8_lossy(&bytes)
        .replace(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c), "_")
        .trim_matches([' ', '.'])
        .to_owned();
    if name.is_empty() || name.encode_utf16().count() > 185 {
        name = format!("arquivo-{}.bin", crate::stamp())
    }
    let stem = name.split('.').next().unwrap().trim().to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.chars().count() == 4)
    {
        name.insert(0, '_')
    }
    name
}
fn mark(p: &Path) {
    let mut zone = p.as_os_str().to_owned();
    zone.push(":Zone.Identifier");
    let _ = fs::write(zone, b"[ZoneTransfer]\r\nZoneId=3\r\n");
}
fn direct(
    u: &Url,
    folder: &Path,
    send: &dyn Fn(Update),
    stop: &dyn Fn() -> bool,
) -> Result<PathBuf> {
    let name = safe_name(u);
    let tmp = folder.join(format!(
        ".orbit-{}-{}.part",
        std::process::id(),
        crate::stamp()
    ));
    let mut file = File::create_new(&tmp)?;
    let result = (|| {
        fetch(u, &mut file, u64::MAX, send, stop)?;
        file.flush()?;
        drop(file);
        if stop() {
            return Err("Cancelado".into());
        }
        let stem = Path::new(&name).file_stem().unwrap().to_string_lossy();
        let ext = &name[stem.len()..];
        for i in 0..100000 {
            let target = folder.join(if i == 0 {
                name.clone()
            } else {
                format!("{stem} ({i}){ext}")
            });
            if target.exists() {
                continue;
            }
            use windows::{core::PCWSTR, Win32::Storage::FileSystem::MoveFileW};
            match unsafe { MoveFileW(PCWSTR(wide(&tmp).as_ptr()), PCWSTR(wide(&target).as_ptr())) }
            {
                Ok(()) => {
                    mark(&target);
                    return Ok(target);
                }
                Err(_) if target.exists() => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err("Nome indisponível".into())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
const TOOLS: [(&str, &str, &str); 3] = [
    ("yt-dlp/yt-dlp", "latest", "yt-dlp.exe"),
    ("denoland/deno", "latest", "deno-x86_64-pc-windows-msvc.zip"),
    (
        "FFmpeg-Builds/FFmpeg-Builds",
        "tags/latest",
        "ffmpeg-master-latest-win64-lgpl-shared.zip",
    ),
];
fn prepare(
    data: &Path,
    update: bool,
    send: &dyn Fn(Update),
    stop: &dyn Fn() -> bool,
) -> Result<PathBuf> {
    fs::create_dir_all(data)?;
    let _guard = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(data.join("Media-1.1.lock"))?;
    let dir = data.join("Media-1.1");
    let ready = |d: &Path| {
        ["yt-dlp.exe", "deno.exe", "ffmpeg.exe", "ffprobe.exe"]
            .iter()
            .all(|s| d.join(s).is_file())
    };
    if !update && dir.join("ready").exists() && ready(&dir) {
        return Ok(dir);
    }
    let stage = data.join(format!("stage-{}-{}", std::process::id(), crate::stamp()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        for (i, (repo, release, asset)) in TOOLS.iter().enumerate() {
            if stop() {
                return Err("Cancelado".into());
            }
            send(Update::Status(format!("Preparando {asset}…")));
            let mut owned = vec![];
            let (buf, hash) = if let Some(bytes) = resource(101 + i).filter(|_| !update) {
                let h = include_str!("../assets/Packages.txt")
                    .lines()
                    .nth(i)
                    .unwrap()
                    .split('|')
                    .nth(1)
                    .unwrap();
                (bytes, h.to_owned())
            } else {
                let u = parse(&format!(
                    "https://api.github.com/repos/{repo}/releases/{release}"
                ))?;
                let mut json = Vec::new();
                fetch(&u, &mut json, 8388608, send, stop)?;
                let data: serde_json::Value = serde_json::from_slice(&json)?;
                let a = data["assets"]
                    .as_array()
                    .ok_or("Resposta inválida")?
                    .iter()
                    .find(|a| a["name"] == *asset)
                    .ok_or("Componente indisponível")?;
                let hash = a["digest"]
                    .as_str()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .ok_or("Pacote sem SHA-256")?;
                let u = parse(a["browser_download_url"].as_str().ok_or("URL ausente")?)?;
                if u.scheme() != "https"
                    || u.host_str() != Some("github.com")
                    || !u
                        .path()
                        .to_lowercase()
                        .starts_with(&format!("/{repo}/releases/download/").to_lowercase())
                {
                    return Err("Origem inválida".into());
                }
                fetch(&u, &mut owned, 512 << 20, send, stop)?;
                (owned.as_slice(), hash.to_string())
            };
            if format!("{:x}", Sha256::digest(buf)) != hash {
                return Err("SHA-256 divergente".into());
            }
            if i == 0 {
                fs::write(stage.join("yt-dlp.exe"), buf)?;
                continue;
            }
            let mut zip = zip::ZipArchive::new(Cursor::new(buf))?;
            for j in 0..zip.len() {
                let mut f = zip.by_index(j)?;
                let name = f.name().rsplit('/').next().unwrap().to_owned();
                if !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
                {
                    continue;
                }
                if (i == 1 && f.name() == "deno.exe")
                    || (i == 2
                        && f.name().contains("/bin/")
                        && (name.ends_with(".dll")
                            || matches!(name.as_str(), "ffmpeg.exe" | "ffprobe.exe")))
                {
                    let mut dest = File::create_new(stage.join(name))?;
                    io::copy(&mut f, &mut dest)?;
                }
            }
        }
        if !ready(&stage) || stop() {
            return Err("Preparação incompleta".into());
        }
        fs::write(stage.join("ready"), b"Orbit 2")?;
        let backup = stage.with_extension("old");
        if dir.exists() {
            if dir.symlink_metadata()?.is_symlink() {
                return Err("Pasta inválida".into());
            }
            fs::rename(&dir, &backup)?;
        }
        if let Err(e) = fs::rename(&stage, &dir) {
            let _ = fs::rename(&backup, &dir);
            return Err(e.into());
        }
        if let Ok(entries) = fs::read_dir(&backup) {
            for entry in entries.flatten() {
                let n = entry.file_name();
                if dir.join(&n).is_file() {
                    let _ = fs::remove_file(entry.path());
                }
            }
            let _ = fs::remove_dir(&backup);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result?;
    Ok(dir)
}
#[derive(Clone, Debug)]
pub struct Job {
    pub url: String,
    pub dest: PathBuf,
    pub mode: i32,
}
impl Job {
    pub fn title(&self) -> String {
        if self.mode < 0 {
            return "Componentes de mídia".into();
        }
        if let Ok(u) = parse(&self.url) {
            if self.mode == 3 && !u.path().ends_with('/') {
                return safe_name(&u);
            }
            return u
                .host_str()
                .unwrap_or("Download")
                .trim_start_matches("www.")
                .into();
        }
        "Download".into()
    }
    pub fn run(
        &self,
        data: &Path,
        send: impl Fn(Update),
        stop: impl Fn() -> bool,
    ) -> Result<PathBuf> {
        if self.mode < 0 {
            prepare(data, true, &send, &stop)?;
            return Ok(PathBuf::new());
        }
        let url = parse(&self.url)?;
        if !self.dest.is_dir() {
            return Err("Escolha uma pasta existente para salvar.".into());
        }
        let folder = self.dest.canonicalize()?;
        if let Ok(base) = data.canonicalize() {
            if folder
                .to_string_lossy()
                .to_lowercase()
                .starts_with(&base.to_string_lossy().to_lowercase())
            {
                return Err("Escolha uma pasta fora dos dados internos do Orbit.".into());
            }
        }
        if self.mode == 3 {
            return direct(&url, &self.dest, &send, &stop);
        }
        let dir = prepare(data, false, &send, &stop)?;
        send(Update::Status("Lendo informações do vídeo…".into()));
        let path = PathBuf::from(media::run(
            &dir,
            &self.dest,
            url.as_str(),
            self.mode,
            send,
            stop,
        )?);
        if !path.canonicalize()?.starts_with(&folder) {
            return Err("Destino não confirmado.".into());
        }
        mark(&path);
        Ok(path)
    }
}
#[test]
fn urls() {
    assert!(parse("file:///a").is_err());
    assert!(parse("http://x@y.com").is_err());
    assert_eq!(
        safe_name(&parse("https://x/y/CON.zip").unwrap()),
        "_CON.zip"
    );
    assert_eq!(
        safe_name(&parse("https://x/y/m%C3%BAsica.mp3").unwrap()),
        "música.mp3"
    );
}
