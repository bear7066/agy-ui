//! Lightweight, line-oriented color for fenced snippets. Preserve every character.
use crate::text::{Line, Tone::*};

pub fn diff(s: &str) -> Line {
    let tone = if s.starts_with("diff --git") || s.starts_with("@@") || s.starts_with("index ") {
        Accent
    } else if s.starts_with("+++ ") || s.starts_with("--- ") {
        Violet
    } else if s.starts_with('+') {
        Ok
    } else if s.starts_with(['-', '−']) {
        Red
    } else {
        Text
    };
    Line::one(tone, s)
}
pub fn highlight(lang: &str, mut s: &str) -> Line {
    let hash = match lang {
        "diff" | "patch" => return diff(s),
        "python" | "py" | "bash" | "shell" | "zsh" | "sh" | "console" | "yaml" | "yml" | "toml" => {
            true
        }
        "rust" | "rs" | "js" | "javascript" | "typescript" | "ts" | "jsx" | "tsx" | "go"
        | "json" | "c" | "cpp" => false,
        _ => return Line::one(Teal, s),
    };
    let mut row = Line::new();
    let mut beginning = true;
    while let Some(first) = s.chars().next() {
        if (hash && first == '#') || (!hash && s.starts_with("//")) {
            row.add(Dim, s);
            break;
        }
        let mut n = first.len_utf8();
        let mut bold = false;
        let tone = if matches!(first, '"' | '\'' | '\x60')
            && !(first == '\'' && matches!(lang, "rust" | "rs") && !s[1..].contains('\''))
        {
            let mut escaped = false;
            for c in s[n..].chars() {
                n += c.len_utf8();
                if !escaped && c == first {
                    break;
                }
                escaped = !escaped && c == '\\';
            }
            Ok
        } else if first.is_ascii_digit() {
            n = s
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_'))
                .count();
            bold = true;
            Warn
        } else if first.is_alphabetic() || first == '_' || first == '$' {
            n = s
                .char_indices()
                .find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '_' | '$')))
                .map_or(s.len(), |(i, _)| i);
            match &s[..n] {
                "let" | "mut" | "const" | "fn" | "pub" | "mod" | "impl" | "use" | "trait"
                | "struct" | "enum" | "match" | "if" | "else" | "elif" | "return" | "break"
                | "continue" | "def" | "import" | "from" | "as" | "class" | "for" | "of" | "in"
                | "while" | "with" | "try" | "catch" | "except" | "finally" | "raise" | "async"
                | "await" | "yield" | "function" | "export" | "var" | "new" | "type"
                | "default" | "switch" | "case" | "then" | "fi" | "done" | "do" | "esac"
                | "local" | "set" | "and" | "or" | "not" | "where" | "loop" | "ref" | "self"
                | "super" => {
                    bold = true;
                    Violet
                }
                "true" | "false" | "True" | "False" | "None" | "null" | "undefined" | "Some"
                | "Ok" | "Err" => Warn,
                word if word.starts_with('$') => Accent,
                _ if s[n..].starts_with(['(', '!']) || (hash && beginning) => Teal,
                _ => Text,
            }
        } else {
            Text
        };
        beginning &= first.is_whitespace();
        row.put(tone, bold, &s[..n]);
        s = &s[n..];
    }
    row
}
