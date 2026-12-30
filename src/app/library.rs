use super::*;
use crate::text::clip;
use crossterm::event::{KeyCode as Key, KeyEvent, KeyModifiers as Mod};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Library {
    sessions: Vec<(String, String, String)>,
    next: Option<String>,
    filter: String,
    rename: Option<(String, String)>,
    query: String,
    pub highlight: String,
    pub jump_to: Option<usize>,
    hit: Option<usize>,
}
impl Library {
    pub fn clear_search(&mut self) {
        self.highlight.clear();
        self.jump_to = None;
        self.hit = None;
    }
    pub(super) fn reset_list(&mut self) {
        self.sessions.clear();
        self.next = None;
        self.filter.clear();
        self.rename = None;
    }
}

fn matches(text: &str, query: &str) -> bool {
    text.to_ascii_lowercase()
        .contains(&query.to_ascii_lowercase())
}
fn sample(s: &str, q: &str) -> String {
    let compact = words(s);
    let pos = compact
        .to_ascii_lowercase()
        .find(&q.to_ascii_lowercase())
        .unwrap_or(0);
    let start = compact[..pos]
        .char_indices()
        .rev()
        .nth(10)
        .map_or(0, |(n, _)| n);
    format!(
        "{}{}",
        if start > 0 { "…" } else { "" },
        clip(&compact[start..], 70)
    )
}

impl App {
    pub(super) fn remember_session(&mut self) {
        if self.demo {
            return;
        }
        if let Some(id) = self.sid.clone() {
            let path = self.cwd.to_string_lossy().into_owned();
            self.save(&["projects", &path, "last"], json!(id));
        }
    }
    pub(super) fn session_page(&mut self, r: &V) {
        for entry in array(r, "sessions") {
            let Some(id) = entry["sessionId"].as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            if self.library.sessions.iter().any(|x| x.0 == id) {
                continue;
            }
            let title = entry["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(id);
            let date = strv(entry, "updatedAt")
                .chars()
                .take(16)
                .collect::<String>()
                .replace('T', " ");
            self.library
                .sessions
                .push((id.to_owned(), words(title), date));
        }
        self.library.next = r["nextCursor"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        self.render_library(None);
    }
    pub(super) fn demo_sessions(&mut self) {
        self.library.reset_list();
        self.session_page(&json!({"sessions":[
            {"sessionId":"preview","title":"agy-ui 功能開發","updatedAt":"今天"},
            {"sessionId":"demo-tools","title":"檢查 Git 變更與工具結果","updatedAt":"昨天"}
        ]}));
    }
    fn render_library(&mut self, selected: Option<&str>) {
        let mut rows = Vec::new();
        let q = &self.library.filter;
        for (id, title, when) in &self.library.sessions {
            let meta = self.prefs.meta(&self.cwd, id);
            let name = meta["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(title);
            if ![name, title, id].iter().any(|s| matches(s, q)) {
                continue;
            }
            let pinned = meta["star"] == true;
            let mark = if pinned { "★ " } else { "  " };
            let current = if Some(id) == self.sid.as_ref() {
                "使用中  "
            } else {
                ""
            };
            rows.push((
                !pinned,
                OptionRow::new(
                    format!("{mark}{name}"),
                    format!("{current}{when}"),
                    Action::Load(id.clone()),
                ),
            ));
        }
        rows.sort_by_key(|x| x.0);
        let mut rows: Vec<_> = rows.into_iter().map(|(_, r)| r).collect();
        if let Some(c) = self.library.next.as_ref() {
            rows.push(OptionRow::new(
                "載入更多對話",
                "保留篩選條件",
                Action::More(c.clone()),
            ));
        }
        if q.is_empty() {
            rows.push(OptionRow::new(
                "開始新對話",
                "",
                Action::Local("/new".into()),
            ));
        }
        let mut menu = Menu::new("目前目錄的對話", rows);
        menu.panel = Panel::Sessions;
        menu.info = format!("搜尋 › {}▏\nCtrl P 收藏   Ctrl E 改名   Ctrl U 清除", q);
        if menu.options.is_empty() {
            menu.info.push_str("\n沒有符合的對話");
        }
        if let Some(id) = selected {
            menu.sel = menu
                .options
                .iter()
                .position(|o| matches!(&o.action,Action::Load(s) if s==id))
                .unwrap_or(0);
        }
        self.menu = Some(menu);
    }
    pub(super) fn search(&mut self, q: &str) {
        self.library.query = q.to_string();
        if q.is_empty() {
            self.render_find();
            return;
        }
        if let Some(i) = self.hits(q).last() {
            self.jump(*i);
        } else {
            self.render_find();
        }
    }
    fn hits(&self, q: &str) -> Vec<usize> {
        if q.is_empty() {
            return vec![];
        }
        self.items
            .iter()
            .enumerate()
            .filter(|(_, e)| matches(&e.text, q) || matches(&e.detail, q))
            .map(|(i, _)| i)
            .collect()
    }
    fn render_find(&mut self) {
        let q = &self.library.query;
        let rows: Vec<_> = self
            .hits(q)
            .into_iter()
            .rev()
            .map(|i| {
                let e = &self.items[i];
                let text = if matches(&e.text, q) {
                    &e.text
                } else {
                    &e.detail
                };
                OptionRow::new(
                    format!("{}  {}", e.kind.label(), sample(text, q)),
                    format!("#{}", i + 1),
                    Action::Jump(i),
                )
            })
            .collect();
        let mut m = Menu::new("搜尋目前對話", rows);
        m.panel = Panel::Find;
        m.info = format!(
            "搜尋 › {q}▏\n{} 則符合 · Enter 跳轉 · F3 下一則 · Ctrl G 返回",
            m.options.len()
        );
        self.menu = Some(m);
    }
    pub(super) fn jump(&mut self, i: usize) {
        self.library.highlight = self.library.query.clone();
        self.library.hit = Some(i);
        self.library.jump_to = Some(i);
        self.tip.clear();
    }
    pub fn next_hit(&mut self, back: bool) {
        let hits = self.hits(&self.library.highlight);
        if hits.is_empty() {
            self.search("");
            return;
        }
        let current = hits
            .iter()
            .position(|i| Some(*i) == self.library.hit)
            .unwrap_or(0);
        let step = if back { hits.len() - 1 } else { 1 };
        self.library.query = self.library.highlight.clone();
        self.jump(hits[(current + step) % hits.len()]);
    }
    fn update_field(&mut self, insert: &str, backspace: bool, clear: bool) {
        let Some(panel) = self.menu.as_ref().map(|m| m.panel) else {
            return;
        };
        let field = match panel {
            Panel::Find => &mut self.library.query,
            Panel::Sessions => &mut self.library.filter,
            Panel::Rename => &mut self.library.rename.as_mut().unwrap().1,
            _ => return,
        };
        if clear {
            field.clear();
        } else if backspace {
            field.truncate(
                field
                    .grapheme_indices(true)
                    .next_back()
                    .map_or(0, |(n, _)| n),
            );
        } else {
            let left = 120usize.saturating_sub(field.chars().count());
            field.extend(safe(insert).replace('\n', " ").chars().take(left));
        }
        match panel {
            Panel::Find => self.render_find(),
            Panel::Sessions => self.render_library(None),
            Panel::Rename => {
                self.menu.as_mut().unwrap().info =
                    format!("名稱 › {field}▏\n僅在本機生效 · Ctrl U 清空 · 留白恢復原名")
            }
            _ => {}
        }
    }
    pub fn menu_paste(&mut self, s: &str) {
        self.update_field(s, false, false);
    }
    pub fn menu_key(&mut self, key: KeyEvent) -> bool {
        let m = self.menu.as_ref().unwrap();
        let panel = m.panel;
        let ctrl = key.modifiers.contains(Mod::CONTROL);
        if let Panel::Diff(staged) = panel {
            match key.code {
                Key::Tab | Key::BackTab => self.diff_menu(!staged),
                Key::Up | Key::Down => self.scroll_by(key.code == Key::Up, 1),
                Key::Home => self.menu.as_mut().unwrap().offset = 0,
                Key::End => self.menu.as_mut().unwrap().offset = usize::MAX,
                _ => return false,
            }
            return true;
        }
        if !matches!(panel, Panel::Find | Panel::Sessions | Panel::Rename) {
            return false;
        }
        if panel == Panel::Rename {
            if matches!(key.code, Key::Esc | Key::Enter) {
                let (id, name) = self.library.rename.take().unwrap();
                if key.code == Key::Enter {
                    self.save_session(&id, "name", json!(words(&name)));
                }
                self.render_library(Some(&id));
                return true;
            }
        } else if panel == Panel::Sessions && ctrl && matches!(key.code, Key::Char('p' | 'e')) {
            let Some(Action::Load(id)) = m.options.get(m.sel).map(|o| o.action.clone()) else {
                return true;
            };
            let meta = self.prefs.meta(&self.cwd, &id);
            if key.code == Key::Char('p') {
                self.save_session(&id, "star", json!(meta["star"] != true));
                self.render_library(Some(&id));
            } else {
                self.library.rename = Some((id, meta["name"].as_str().unwrap_or("").to_string()));
                let mut menu = Menu::new("重新命名對話", vec![]);
                menu.panel = Panel::Rename;
                self.menu = Some(menu);
                self.update_field("", false, false);
            }
            return true;
        }
        match key.code {
            Key::Char('u') if ctrl => self.update_field("", false, true),
            Key::Char(c) if !ctrl && !c.is_control() => {
                self.update_field(&c.to_string(), false, false)
            }
            Key::Backspace => self.update_field("", true, false),
            _ => return false,
        }
        true
    }
    fn save_session(&mut self, id: &str, field: &str, value: V) {
        let path = self.cwd.to_string_lossy().into_owned();
        self.save(&["projects", &path, "sessions", id, field], value);
    }
}
