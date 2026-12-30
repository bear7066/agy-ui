use super::*;
pub(super) struct Turn {
    pub(super) sid: String,
    text: String,
    images: Vec<Image>,
}
impl Turn {
    fn label(&self) -> String {
        let mut label = self.text.clone();
        for img in &self.images {
            if !label.is_empty() {
                label.push('\n');
            }
            label.push_str(&format!("[圖片 · {}]", img.name));
        }
        label
    }
}
impl App {
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }
    fn accepts_images(&self) -> bool {
        self.demo || self.capabilities.pointer("/promptCapabilities/image") == Some(&V::Bool(true))
    }
    pub fn attach(&mut self, path: Option<&str>) {
        if !self.accepts_images() {
            self.tip = "目前的 agy 連線未提供圖片輸入".into();
            return;
        }
        if self.images.len() >= 4 {
            self.tip = "每則最多 4 張圖片".into();
            return;
        }
        let img = match path {
            None => Image::paste(),
            Some("") => {
                self.tip = "輸入 /image 圖片路徑，或按 Ctrl V 貼上圖片".into();
                return;
            }
            Some(p) => {
                let path = p.trim_matches('"').trim_matches('\'');
                let full = match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
                    (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
                    _ => self.cwd.join(path),
                };
                Image::file(&full)
            }
        };
        match img {
            Ok(img) => {
                self.images.push(img);
                self.tip = "已附加圖片 · Ctrl X 移除 · Enter 送出".into();
            }
            Err(e) => self.tip = e,
        }
    }
    pub fn submit(&mut self) {
        let text = self.editor.value.trim().to_string();
        if text.is_empty() && self.images.is_empty() {
            return;
        }
        if text == "/" {
            self.command_index = Some(0);
            return;
        }
        if text.starts_with('/') && self.local(&text) {
            self.editor.replace(String::new());
            return;
        }
        if self.waiting.is_some() || self.cancelling {
            self.tip = "草稿已保留，請等待連線或停止完成".into();
            return;
        }
        if !self.connected {
            self.tip = "已離線，草稿已保留。按 Ctrl L 重新連線。".into();
            return;
        }
        let Some(sid) = self.sid.clone() else {
            self.tip = "請用 Ctrl R 選擇對話或 Ctrl N 新增".into();
            return;
        };
        if !self.images.is_empty() && !self.accepts_images() {
            self.tip = "目前連線不支援圖片，草稿已保留".into();
            return;
        }
        if self.queue.len() >= 12
            || self
                .queue
                .iter()
                .flat_map(|t| &t.images)
                .chain(&self.images)
                .map(|i| i.bytes.len())
                .sum::<usize>()
                > 32 * 1024 * 1024
        {
            self.tip = "待送訊息上限 12 則，圖片合計最多 32 MiB，草稿已保留".into();
            return;
        }
        let msg = Turn {
            sid,
            text: self.editor.submit(),
            images: std::mem::take(&mut self.images),
        };
        if self.busy.is_some() || !self.queue.is_empty() {
            self.queue.push_back(msg);
            self.tip = format!("已排隊 · {} 則 · /queue 管理", self.queue.len());
        } else {
            self.scroll = None;
            self.library.clear_search();
            self.dispatch(msg);
        }
    }
    fn dispatch(&mut self, msg: Turn) {
        self.tip.clear();
        self.busy = Some(Instant::now());
        self.state = "回覆中".into();
        self.push(Kind::User, msg.label());
        if self.demo {
            if msg.text == "/permission" {
                self.permissions.push_back(json!({"id":100,"params":{"toolCall":{"title":"預覽權限請求","rawInput":{"command":"git status --short"}},"options":[{"optionId":"once","kind":"allow_once","name":"只限這次"}]}}));
                self.show_permission()
            } else {
                self.demo_step = 1;
                self.demo_clock = Instant::now()
            }
        } else {
            self.remember_session();
            self.call(
                Request::Prompt,
                "session/prompt",
                acp::prompt(&msg.sid, &msg.text, &msg.images),
            );
        }
    }
    pub(super) fn pause_queue(&mut self) {
        self.paused = !self.queue.is_empty();
    }
    pub(super) fn end_turn(&mut self, success: bool) {
        if !success {
            self.pause_queue();
            return;
        }
        if self.queue.is_empty() {
            self.notice("回覆完成");
        } else if !self.paused {
            self.continue_queue();
        }
    }
    pub(super) fn continue_queue(&mut self) {
        let Some(next) = self.queue.front() else {
            self.paused = false;
            return;
        };
        if self.busy.is_some()
            || self.waiting.is_some()
            || !self.connected
            || self.sid.as_ref() != Some(&next.sid)
            || (!next.images.is_empty() && !self.accepts_images())
        {
            self.tip = "檢查原對話、連線與圖片支援後再繼續".into();
            self.paused = true;
            return;
        }
        self.paused = false;
        let msg = self.queue.pop_front().unwrap();
        if self.menu.as_ref().is_some_and(|m| m.panel == Panel::Queue) {
            self.menu = None;
        }
        self.dispatch(msg)
    }
    pub(super) fn remove_queued(&mut self, index: usize) {
        self.queue.remove(index);
        if self.queue.is_empty() {
            self.paused = false;
        }
        self.tip = "已移除待送訊息".into();
    }
    pub(super) fn queue_menu(&mut self) {
        if self.queue.is_empty() {
            self.tip = "沒有排隊訊息".into();
            return;
        }
        let mut rows = vec![OptionRow::new("返回對話", "", Action::Help)];
        if self.paused {
            rows.push(OptionRow::new(
                "繼續送出",
                "只會送到原對話",
                Action::Continue,
            ));
        }
        for (i, t) in self.queue.iter().enumerate() {
            rows.push(OptionRow::new(
                format!(
                    "移除 #{}  {}",
                    i + 1,
                    crate::text::clip(&words(&t.label()), 60)
                ),
                "",
                Action::Dequeue(i),
            ))
        }
        let mut m = Menu::new("排隊訊息", rows);
        m.panel = Panel::Queue;
        m.info = "依序送出 · 取消、錯誤或斷線後暫停".into();
        self.menu = Some(m);
    }
    pub(super) fn notice(&self, event: &'static str) {
        if !self.demo && self.prefs.enabled("notify", false) {
            desktop::notify(event);
        }
    }
}
