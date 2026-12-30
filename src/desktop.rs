//! Explicit local actions. Pass arguments directly, never through a shell.
use crate::text::safe;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
};

const IMAGE_LIMIT: usize = 8 * 1024 * 1024;
pub struct Image {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

impl Image {
    pub fn new(name: String, bytes: Vec<u8>) -> Result<Self, String> {
        if bytes.len() > IMAGE_LIMIT {
            return Err("每張圖片上限 8 MiB".into());
        }
        let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "image/png"
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            "image/jpeg"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "image/webp"
        } else if bytes.starts_with(b"GIF89a") || bytes.starts_with(b"GIF87a") {
            "image/gif"
        } else {
            return Err("需要 PNG、JPEG、GIF 或 WebP 圖片".into());
        };
        Ok(Self {
            name: safe(&name).replace('\n', " "),
            mime,
            bytes,
        })
    }
    pub fn file(path: &Path) -> Result<Self, String> {
        if !path.is_file() {
            return Err("找不到圖片檔".into());
        }
        let mut buf = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take((IMAGE_LIMIT + 1) as u64).read_to_end(&mut buf))
            .map_err(|e| format!("無法讀取圖片 · {e}"))?;
        Self::new(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            buf,
        )
    }
    pub fn encoded(&self) -> String {
        STANDARD.encode(&self.bytes)
    }
    pub fn paste() -> Result<Self, String> {
        let bytes = if cfg!(target_os = "macos") {
            // AppKit converts the actual clipboard image to PNG in memory.
            let code = r#"ObjC.import("AppKit")
const board = $.NSPasteboard.generalPasteboard
let data = board.dataForType($.NSPasteboardTypePNG)
if (!data || data.isNil()) {
  const tiff = board.dataForType($.NSPasteboardTypeTIFF)
  if (!tiff || tiff.isNil()) throw Error("no image")
  data = $.NSBitmapImageRep.imageRepWithData(tiff).representationUsingTypeProperties(4, $.NSDictionary.dictionary)
}
if (data.length > 8388608) throw Error("too large")
ObjC.unwrap(data.base64EncodedStringWithOptions(0))"#;
            let result = Command::new("/usr/bin/osascript")
                .args(["-l", "JavaScript", "-e", code])
                .output()
                .map_err(|e| e.to_string())?;
            if !result.status.success() {
                return Err(
                    if String::from_utf8_lossy(&result.stderr).contains("too large") {
                        "每張圖片上限 8 MiB"
                    } else {
                        "剪貼簿沒有可讀圖片，或改用 /image 路徑"
                    }
                    .into(),
                );
            }
            STANDARD
                .decode(result.stdout.trim_ascii())
                .map_err(|_| "剪貼簿的圖片格式錯誤")?
        } else {
            let out = if env::var_os("WAYLAND_DISPLAY").is_some() {
                Command::new("wl-paste")
                    .args(["--no-newline", "--type", "image/png"])
                    .output()
            } else {
                Command::new("xclip")
                    .args(["-selection", "clipboard", "-t", "image/png", "-o"])
                    .output()
            };
            out.ok()
                .filter(|r| r.status.success())
                .ok_or("剪貼簿沒有圖片，或改用 /image 路徑")?
                .stdout
        };
        Self::new("clipboard.png".to_owned(), bytes)
    }
}

pub fn copy(s: &str) -> Result<(), String> {
    let mut cmd = if cfg!(target_os = "macos") {
        Command::new("/usr/bin/pbcopy")
    } else if env::var_os("WAYLAND_DISPLAY").is_some() {
        Command::new("wl-copy")
    } else if env::var_os("DISPLAY").is_some() {
        let mut c = Command::new("xclip");
        c.args(["-selection", "clipboard"]);
        c
    } else if env::var_os("TMUX").is_some() {
        let mut c = Command::new("tmux");
        c.args(["load-buffer", "-w", "-"]);
        c
    } else {
        return Err("找不到剪貼簿服務，可用 /export".into());
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("無法啟動剪貼簿 · {e}"))?;
    let write = child.stdin.take().unwrap().write_all(s.as_bytes());
    let exit = child.wait();
    if write.is_ok() && exit.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("複製失敗，請檢查系統剪貼簿".into())
    }
}

fn git(cwd: &Path) -> Command {
    let mut c = Command::new("git");
    c.current_dir(cwd)
        .args([
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
        ])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    c
}
pub fn branch(cwd: &Path) -> String {
    for args in [
        ["symbolic-ref", "--short", "HEAD"],
        ["rev-parse", "--short", "HEAD"],
    ] {
        if let Ok(out) = git(cwd).args(args).output() {
            if out.status.success() {
                return safe(String::from_utf8_lossy(&out.stdout).trim());
            }
        }
    }
    String::new()
}
pub fn diff(cwd: &Path, staged: bool) -> Result<String, String> {
    const LIMIT: usize = 512 * 1024;
    let mut c = git(cwd);
    c.args([
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--stat",
        "--patch",
    ]);
    if staged {
        c.arg("--cached");
    }
    let mut child = c
        .arg("--")
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data);
    let truncated = data.len() > LIMIT;
    if truncated || read.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if read.is_err() || (!truncated && !status.success()) {
        return Err("無法讀取 Git 差異，請確認所在目錄是 Git 專案".into());
    }
    if data.is_empty() {
        return Ok("沒有變更 · 按 Tab 切換暫存區".into());
    }
    let mut output = safe(&String::from_utf8_lossy(&data));
    if truncated {
        output.push_str("\n… 預覽限制 512 KiB，完整內容請用 git diff");
    }
    Ok(output)
}

fn tmux(args: &[&str]) -> Option<String> {
    let out = Command::new("tmux")
        .arg("-N")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
pub fn notify(event: &'static str) {
    let Ok(pane) = env::var("TMUX_PANE") else {
        return;
    };
    if env::var_os("TMUX").is_none() {
        return;
    }
    thread::spawn(move || {
        let Some(origin) = tmux(&[
            "display-message",
            "-p",
            "-t",
            &pane,
            "#{session_id} #{window_index}.#{pane_index} #{window_active} #{pane_active}",
        ]) else {
            return;
        };
        let fields: Vec<_> = origin.split_whitespace().collect();
        let [session, location, window_active, pane_active] = fields.as_slice() else {
            return;
        };
        if *window_active == "1" && *pane_active == "1" {
            return;
        }
        let Some(clients) = tmux(&["list-clients", "-t", session, "-F", "#{client_tty}"]) else {
            return;
        };
        for tty in clients.lines().filter(|s| !s.is_empty()) {
            let _ = tmux(&[
                "display-message",
                "-c",
                tty,
                "-d",
                "5000",
                &format!("agy-ui · {location} · {event}"),
            ]);
        }
    });
}
