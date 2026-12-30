mod acp;
mod app;
mod desktop;
mod editor;
mod input;
mod prefs;
mod syntax;
#[cfg(test)]
mod tests;
mod text;
mod view;
use app::App;
use crossterm::{event, terminal};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
const HELP: &str = "agy-ui    Antigravity 終端介面

用法   agy-ui [選項] [工作目錄]
       agy-ui --resume [--cwd 目錄]
       agy-ui --conversation=ID [工作目錄]

  --demo             離線預覽，不會啟動 agy
  --conversation ID  載入指定對話，也可寫成 --conversation=ID
  --resume-id ID     同 --conversation ID
  --resume, -r [ID]  指定對話或開啟舊對話選單
  --last             接續本目錄上次使用的對話
  --theme MODE       auto、day 或 night，預設使用終端機色盤
  --no-mouse         關閉滑鼠捲動，方便選取文字
  --check            只檢查 agy acp 交握
  --check-session    另建立空白工作階段，不傳送提示詞
  --version          顯示版本
  --help             顯示說明

在畫面內輸入 /help 查看快捷鍵。可用 AGY_UI_BIN 指定 agy 路徑。";
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = out.write_all(
            b"\x1b[?2026l\x1b[0m\x1b[?1000l\x1b[?1006l\x1b[?2004l\x1b[?7h\x1b[?25h\x1b[?1049l",
        );
        let _ = out.flush();
        let _ = terminal::disable_raw_mode();
    }
}
fn run(mut app: App) -> io::Result<()> {
    let mut conn: Option<acp::Client> = None;
    terminal::enable_raw_mode()?;
    let _guard = Guard;
    let mut out = io::stdout();
    out.write_all(b"\x1b[?1049h\x1b[?7l\x1b[?2004h")?;
    let mut prev = vec![];
    let mut dirty = true;
    let mut mouse = None;
    let (cols, rows) = terminal::size()?;
    let mut w = cols as usize;
    let mut h = rows as usize;
    let mut tick = Instant::now();
    let (git_tx, git_rx) = std::sync::mpsc::channel();
    if !app.demo {
        let cwd = app.cwd.clone();
        std::thread::spawn(move || loop {
            if git_tx.send(desktop::branch(&cwd)).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(8));
        });
    }
    while !app.exit {
        if app.disconnect {
            conn.take();
            app.disconnect = false
        }
        if app.connect {
            app.connect = false;
            match acp::Client::start(&app.cwd) {
                Ok(c) => {
                    conn = Some(c);
                    app.init()
                }
                Err(reason) => app.failed(reason),
            }
            dirty = true;
        }
        if let Some(c) = &mut conn {
            for m in std::mem::take(&mut app.outbox) {
                if let Err(why) = c.send(&m) {
                    app.failed(why);
                    dirty = true;
                    break;
                }
            }
            for _ in 0..128 {
                let Ok(m) = c.inbox.try_recv() else { break };
                dirty = true;
                match m {
                    Ok(msg) => app.receive(msg),
                    Err(reason) => {
                        app.failed(reason);
                        break;
                    }
                }
            }
        }
        if let Ok(branch) = git_rx.try_recv() {
            dirty |= app.branch != branch;
            app.branch = branch;
        }
        dirty |= app.tick();
        if (app.busy.is_some() || app.waiting.is_some())
            && tick.elapsed() > Duration::from_millis(100)
        {
            tick = Instant::now();
            app.spinner += 1;
            dirty = true;
        }
        if mouse != Some(app.mouse) {
            mouse = Some(app.mouse);
            if app.mouse {
                out.write_all(b"\x1b[?1000h\x1b[?1006h")?
            } else {
                out.write_all(b"\x1b[?1000l\x1b[?1006l")?
            }
            dirty = true;
        }
        if dirty {
            let screen = view::make(&mut app, w, h);
            view::draw(&mut out, &screen, &mut prev)?;
            dirty = false
        }
        let active = app.busy.is_some() || app.waiting.is_some() || !app.outbox.is_empty();
        if event::poll(Duration::from_millis(if active { 15 } else { 100 }))? {
            for _ in 0..48 {
                let e = event::read()?;
                if let event::Event::Resize(x, y) = e {
                    w = x as usize;
                    h = y as usize;
                    prev.clear();
                } else {
                    app.input(e, w)
                }
                dirty = true;
                if app.exit || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
    app.shutdown();
    if let Some(c) = &mut conn {
        for msg in app.outbox {
            let _ = c.send(&msg);
        }
    }
    Ok(())
}
fn conversation_arg(
    flag: &str,
    inline: Option<&str>,
    args: &mut std::iter::Peekable<impl Iterator<Item = String>>,
) -> Result<String, String> {
    // A bare --resume opens the picker. Keep its old positional folder form.
    let picker = matches!(flag, "--resume" | "-r");
    let value = if let Some(id) = inline {
        id.to_owned()
    } else if let Some(s) = args.peek().filter(|s| !s.starts_with('-')) {
        if picker && std::path::Path::new(s).is_dir() {
            return Ok(String::new());
        }
        args.next().unwrap()
    } else if picker {
        return Ok(String::new());
    } else {
        return Err(format!("{flag} 缺少對話 ID"));
    };
    if value.trim().is_empty() || value.starts_with('-') || value.chars().any(char::is_whitespace) {
        return Err(format!("{flag} 需要有效的對話 ID"));
    }
    Ok(value)
}
fn start() -> Result<(), String> {
    let mut args = env::args().skip(1).peekable();
    let (mut demo, mut mouse, mut snap) = (false, true, false);
    let (mut initial, mut check, mut cwd) = (None, None, None::<PathBuf>);
    let mut theme = None;
    let mut last = false;
    let mut scene = String::new();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        if matches!(flag, "--conversation" | "--resume-id" | "--resume" | "-r") {
            if initial.is_some() {
                return Err("請只指定一個對話或對話選單。".into());
            }
            initial = Some(conversation_arg(flag, inline, &mut args)?);
            continue;
        }
        match arg.as_str() {
            "-V" | "--version" => {
                println!("agy-ui {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--demo" => demo = true,
            "--snapshot" | "--snapshot=sessions" | "--snapshot=code" | "--snapshot=diff" => {
                scene = inline.unwrap_or_default().to_owned();
                demo = true;
                snap = true
            }
            "--check" => check = Some(false),
            "--check-session" => check = Some(true),
            "--theme" => theme = Some(args.next().ok_or("缺少配色參數")?),
            "--last" => last = true,
            "--no-mouse" => mouse = false,
            "--cwd" => cwd = Some(args.next().ok_or("缺少工作目錄")?.into()),
            _ if !arg.starts_with('-') && cwd.is_none() => cwd = Some(arg.into()),
            _ => {
                return Err(format!(
                    "無法識別參數 {}。請用 --help 查看說明。",
                    text::safe(&arg)
                ))
            }
        }
    }
    if !matches!(theme.as_deref().unwrap_or("auto"), "day" | "night" | "auto") {
        return Err("配色參數需為 auto、day 或 night。".into());
    }
    let cwd = cwd
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()
        .map_err(|_| "找不到工作目錄")?;
    if !cwd.is_dir() || cwd.to_str().is_none() {
        return Err("工作目錄必須是有效的 UTF-8 資料夾。".into());
    }
    if demo && check.is_some() {
        return Err("--demo 不能搭配連線檢查".into());
    }
    if last && (initial.is_some() || demo || check.is_some()) {
        return Err("--last 需單獨指定對話".into());
    }
    if initial.is_some() && (demo || check.is_some()) {
        return Err("載入對話時不可搭配離線預覽或連線檢查。".into());
    }
    if let Some(open) = check {
        return acp::check(&cwd, open);
    }
    let prefs = if demo {
        prefs::Prefs::default()
    } else {
        match prefs::config_path().map(prefs::Prefs::load).transpose() {
            Ok(value) => value.unwrap_or_default(),
            Err(e) => return Err(format!("無法讀取 agy-ui/config.json，保留原檔 · {e}")),
        }
    };
    if last {
        initial = Some(
            prefs
                .last(&cwd)
                .ok_or("這個目錄沒有接續紀錄，可用 --resume 選擇")?,
        );
    }
    let theme = theme.unwrap_or_else(|| prefs.data["theme"].as_str().unwrap_or("auto").to_string());
    let mut app = App::new(cwd, demo, theme, initial);
    app.mouse = mouse && prefs.enabled("mouse", true);
    app.details = prefs.enabled("tools", false);
    app.prefs = prefs;
    if snap {
        app.snapshot_scene(&scene);
        let s = view::make(&mut app, 82, 23);
        for row in &s.rows {
            println!("{}", row.ansi(s.theme, s.w))
        }
        return Ok(());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("請在互動終端機內啟動 agy-ui。".into());
    }
    run(app).map_err(|e| e.to_string())
}
fn main() {
    if let Err(reason) = start() {
        eprintln!("agy-ui  {}", text::safe(&reason));
        std::process::exit(1)
    }
}
