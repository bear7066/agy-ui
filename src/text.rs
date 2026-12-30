//! Logical rows only. Escape codes are produced exclusively by the renderer.
use std::fmt::Write as _;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Text,
    Muted,
    Dim,
    Accent,
    Teal,
    Ok,
    Warn,
    Red,
    Violet,
    White,
    Chevron,
    Gold,
    Match,
}
use Tone::*;
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Fill {
    #[default]
    None,
    Question,
    Editor,
    Focus,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Auto,
    Day,
    Night,
}
impl Theme {
    pub fn from_name(name: &str) -> Self {
        match name {
            "day" => Self::Day,
            "night" => Self::Night,
            _ => Self::Auto,
        }
    }
    // Keep transcript colors tied to the terminal palette. The two slate
    // panels have fixed colors, so their text colors should also be fixed.
    fn foreground(self, buf: &mut String, t: Tone, fill: Fill) {
        if self == Self::Auto {
            if fill == Fill::Focus {
                buf.push_str("\x1b[39m");
                return;
            }
            let code = match t {
                Text | Muted | Dim | Match => Some(39),
                Accent => Some(34),
                Teal => Some(36),
                Ok => Some(32),
                Warn => Some(33),
                Red => Some(31),
                Violet => Some(35),
                White | Chevron | Gold => None,
            };
            if let Some(index) = code {
                let _ = write!(buf, "\x1b[{index}m");
                if t == Dim {
                    buf.push_str("\x1b[2m")
                }
                return;
            }
        }
        let (a, b) = match t {
            Match | Text => (0x233431, 0xcad3f5),
            Muted => (0x415653, 0xb5bfde),
            Dim => (0x576b65, 0x97a3c6),
            Accent => (0x1c538e, 0x91b9ff),
            Teal => (0x006862, 0x8bd5ca),
            Ok => (0x216338, 0xa6da95),
            Warn => (0x83470c, 0xefd197),
            Red => (0xa13047, 0xf38ba8),
            Violet => (0x734288, 0xc6a0f6),
            White => (0xffffff, 0xffffff),
            Chevron => (0xefefef, 0xefefef),
            Gold => (0xf7b65b, 0xf7b65b),
        };
        rgb(buf, 38, if self == Self::Night { b } else { a });
    }
    fn bg(self, f: Fill) -> Option<u32> {
        match f {
            Fill::None => None,
            Fill::Question => Some(0x464959),
            Fill::Editor => Some(0x3d4051),
            Fill::Focus if self == Self::Auto => None,
            Fill::Focus => Some(if self == Self::Night {
                0x37445c
            } else {
                0xc3d7d0
            }),
        }
    }
}
fn rgb(buf: &mut String, code: u8, c: u32) {
    let _ = write!(
        buf,
        "\x1b[{code};2;{};{};{}m",
        c >> 16,
        (c >> 8) & 255,
        c & 255
    );
}
pub fn safe(s: &str) -> String {
    // No ESC, C1, cursor positioning, OSC, bidi overrides or embedded carriage returns.
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\n' => out.push(c),
            '\t' => out.push_str("    "),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}' => {
                out.push('�')
            }
            _ if c.is_control() => {
                if c != '\r' {
                    out.push('�')
                }
            }
            _ => out.push(c),
        }
    }
    out
}
pub fn width(s: &str) -> usize {
    s.width()
}
pub fn clip(s: &str, max: usize) -> String {
    if s.width() <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut used = 1;
    let mut result = String::new();
    for g in s.graphemes(true) {
        used += g.width();
        if used > max {
            break;
        }
        result.push_str(g)
    }
    result.push('…');
    result
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub tone: Tone,
    pub bold: bool,
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Line {
    pub spans: Vec<Span>,
    pub fill: Fill,
    pub len: usize,
}
impl Line {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn one(t: Tone, s: &str) -> Self {
        let mut l = Self::new();
        l.add(t, s);
        l
    }
    pub fn filled(fill: Fill) -> Self {
        Self {
            fill,
            ..Self::default()
        }
    }
    pub fn add(&mut self, t: Tone, s: &str) {
        self.put(t, false, s)
    }
    pub fn strong(&mut self, t: Tone, s: &str) {
        self.put(t, true, s)
    }
    pub fn put(&mut self, t: Tone, b: bool, s: &str) {
        if s.is_empty() {
            return;
        }
        self.len += s.width();
        if let Some(v) = self.spans.last_mut().filter(|v| v.tone == t && v.bold == b) {
            v.text.push_str(s)
        } else {
            self.spans.push(Span {
                text: s.to_string(),
                tone: t,
                bold: b,
            })
        }
    }
    pub fn append(&mut self, l: &Line) {
        for v in &l.spans {
            self.put(v.tone, v.bold, &v.text)
        }
    }
    pub fn space(&mut self, n: usize) {
        self.add(Text, &" ".repeat(n))
    }
    pub fn right(&mut self, l: &Line, w: usize) {
        if self.len + l.len < w {
            self.space(w - self.len - l.len);
            self.append(l)
        }
    }
    pub fn plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
    pub fn mark(&mut self, query: &str) {
        if query.is_empty() {
            return;
        }
        let plain = self.plain().to_ascii_lowercase();
        let q = query.to_ascii_lowercase();
        let mut matches = plain
            .match_indices(&q)
            .map(|(i, _)| i..i + q.len())
            .peekable();
        if matches.peek().is_none() {
            return;
        }
        let mut marked = Self::filled(self.fill);
        let mut pos = 0;
        for span in &self.spans {
            let end = pos + span.text.len();
            let mut i = pos;
            while i < end {
                while matches.peek().is_some_and(|m| m.end <= i) {
                    matches.next();
                }
                let (to, hit) = match matches.peek() {
                    Some(m) if m.start <= i => (end.min(m.end), true),
                    Some(m) => (end.min(m.start), false),
                    None => (end, false),
                };
                marked.put(
                    if hit { Match } else { span.tone },
                    hit || span.bold,
                    &span.text[i - pos..to - pos],
                );
                i = to;
            }
            pos = end;
        }
        *self = marked;
    }
    pub fn ansi(&self, theme: Theme, cols: usize) -> String {
        let mut s = String::from("\x1b[0m");
        if let Some(bg) = theme.bg(self.fill) {
            rgb(&mut s, 48, bg)
        } else if self.fill == Fill::Focus {
            s.push_str("\x1b[7m")
        }
        let mut left = cols;
        for span in &self.spans {
            if left == 0 {
                break;
            }
            let txt = if span.text.chars().any(|c| c.is_control()) {
                safe(&span.text).replace('\n', " ")
            } else {
                span.text.clone()
            };
            let short = clip(&txt, left);
            s.push_str("\x1b[22m");
            let tone = if span.tone == Match && self.fill == Fill::Question {
                White
            } else {
                span.tone
            };
            theme.foreground(&mut s, tone, self.fill);
            if span.bold {
                s.push_str("\x1b[1m")
            }
            if span.tone == Match {
                s.push_str("\x1b[7m");
            }
            s.push_str(&short);
            if span.tone == Match {
                s.push_str("\x1b[27m");
            }
            left = left.saturating_sub(short.width());
            if short.len() != txt.len() {
                break;
            }
        }
        if self.fill != Fill::None {
            s.push_str(&" ".repeat(left))
        } else if left > 0 {
            s.push_str("\x1b[K")
        }
        s.push_str("\x1b[0m");
        s
    }
}
pub fn wrap(l: &Line, w: usize) -> Vec<Line> {
    let w = w.max(2);
    if l.len <= w {
        return vec![l.clone()];
    }
    let mut rows = vec![];
    let mut row = Line::new();
    for part in &l.spans {
        for word in part.text.split_word_bounds() {
            let size = word.width();
            if size <= w && size + row.len > w && !word.trim().is_empty() {
                rows.push(std::mem::take(&mut row));
            }
            for g in word.graphemes(true) {
                if row.len + g.width() > w {
                    rows.push(std::mem::take(&mut row))
                }
                row.put(part.tone, part.bold, g);
            }
        }
    }
    rows.push(row);
    rows
}
pub fn card(text: &str, cols: usize) -> Vec<Line> {
    let mut rows = vec![Line::filled(Fill::Question)];
    for raw in safe(text).split('\n') {
        for l in wrap(&Line::one(White, raw), cols.saturating_sub(3)) {
            let mut row = Line::filled(Fill::Question);
            if rows.len() == 1 {
                row.strong(Chevron, "› ")
            } else {
                row.space(2)
            }
            row.append(&l);
            rows.push(row);
        }
    }
    rows.push(Line::filled(Fill::Question));
    rows
}

fn inline(s: &str, base: Tone, bold: bool) -> Line {
    let mut row = Line::new();
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(t) = rest.strip_prefix('[') {
            if let Some((label, target)) = t.split_once("](") {
                if let Some((url, after)) = target.split_once(')') {
                    if !label.contains('[') {
                        row.strong(Accent, label);
                        if url != label {
                            row.add(Dim, &format!(" ({url})"))
                        }
                        rest = after;
                        continue;
                    }
                }
            }
        }
        let mut handled = false;
        for (marker, tone, weight) in [("**", base, true), ("__", base, true), ("`", Teal, false)] {
            if let Some((v, after)) = rest.strip_prefix(marker).and_then(|x| x.split_once(marker)) {
                if !v.is_empty() {
                    if tone == Teal {
                        for g in v.graphemes(true) {
                            row.put(Teal, g.chars().any(char::is_numeric), g)
                        }
                    } else {
                        row.put(tone, weight, v)
                    }
                    rest = after;
                    handled = true;
                    break;
                }
            }
        }
        if !handled {
            let n = rest
                .char_indices()
                .skip(1)
                .find(|(_, c)| matches!(c, '*' | '_' | '`' | '['))
                .map_or(rest.len(), |(i, _)| i);
            row.put(base, bold, &rest[..n]);
            rest = &rest[n..];
        }
    }
    row
}
pub fn markdown(text: &str, cols: usize, bullet: bool, highlight: bool) -> Vec<Line> {
    let mut result = vec![];
    let mut fence = false;
    let mut language = String::new();
    let mut first = bullet;
    for raw in safe(text).split('\n') {
        let s = raw.trim_start();
        if s.starts_with("```") || s.starts_with("~~~") {
            fence = !fence;
            if fence {
                language = s[3..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
            }
            if fence && !s[3..].trim().is_empty() {
                result.push(Line::one(Dim, &format!("  {}", s[3..].trim())));
            }
            continue;
        }
        if raw.trim().is_empty() && !fence {
            if !result.is_empty() && result.last().unwrap().len > 0 {
                result.push(Line::new())
            }
            continue;
        }
        let mut row = if fence && highlight && !language.is_empty() {
            crate::syntax::highlight(&language, raw)
        } else if fence {
            let t = match raw.chars().next() {
                Some('+') => Ok,
                Some('-') => Red,
                _ => Teal,
            };
            Line::one(t, raw)
        } else if s.starts_with('#') && s.trim_start_matches('#').starts_with(' ') {
            inline(s.trim_start_matches('#').trim_start(), Accent, true)
        } else if let Some(v) = s.strip_prefix("> ") {
            let mut l = Line::one(Dim, "│ ");
            l.append(&inline(v, Muted, false));
            l
        } else if let Some(v) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
            let mut l = Line::new();
            l.space(raw.len() - s.len());
            l.add(Dim, "· ");
            l.append(&inline(v, Text, false));
            l
        } else {
            inline(raw, Text, false)
        };
        if row.len == 0 {
            row.space(1)
        }
        for l in wrap(&row, cols.saturating_sub(3)) {
            let mut line = Line::one(Dim, if first { "• " } else { "  " });
            first = false;
            line.append(&l);
            result.push(line)
        }
    }
    while result.last().is_some_and(|l| l.len == 0) {
        result.pop();
    }
    result
}
