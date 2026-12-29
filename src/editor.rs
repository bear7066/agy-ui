use crate::text::{safe, width};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Editor {
    pub value: String,
    pos: usize,
    history: Vec<String>,
    at: Option<usize>,
    scratch: String,
}

impl Editor {
    pub fn replace(&mut self, v: String) {
        self.value = v;
        self.pos = self.value.len();
        self.at = None;
    }
    pub fn submit(&mut self) -> String {
        self.at = None;
        self.pos = 0;
        let v = std::mem::take(&mut self.value);
        if self.history.last() != Some(&v) {
            self.history.push(v.clone())
        }
        v
    }
    pub fn insert(&mut self, s: &str) {
        let text = safe(&s.replace("\r\n", "\n").replace('\r', "\n"));
        self.at = None;
        self.value.insert_str(self.pos, &text);
        self.pos += text.len();
        if self.pos != self.value.len()
            && !self
                .value
                .grapheme_indices(true)
                .any(|(n, _)| n == self.pos)
        {
            self.pos = self
                .value
                .grapheme_indices(true)
                .find(|(n, _)| *n > self.pos)
                .map_or(self.value.len(), |(n, _)| n);
        }
    }
    pub fn left(&mut self) {
        self.pos = self.value[..self.pos]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    pub fn right(&mut self) {
        if let Some(c) = self.value[self.pos..].graphemes(true).next() {
            self.pos += c.len()
        }
    }
    pub fn home(&mut self) {
        self.pos = self.value[..self.pos].rfind('\n').map_or(0, |n| n + 1)
    }
    pub fn end(&mut self) {
        self.pos += self.value[self.pos..]
            .find('\n')
            .unwrap_or(self.value.len() - self.pos)
    }
    pub fn back(&mut self) {
        let end = self.pos;
        self.left();
        self.value.drain(self.pos..end);
        self.at = None
    }
    pub fn delete(&mut self) {
        let start = self.pos;
        self.right();
        self.value.drain(start..self.pos);
        self.pos = start;
        self.at = None
    }
    pub fn before(&mut self) {
        let n = self.pos;
        self.home();
        self.value.drain(self.pos..n);
    }
    pub fn after(&mut self) {
        let n = self.pos;
        self.end();
        self.value.drain(n..self.pos);
        self.pos = n;
    }
    pub fn del_word(&mut self) {
        let n = self.pos;
        let v = self.value[..n].trim_end();
        self.pos = v
            .rfind(char::is_whitespace)
            .map_or(0, |i| i + v[i..].chars().next().unwrap().len_utf8());
        self.value.drain(self.pos..n);
    }
    pub fn rows(&self, cols: usize) -> (Vec<&str>, usize, usize) {
        let mut start = 0;
        let mut x = 0;
        let mut rows = Vec::new();
        let mut cursor = (0, 0);
        for (n, g) in self.value.grapheme_indices(true) {
            let size = width(g);
            if x + size > cols && x > 0 {
                rows.push(&self.value[start..n]);
                start = n;
                x = 0
            }
            if n == self.pos {
                cursor = (rows.len(), x)
            }
            if g == "\n" {
                rows.push(&self.value[start..n]);
                start = n + 1;
                x = 0
            } else {
                x += size
            }
        }
        if x >= cols {
            rows.push(&self.value[start..]);
            start = self.value.len();
            x = 0
        }
        if self.pos == self.value.len() {
            cursor = (rows.len(), x)
        }
        rows.push(&self.value[start..]);
        (rows, cursor.0, cursor.1)
    }
    pub fn vertical(&mut self, up: bool, cols: usize) {
        let (rows, y, x) = self.rows(cols);
        if self.at.is_none() && ((up && y > 0) || (!up && y + 1 < rows.len())) {
            let dst = rows[if up { y - 1 } else { y + 1 }];
            let mut new = dst.as_ptr() as usize - self.value.as_ptr() as usize;
            let mut xx = 0;
            for c in dst.graphemes(true) {
                xx += width(c);
                if xx > x {
                    break;
                }
                new += c.len()
            }
            self.pos = new;
            return;
        }
        let total = self.history.len();
        if up && total > 0 {
            if self.at.is_none() {
                self.scratch = self.value.clone()
            }
            let dest = self.at.unwrap_or(total).saturating_sub(1);
            self.replace(self.history[dest].clone());
            self.at = Some(dest);
        } else if !up {
            if let Some(at) = self.at {
                if at + 1 < total {
                    self.replace(self.history[at + 1].clone());
                    self.at = Some(at + 1)
                } else {
                    let v = std::mem::take(&mut self.scratch);
                    self.replace(v)
                }
            }
        }
    }
}
