//! Dispatch file links and supervise the bundled tools. No shell expansion.

use crate::progress::{self, Update};
use std::{
    io::{self, BufRead, BufReader},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

pub fn detect(path: &str, selected: i32) -> i32 {
    if selected != 4 {
        return selected;
    }
    let Some((_, ext)) = path.rsplit_once('.') else {
        return 0;
    };
    match ext.to_ascii_lowercase().as_str() {
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "pdf" | "doc" | "docx" | "xls" | "xlsx"
        | "ppt" | "pptx" | "txt" | "md" | "csv" | "mkv" | "webm" | "mp4" | "mov" | "avi"
        | "m4v" | "wav" | "mp3" | "flac" | "m4a" | "ogg" | "jpg" | "jpeg" | "gif" | "avif"
        | "webp" | "png" | "iso" | "exe" | "msi" | "bin" | "json" | "epub" | "apk" => 3,
        _ => 0,
    }
}
// 0 best, 1 1080p, 2 MP3, 3 direct and 4 auto are existing modes.
pub const CAPS: [(i32, u32); 5] = [(5, 2160), (6, 1440), (1, 1080), (7, 720), (8, 480)];
pub fn cap(mode: i32) -> Option<u32> {
    CAPS.iter().find(|x| x.0 == mode).map(|x| x.1)
}
pub fn label(mode: i32) -> String {
    match mode {
        -1 => "Componentes de mídia".into(),
        0 => "Melhor vídeo".into(),
        2 => "MP3".into(),
        3 => "Arquivo".into(),
        4 => "Automático".into(),
        _ => format!("Até {}p", cap(mode).unwrap_or(1080)),
    }
}
fn invocation(dir: &Path, folder: &Path, url: &str, mode: i32) -> Command {
    let mut cmd = Command::new(dir.join("yt-dlp.exe"));
    cmd.creation_flags(0x08000000)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--no-overwrites",
            "--windows-filenames",
            "--no-color",
            "--newline",
            "--progress",
            "--no-simulate",
            "--encoding",
            "utf-8",
            "--progress-delta",
            "0.35",
            "--progress-template",
            "download:ORBIT_PROGRESS:%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.vcodec)s|%(info.acodec)s",
            "--print",
            "before_dl:ORBIT_TITLE:%(title)j",
            "--print",
            "post_process:ORBIT_PROCESS",
            "--print",
            "after_move:ORBIT:%(filepath)s",
            "--ffmpeg-location",
        ])
        .arg(dir)
        .arg("--js-runtimes")
        .arg(format!("deno:{}", dir.join("deno.exe").display()))
        .arg("-P")
        .arg(folder.join("."));
    let suffix = cap(mode).map(|h| h.to_string()).unwrap_or_else(|| {
        if mode == 2 {
            "audio".into()
        } else {
            "auto".into()
        }
    });
    cmd.arg("-o")
        .arg(format!("%(title).120s [%(id)s] {suffix}.%(ext)s"));
    if let Some(h) = cap(mode) {
        // Prefer the largest available size below the ceiling, then
        // MP4 at equal resolution. A direct stream may omit its height.
        cmd.arg("-f")
            .arg(format!("bv*[height<=?{h}]+ba/b[height<=?{h}]"))
            .args(["-S", "res,ext:mp4:m4a", "--merge-output-format", "mp4/mkv"]);
    } else if mode == 2 {
        cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0"]);
    } else {
        cmd.args(["-f", "bv*+ba/b"]);
    }
    cmd.arg("--").arg(url);
    cmd
}
pub fn run(
    dir: &Path,
    folder: &Path,
    url: &str,
    mode: i32,
    send: impl Fn(Update),
    cancelled: impl Fn() -> bool,
) -> io::Result<String> {
    if cancelled() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let mut child = invocation(dir, folder, url, mode).spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (tx, rx) = mpsc::sync_channel(32);
    // Drain both pipes concurrently. Report progress on the queue worker.
    for (is_err, pipe) in [
        (false, Box::new(stdout) as Box<dyn io::Read + Send>),
        (true, Box::new(stderr)),
    ] {
        let out = tx.clone();
        if let Err(e) = thread::Builder::new().spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if out.send((is_err, line)).is_err() {
                    break;
                }
            }
        }) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
    }
    drop(tx);
    let mut file = String::new();
    let mut error = String::new();
    loop {
        if cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::ErrorKind::Interrupted.into());
        }
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok((true, line)) => {
                if let Some(event) = progress::parse(&line) {
                    send(event)
                } else if !line.trim().is_empty() {
                    error = line
                }
            }
            Ok((false, line)) => {
                if let Some(result) = line.strip_prefix("ORBIT:") {
                    file = result.to_owned()
                } else if let Some(event) = progress::parse(&line) {
                    send(event)
                }
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if !child.wait()?.success()
        || !Path::new(&file)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    {
        if error.is_empty() {
            error = "O yt-dlp não confirmou o arquivo final.".into()
        }
        return Err(io::Error::other(error));
    }
    Ok(file)
}
#[test]
fn file_modes_and_arguments() {
    assert_eq!(detect("/a/b.XLSX", 4), 3);
    assert_eq!(detect("/video", 4), 0);
    assert_eq!(detect("/video.mp4", 2), 2);
    let url = "https://example.org/?a=1&b=2";
    let cmd = invocation(Path::new("tools"), Path::new("meus vídeos"), url, 2);
    let args: Vec<_> = cmd.get_args().collect();
    assert_eq!(args.last().unwrap().to_str(), Some(url));
    assert_eq!(args[args.len() - 2], "--");
    assert!(args.iter().any(|a| *a == "mp3"))
}

#[test]
fn capped_choices() {
    for (mode, h) in CAPS {
        assert_eq!(cap(mode), Some(h));
        let cmd = invocation(
            Path::new("tools"),
            Path::new("dest"),
            "https://example.org/watch",
            mode,
        );
        let a = cmd
            .get_args()
            .map(|v| v.to_str().unwrap())
            .collect::<Vec<_>>();
        let f = a[a.iter().position(|&v| v == "-f").unwrap() + 1];
        assert!(f
            .split('/')
            .all(|part| part.contains(&format!("height<=?{h}"))));
        assert!(a.iter().any(|x| x.contains(&format!(" {h}."))));
    }
}
