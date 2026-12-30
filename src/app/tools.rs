use super::*;
use crate::text::clip;
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::User => "提問",
            Kind::Agent => "回覆",
            Kind::Tool => "工具",
            Kind::Note => "備註",
            Kind::Plan => "計畫",
            Kind::Error => "錯誤",
        }
    }
}
pub fn code_blocks(text: &str) -> Vec<(String, String)> {
    let mut blocks = vec![];
    let mut fence = None;
    let mut lang = String::new();
    let mut body = String::new();
    for line in text.split_inclusive('\n') {
        let s = line.trim_start();
        if let Some(marker) = fence {
            if s.trim_end() == marker {
                blocks.push((std::mem::take(&mut lang), std::mem::take(&mut body)));
                fence = None;
            } else {
                body.push_str(line);
            }
        } else if s.starts_with("\x60\x60\x60") || s.starts_with("~~~") {
            let marker = s.chars().next().unwrap();
            let n = s.chars().take_while(|c| *c == marker).count();
            fence = Some(&s[..n]);
            lang = s[n..].trim().to_owned();
        }
    }
    blocks
}

fn write_export(path: &Path, data: &str) -> std::io::Result<()> {
    let mut f = fs::OpenOptions::new()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(path)?;
    if let Err(e) = f.write_all(data.as_bytes()).and_then(|_| f.sync_all()) {
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}
const SHORTCUTS: &[(&str, &str)] = &[
    ("/find", "搜尋"),
    ("/copy", "複製"),
    ("/diff", "Git 變更"),
    ("/resume", "對話清單"),
    ("/queue", "排隊訊息"),
    ("/settings", "偏好設定"),
    ("/tools", "工具輸出"),
    ("/theme", "配色"),
    ("/mouse", "滑鼠"),
];

impl App {
    pub(super) fn save(&mut self, keys: &[&str], value: V) {
        if let Err(e) = self.prefs.set(keys, value) {
            self.push(Kind::Error, format!("無法儲存個人設定 · {e}"));
        }
    }
    pub fn key_binding(&self, n: u8) -> &str {
        self.prefs.data["keys"][format!("F{n}")]
            .as_str()
            .filter(|s| SHORTCUTS.iter().any(|(key, _)| s == key))
            .unwrap_or(match n {
                2 => "/find",
                4 => "/copy",
                5 => "/diff",
                6 => "/queue",
                _ => "",
            })
    }
    pub(super) fn choose_shortcut(&mut self, n: u8) {
        let rows = SHORTCUTS
            .iter()
            .map(|(name, label)| OptionRow::new(*name, *label, Action::Bind(n, name.to_string())))
            .collect();
        self.menu = Some(Menu::new(&format!("設定 F{n}"), rows));
    }
    pub(super) fn bind_key(&mut self, n: u8, cmd: String) {
        self.save(&["keys", &format!("F{n}")], json!(cmd));
        self.tip = format!("F{n} · {cmd}");
    }
    pub(super) fn toggle_highlight(&mut self) {
        let on = !self.prefs.enabled("highlight", true);
        self.save(&["highlight"], json!(on));
        for e in &mut self.items {
            e.cache = None
        }
        self.tip = "已切換語法上色".into();
    }
    pub(super) fn toggle_frame(&mut self) {
        self.save(&["frame"], json!(!self.prefs.enabled("frame", false)));
        self.tip = "已切換輸入框樣式".into();
    }
    fn settings(&mut self) {
        let on = |b| if b { "開啟" } else { "關閉" };
        let mut rows = vec![
            OptionRow::new("終端配色", &self.theme, Action::Local("/theme".into())),
            OptionRow::new("滑鼠捲動", on(self.mouse), Action::Local("/mouse".into())),
            OptionRow::new(
                "展開工具輸出",
                on(self.details),
                Action::Local("/tools".into()),
            ),
            OptionRow::new(
                "語法上色",
                on(self.prefs.enabled("highlight", true)),
                Action::Highlight,
            ),
            OptionRow::new(
                "圓角輸入框",
                on(self.prefs.enabled("frame", false)),
                Action::Frame,
            ),
            OptionRow::new(
                "tmux 背景通知",
                on(self.prefs.enabled("notify", false)),
                Action::Local("/notify".into()),
            ),
        ];
        for n in [2, 4, 5, 6] {
            rows.push(OptionRow::new(
                format!("自訂 F{n}"),
                self.key_binding(n),
                Action::Shortcut(n),
            ));
        }
        let mut menu = Menu::new("偏好設定", rows);
        menu.info = if self.demo {
            "預覽期間的變更只保留到離開".into()
        } else {
            "選擇後自動儲存 · Ctrl G 回到最新訊息".into()
        };
        self.menu = Some(menu);
    }
    pub(super) fn extra_command(&mut self, s: &str) -> bool {
        let (cmd, arg) = s
            .split_once(char::is_whitespace)
            .map_or((s, ""), |(c, a)| (c, a.trim()));
        match cmd {
            "/find" => self.search(arg),
            "/copy" => self.copy_menu(),
            "/diff" => self.diff_menu(matches!(arg, "--cached" | "--staged" | "staged")),
            "/queue" => self.queue_menu(),
            "/paste" => self.attach(None),
            "/image" => self.attach(Some(arg)),
            "/detach" => {
                self.tip = if self.images.pop().is_some() {
                    "已移除最後一張圖片"
                } else {
                    "沒有待送圖片"
                }
                .into()
            }
            "/export" => self.export(arg),
            "/settings" => self.settings(),
            "/notify" => {
                let on = !self.prefs.enabled("notify", false);
                self.save(&["notify"], json!(on));
                self.tip = if on {
                    "已開啟 tmux 背景通知"
                } else {
                    "已關閉 tmux 背景通知"
                }
                .into();
            }
            _ => return false,
        }
        true
    }
    pub fn diff_menu(&mut self, staged: bool) {
        let mut m = Menu::new(
            if staged {
                "Git · 已暫存"
            } else {
                "Git · 未暫存"
            },
            vec![],
        );
        m.panel = Panel::Diff(staged);
        m.info = "正在讀取 Git 變更…".into();
        self.diff_job = None;
        if self.demo {
            m.info=if staged{" README.md | 1 +\n 1 file changed, 1 insertion(+)\n@@ -1 +1,2 @@\n+Try agy-ui --demo"}else{" src/view.rs | 2 +-\n 1 file changed, 1 insertion(+), 1 deletion(-)\n@@ -1 +1 @@\n-let title = \"Chat\";\n+let title = \"agy-ui\";"}.into();
        } else {
            let (tx, rx) = std::sync::mpsc::channel();
            self.diff_job = Some(rx);
            let cwd = self.cwd.clone();
            std::thread::spawn(move || {
                let _ = tx.send(desktop::diff(&cwd, staged));
            });
        }
        self.menu = Some(m);
    }
    pub(super) fn poll_diff(&mut self) -> bool {
        let Some(job) = &self.diff_job else {
            return false;
        };
        let Ok(result) = job.try_recv() else {
            return false;
        };
        self.diff_job = None;
        if let Some(m) = self
            .menu
            .as_mut()
            .filter(|m| matches!(m.panel, Panel::Diff(_)))
        {
            m.diff_rows = None;
            m.info = result.unwrap_or_else(|e| e);
            return true;
        }
        false
    }
    pub(super) fn copy_text(&mut self, s: &str) {
        self.tip = match desktop::copy(s) {
            Ok(()) => format!("已複製 {} 個字元", s.chars().count()),
            Err(e) => e,
        };
    }
    fn reply(&self, i: usize) -> String {
        let begin = self.items[..i]
            .iter()
            .rposition(|e| e.kind == Kind::User)
            .map_or(0, |n| n + 1);
        self.items[begin..=i]
            .iter()
            .filter(|e| e.kind == Kind::Agent)
            .map(|e| e.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
    pub fn copy_latest(&mut self) {
        if let Some(i) = self.items.iter().rposition(|e| e.kind == Kind::Agent) {
            self.copy_text(&self.reply(i));
        } else {
            self.tip = "目前沒有回覆".into();
        }
    }
    fn copy_menu(&mut self) {
        let mut rows = vec![];
        let mut replied = false;
        let mut add = |label: &str, text: String| {
            if !text.is_empty() {
                rows.push(OptionRow::new(
                    label,
                    clip(&words(&text), 64),
                    Action::Copy(text),
                ));
            }
        };
        for (i, e) in self.items.iter().enumerate().rev() {
            match e.kind {
                Kind::User => replied = false,
                Kind::Agent => {
                    if !replied {
                        add("完整回覆", self.reply(i));
                        replied = true;
                    }
                    for (language, block) in code_blocks(&e.text) {
                        add(&format!("程式碼 · {language}"), block);
                    }
                }
                Kind::Tool => add(
                    &format!("工具 · {}", clip(&words(&e.text), 32)),
                    e.detail.clone(),
                ),
                _ => {}
            }
        }
        if rows.is_empty() {
            self.tip = "目前沒有可複製的內容".into();
            return;
        }
        self.menu = Some(Menu::new("複製到剪貼簿", rows));
    }
    fn export(&mut self, arg: &str) {
        if self.items.is_empty() {
            self.tip = "目前沒有對話可匯出".into();
            return;
        }
        let name = if arg.is_empty() {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            format!("agy-ui-{now}.md")
        } else {
            arg.trim_matches('"').trim_matches('\'').to_owned()
        };
        let path = self.cwd.join(name);
        let mut content = String::from("# agy-ui\n");
        for e in &self.items {
            content.push_str(&format!("\n## {}\n\n{}\n", e.kind.label(), safe(&e.text)));
            if !e.detail.is_empty() {
                content.push('\n');
                for line in safe(&e.detail).lines() {
                    content.push_str(&format!("    {line}\n"));
                }
            }
        }
        self.tip = match write_export(&path, &content) {
            Ok(()) => format!("已匯出 {}", path.display()),
            Err(e) => format!("未匯出 · {e}"),
        };
    }
}
