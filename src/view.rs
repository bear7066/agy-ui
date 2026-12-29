use crate::{
    app::{words, App, Entry, Kind, Menu},
    text::{card, clip, markdown, safe, wrap, Fill, Line, Theme, Tone::*},
};
use serde_json::Value;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::{env, fs, path::PathBuf, time::SystemTime};
pub struct Screen {
    pub rows: Vec<Line>,
    pub cursor: Option<(usize, usize)>,
    pub theme: Theme,
    pub w: usize,
}
pub fn is_dark(setting: &str) -> bool {
    match setting {
        "day" => return false,
        "night" => return true,
        _ => {}
    }
    if let Some(home) = env::var_os("HOME") {
        let dir = PathBuf::from(home).join(".config/kitty/kitty-daylight/switcher");
        let read = |p: &str| -> Option<Value> {
            serde_json::from_slice(&fs::read(dir.join(p)).ok()?).ok()
        };
        let mut now: libc::tm = unsafe { std::mem::zeroed() };
        let secs = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as libc::time_t;
        // localtime_r fills the caller-owned tm from the epoch timestamp.
        if !unsafe { libc::localtime_r(&secs, &mut now) }.is_null() {
            let iso = format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
                now.tm_year + 1900,
                now.tm_mon + 1,
                now.tm_mday,
                now.tm_hour,
                now.tm_min,
                now.tm_sec
            );
            if let Some(state) = read("active.json") {
                if state["until"]
                    .as_str()
                    .is_some_and(|until| until > iso.as_str())
                {
                    return state["mode"] == "lake";
                }
            }
            if let Some(s) = read("schedule.json") {
                let clock = &iso[11..16];
                let mut slots: Vec<_> = ["mist", "plain", "lake"]
                    .iter()
                    .filter_map(|k| s[*k].as_str().map(|t| (t, *k)))
                    .collect();
                slots.sort();
                if slots.len() == 3 {
                    return slots
                        .iter()
                        .rev()
                        .find(|(t, _)| *t <= clock)
                        .unwrap_or(&slots[2])
                        .1
                        == "lake";
                }
            }
        }
    }
    !matches!(
        env::var("COLORFGBG")
            .unwrap_or_default()
            .split(';')
            .next_back(),
        Some("7" | "15")
    )
}
fn path(a: &App) -> String {
    if a.demo {
        return "~/work/demo".into();
    }
    let s = env::var_os("HOME")
        .and_then(|h| a.cwd.strip_prefix(h).ok())
        .map_or_else(
            || a.cwd.display().to_string(),
            |p| format!("~/{}", p.display()),
        );
    words(&s)
}
fn ellipsis_path(s: &str, n: usize) -> String {
    if crate::text::width(s) <= n {
        return s.into();
    }
    let short = s.rsplit('/').next().unwrap_or(s);
    clip(&format!("…/{short}"), n)
}
fn item(e: &Entry, w: usize, detail: bool) -> Vec<Line> {
    match e.kind {
        Kind::User => card(&e.text, w),
        Kind::Agent => markdown(&e.text, w, true),
        Kind::Tool => {
            let (t, mark) = match e.status.as_str() {
                "completed" => (Ok, "✓ "),
                "failed" => (Red, "× "),
                "cancelled" => (Dim, "– "),
                _ => (Teal, "› "),
            };
            let mut row = Line::new();
            row.strong(t, mark);
            row.add(Muted, &words(&e.text));
            let mut lines = if detail { wrap(&row, w) } else { vec![row] };
            if detail {
                for text in safe(&e.detail).lines() {
                    let tone = match text.chars().next() {
                        Some('+') => Ok,
                        Some('−' | '-') => Red,
                        _ => Dim,
                    };
                    for x in wrap(&Line::one(tone, text), w.saturating_sub(3)) {
                        let mut v = Line::one(Dim, "  ");
                        v.append(&x);
                        lines.push(v)
                    }
                }
            } else if !e.detail.is_empty() {
                lines[0].add(Dim, "  ·  ^T 展開")
            }
            lines
        }
        Kind::Error | Kind::Note | Kind::Plan => {
            let (t, lead) = match e.kind {
                Kind::Error => (Red, "! "),
                Kind::Plan => (Teal, "  "),
                _ => (Muted, "· "),
            };
            let mut result = vec![];
            for txt in safe(&e.text).lines() {
                let mut row = Line::one(t, if result.is_empty() { lead } else { "  " });
                row.add(if e.kind == Kind::Error { Red } else { Muted }, txt);
                result.extend(wrap(&row, w));
            }
            result
        }
    }
}
fn welcome(a: &App, w: usize) -> Vec<Line> {
    let mut brand = Line::new();
    brand.strong(Teal, "✦  ");
    brand.strong(Text, "Antigravity");
    brand.add(Dim, "  /  agy-ui");
    if !a.version.is_empty() {
        brand.add(Dim, &format!("  {}", words(&a.version)))
    }
    let mut here = Line::one(Dim, "   ");
    here.add(Accent, &ellipsis_path(&path(a), w.saturating_sub(4)));
    let mut hint = Line::one(Dim, "   ");
    hint.strong(Teal, "Ctrl R");
    hint.add(Muted, "  接續對話     ");
    hint.strong(Teal, "/model");
    hint.add(Muted, "  選擇模型");
    vec![Line::new(), brand, here, Line::new(), hint]
}
fn transcript(a: &mut App, w: usize, h: usize) -> Vec<Line> {
    if a.items.is_empty() {
        a.doc_h = 0;
        a.scroll = None;
        return welcome(a, w);
    }
    let mut blocks: Vec<&[Line]> = vec![];
    let mut n = 0;
    let gap = [Line::new()];
    let mut prev = None;
    for e in &mut a.items {
        if e.cache
            .as_ref()
            .is_none_or(|(cols, mode, _)| *cols != w || *mode != a.details)
        {
            e.cache = Some((w, a.details, item(e, w, a.details)))
        }
        let rows = &e.cache.as_ref().unwrap().2;
        if rows.is_empty() {
            continue;
        }
        if n > 0 && !(prev == Some(Kind::Tool) && e.kind == Kind::Tool) {
            blocks.push(&gap);
            n += 1
        }
        n += rows.len();
        blocks.push(rows);
        prev = Some(e.kind)
    }
    a.doc_h = n;
    let max = n.saturating_sub(h);
    let start = a.scroll.unwrap_or(max).min(max);
    if start == max {
        a.scroll = None
    } else {
        a.scroll = Some(start)
    }
    let mut skip = start;
    let mut result = Vec::with_capacity(h);
    for block in blocks {
        if skip >= block.len() {
            skip -= block.len();
            continue;
        }
        result.extend(block.iter().skip(skip).take(h - result.len()).cloned());
        skip = 0;
        if result.len() == h {
            break;
        }
    }
    result
}
fn panel(m: &mut Menu, w: usize, h: usize) -> Vec<Line> {
    let mut lines = vec![];
    let mut title = Line::new();
    title.strong(if m.permission { Warn } else { Teal }, &words(&m.title));
    title.right(&Line::one(Dim, "↑↓ 選擇   Enter 確定   Esc 返回"), w);
    lines.push(title);
    let cap = m
        .options
        .len()
        .min(if m.permission { 8 } else { 7 })
        .min(h.saturating_sub(4).max(1));
    let mut body = vec![];
    if !m.info.is_empty() {
        for v in safe(&m.info).lines() {
            body.extend(wrap(&Line::one(Text, v), w))
        }
    }
    let start = m
        .sel
        .saturating_add(1)
        .saturating_sub(cap)
        .min(m.options.len().saturating_sub(cap));
    if let Some(curr) = m.options.get(m.sel) {
        if !curr.note.is_empty() {
            body.extend(wrap(&Line::one(Muted, &words(&curr.note)), w))
        }
    }
    let body_h = h
        .saturating_sub(cap + 2)
        .min(if m.permission { 18 } else { 16 });
    let maxscroll = body.len().saturating_sub(body_h);
    m.offset = m.offset.min(maxscroll);
    lines.extend(body.into_iter().skip(m.offset).take(body_h));
    if maxscroll > 0 {
        lines.push(Line::one(
            Dim,
            &format!("PgUp / PgDn   {} / {}", m.offset + 1, maxscroll + 1),
        ));
    }
    for (i, opt) in m.options.iter().enumerate().skip(start).take(cap) {
        let mut row = Line::new();
        if i == m.sel {
            row.fill = Fill::Focus;
            row.strong(Teal, "› ");
            row.strong(Text, &words(&opt.title))
        } else {
            row.space(2);
            row.add(Muted, &words(&opt.title))
        }
        if !opt.note.is_empty() {
            row.add(Dim, "   ");
            row.add(Dim, &words(&opt.note))
        }
        lines.push(row)
    }
    lines
}
pub fn make(a: &mut App, w: usize, h: usize) -> Screen {
    let theme = Theme { dark: a.dark };
    let mut rows = vec![Line::new(); h];
    if w < 20 || h < 8 {
        if h > 0 {
            rows[0] = Line::one(Warn, "請放大視窗")
        }
        return Screen {
            rows,
            cursor: None,
            w,
            theme,
        };
    }
    let mut cursor = None;
    let top;
    if let Some(m) = &mut a.menu {
        let popup = panel(m, w, h - 2);
        top = h.saturating_sub(popup.len() + 2);
        for (i, row) in popup.into_iter().enumerate() {
            rows[top + 1 + i] = row
        }
    } else {
        let (draft, y, x) = a.editor.rows(w - 3);
        let n = draft.len().min((h / 3).clamp(1, 10));
        let first = (y + 1).saturating_sub(n);
        top = h - n - 4;
        for row in &mut rows[top + 1..h - 1] {
            row.fill = Fill::Editor
        }
        for (i, txt) in draft.iter().skip(first).take(n).enumerate() {
            let row = &mut rows[top + 2 + i];
            if first + i == 0 {
                row.strong(Gold, "› ")
            } else {
                row.space(2)
            }
            if a.editor.value.is_empty() {
                row.add(
                    Chevron,
                    if a.demo {
                        "試著輸入訊息"
                    } else {
                        "輸入訊息或指令…"
                    },
                )
            } else {
                row.add(White, txt)
            }
        }
        cursor = Some((2 + x, top + 2 + y - first));
    }
    let mut status = Line::new();
    if a.busy.is_some() || a.waiting.is_some() {
        let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        status.strong(Teal, frames[a.spinner % frames.len()]);
        status.add(Muted, &format!(" {}  ", a.state));
        if let Some(t) = a.busy {
            status.add(Dim, &format!("{}s  ·  Esc 停止", t.elapsed().as_secs()))
        }
    } else if !a.tip.is_empty() {
        status.add(Teal, &words(&a.tip))
    } else if a.editor.value.starts_with('/') {
        status.add(Dim, "Tab  顯示符合的指令")
    }
    let n = if status.len > 0 || a.scroll.is_some() {
        top.saturating_sub(1)
    } else {
        top
    };
    a.view_h = n;
    let body = transcript(a, w, n);
    for (i, row) in body.into_iter().take(n).enumerate() {
        rows[i] = row
    }
    if let Some(off) = a.scroll {
        let s = format!("↑ {} 行  ·  ^G 回到底部", a.doc_h.saturating_sub(off + n));
        if status.len == 0 {
            status.add(Teal, &s)
        } else {
            status.right(&Line::one(Teal, &s), w)
        }
    }
    if status.len > 0 && top > 0 {
        rows[top - 1] = status
    }
    let mut footer = Line::new();
    if a.demo {
        footer.strong(Warn, "預覽  ·  ")
    }
    let model = a.label("model");
    footer.strong(
        Accent,
        if !model.is_empty() {
            &model
        } else if !a.connected && a.waiting.is_none() {
            "離線"
        } else {
            "Antigravity"
        },
    );
    for id in ["thought_level", "mode"] {
        let s = a.label(id);
        if !s.is_empty() && footer.len + crate::text::width(&s) + 4 < w {
            footer.add(Dim, " · ");
            footer.strong(if id == "mode" { Teal } else { Violet }, &s)
        }
    }
    if let Some((used, total)) = a.usage {
        let usage = format!("  ·  {:.0}%", used as f64 * 100. / total as f64);
        if footer.len + usage.len() < w {
            footer.add(Muted, &usage)
        }
    }
    let hint = if a.menu.is_some() {
        ""
    } else if w > 75 {
        "/ 指令  ·  ^R 對話"
    } else {
        "/help"
    };
    let available = w.saturating_sub(footer.len + crate::text::width(hint) + 6);
    if available >= 8 {
        footer.add(Dim, "   ");
        footer.add(Muted, &ellipsis_path(&path(a), available))
    }
    footer.right(&Line::one(Dim, hint), w);
    rows[h - 1] = footer;
    Screen {
        rows,
        cursor,
        w,
        theme,
    }
}
pub fn draw(out: &mut impl Write, screen: &Screen, prev: &mut Vec<String>) -> io::Result<()> {
    let mut frame = String::from("\x1b[?2026h\x1b[?25l");
    if prev.len() != screen.rows.len() {
        frame.push_str("\x1b[2J");
        *prev = vec![String::new(); screen.rows.len()]
    }
    for (i, row) in screen.rows.iter().enumerate() {
        let next = row.ansi(screen.theme, screen.w);
        if prev[i] != next {
            let _ = write!(frame, "\x1b[{};1H{}", i + 1, next);
            prev[i] = next;
        }
    }
    if let Some((x, y)) = screen.cursor {
        let _ = write!(frame, "\x1b[{};{}H\x1b[?25h", y + 1, x + 1);
    }
    frame.push_str("\x1b[?2026l");
    out.write_all(frame.as_bytes())?;
    out.flush()
}
