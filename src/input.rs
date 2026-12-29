use crate::app::{Action, App};
use crate::view::is_dark;
use crossterm::event::{Event, KeyCode as Key, KeyEventKind, KeyModifiers as Mod, MouseEventKind};

impl App {
    pub fn scroll_by(&mut self, up: bool, amount: usize) {
        if let Some(menu) = &mut self.menu {
            menu.offset = if up {
                menu.offset.saturating_sub(amount)
            } else {
                menu.offset.saturating_add(amount)
            };
            return;
        }
        let last = self.doc_h.saturating_sub(self.view_h);
        let n = self.scroll.unwrap_or(last);
        let offset = if up {
            n.saturating_sub(amount)
        } else {
            n.saturating_add(amount).min(last)
        };
        self.scroll = (offset < last).then_some(offset)
    }
    fn escape_menu(&mut self) {
        if self.menu.take().is_some_and(|m| m.permission) {
            self.perform(Action::Decide(None))
        }
    }
    pub fn input(&mut self, event: Event, cols: usize) {
        let key = match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => k,
            Event::Paste(s) if self.menu.is_none() => {
                self.editor.insert(&s);
                self.tip.clear();
                self.ask_exit = false;
                return;
            }
            Event::Mouse(m) => {
                match m.kind {
                    MouseEventKind::ScrollUp => self.scroll_by(true, 3),
                    MouseEventKind::ScrollDown => self.scroll_by(false, 3),
                    _ => {}
                }
                return;
            }
            _ => return,
        };
        let ctrl = key.modifiers.contains(Mod::CONTROL);
        let alt = key.modifiers.intersects(Mod::ALT | Mod::SHIFT);
        let ch = if let Key::Char(c) = key.code {
            c.to_ascii_lowercase()
        } else {
            '\0'
        };
        let page = self.view_h.saturating_sub(2).max(3);
        if key.code == Key::PageUp || key.code == Key::PageDown {
            self.scroll_by(
                key.code == Key::PageUp,
                if self.menu.is_some() { 3 } else { page },
            );
            return;
        }
        if self.menu.is_some() {
            if matches!(key.code, Key::Esc) || (ctrl && matches!(ch, 'c' | 'd')) {
                self.escape_menu();
                return;
            }
            let m = self.menu.as_mut().unwrap();
            let n = m.options.len();
            if n == 0 {
                return;
            }
            match key.code {
                Key::Up | Key::BackTab => {
                    m.sel = (m.sel + n - 1) % n;
                    m.offset = 0
                }
                Key::Down | Key::Tab => {
                    m.sel = (m.sel + 1) % n;
                    m.offset = 0
                }
                Key::Home => m.sel = 0,
                Key::End => m.sel = n - 1,
                Key::Enter if key.kind == KeyEventKind::Press => {
                    let act = m.options[m.sel].action.clone();
                    if m.title == "指令" && !self.editor.value.is_empty() {
                        self.editor.replace(String::new())
                    }
                    self.menu = None;
                    self.perform(act);
                    self.dark = is_dark(&self.theme);
                }
                _ => {}
            }
            return;
        }
        if ctrl && ch == 'c' {
            if self.busy.is_some() {
                self.cancel()
            } else if !self.editor.value.is_empty() {
                self.editor.replace(String::new());
                self.tip = "草稿已清除".into()
            } else if self.ask_exit {
                self.exit = true
            } else {
                self.ask_exit = true;
                self.tip = "再按一次 Ctrl C 結束".into()
            }
            return;
        }
        if ctrl && ch == 'd' {
            if self.busy.is_some() {
                self.cancel()
            } else if self.editor.value.is_empty() || self.ask_exit {
                self.exit = true
            } else {
                self.ask_exit = true;
                self.tip = "草稿尚未送出，再按 Ctrl D 放棄並結束".into()
            }
            return;
        }
        self.ask_exit = false;
        self.tip.clear();
        if ctrl {
            match ch {
                'j' => self.editor.insert("\n"),
                'a' => self.editor.home(),
                'e' => self.editor.end(),
                'u' => self.editor.before(),
                'k' => self.editor.after(),
                'w' => self.editor.del_word(),
                'g' => self.scroll = None,
                'h' => self.editor.back(),
                'l' => {
                    self.local("/retry");
                }
                'r' => {
                    self.local("/resume");
                }
                'n' => {
                    self.local("/new");
                }
                't' => {
                    self.local("/tools");
                }
                'p' => self.editor.vertical(true, cols.saturating_sub(3).max(2)),
                'b' => self.editor.left(),
                'f' => self.editor.right(),
                _ => {}
            }
            return;
        }
        match key.code {
            Key::Esc if self.busy.is_some() => self.cancel(),
            Key::Esc => self.scroll = None,
            Key::Enter if alt => self.editor.insert("\n"),
            Key::Enter => self.submit(),
            Key::Backspace => self.editor.back(),
            Key::Delete => self.editor.delete(),
            Key::Left => self.editor.left(),
            Key::Right => self.editor.right(),
            Key::Home => self.editor.home(),
            Key::End => self.editor.end(),
            Key::Up | Key::Down if alt => self.scroll_by(key.code == Key::Up, 3),
            Key::Up | Key::Down => self
                .editor
                .vertical(key.code == Key::Up, cols.saturating_sub(3).max(2)),
            Key::Tab if self.editor.value.is_empty() || self.editor.value.starts_with('/') => {
                self.command_menu()
            }
            Key::Tab => self.editor.insert("    "),
            Key::F(1) => {
                self.local("/help");
            }
            Key::Char(c) if !c.is_control() => self.editor.insert(&c.to_string()),
            _ => {}
        }
    }
}
