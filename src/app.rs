mod library;
mod tools;
mod turns;
use crate::{
    acp,
    desktop::{self, Image},
    editor::Editor,
    prefs::Prefs,
    text::{safe, Line},
};
use library::Library;
use serde_json::{json, Value as V};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    time::{Duration, Instant},
};
use turns::Turn;

pub fn strv(v: &V, k: &str) -> String {
    v[k].as_str().unwrap_or("").into()
}
pub fn array<'a>(v: &'a V, k: &str) -> &'a [V] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}
pub fn words(s: &str) -> String {
    safe(s).split_whitespace().collect::<Vec<_>>().join(" ")
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Kind {
    User,
    Agent,
    Tool,
    Note,
    Error,
    Plan,
}
pub struct Entry {
    pub kind: Kind,
    pub text: String,
    pub id: String,
    pub detail: String,
    pub status: String,
    pub cache: Option<(usize, bool, Vec<Line>)>,
}
impl Entry {
    fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            id: String::new(),
            detail: String::new(),
            status: String::new(),
            cache: None,
        }
    }
}
#[derive(Clone, Debug)]
pub enum Action {
    Local(String),
    Command(String),
    Config(String, String),
    Load(String),
    More(String),
    Decide(Option<String>),
    Help,
    Jump(usize),
    Copy(String),
    Dequeue(usize),
    Continue,
    Highlight,
    Frame,
    Shortcut(u8),
    Bind(u8, String),
}
pub struct OptionRow {
    pub title: String,
    pub note: String,
    pub action: Action,
}
impl OptionRow {
    pub fn new(title: impl Into<String>, note: impl Into<String>, action: Action) -> Self {
        Self {
            title: title.into(),
            note: note.into(),
            action,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Plain,
    Sessions,
    Rename,
    Find,
    Diff(bool),
    Queue,
}
pub struct Menu {
    pub panel: Panel,
    pub diff_rows: Option<(usize, Vec<Line>)>,
    pub title: String,
    pub info: String,
    pub options: Vec<OptionRow>,
    pub sel: usize,
    pub offset: usize,
    pub permission: bool,
}
impl Menu {
    pub fn new(s: &str, options: Vec<OptionRow>) -> Self {
        Self {
            panel: Panel::Plain,
            diff_rows: None,
            title: s.into(),
            info: String::new(),
            options,
            sel: 0,
            offset: 0,
            permission: false,
        }
    }
}
#[derive(Debug)]
enum Request {
    Init,
    Open(Option<String>),
    List,
    Prompt,
    Config,
    Close,
}
pub struct App {
    pub cwd: PathBuf,
    pub demo: bool,
    pub theme: String,
    pub mouse: bool,
    pub editor: Editor,
    pub items: Vec<Entry>,
    pub scroll: Option<usize>,
    pub view_h: usize,
    pub doc_h: usize,
    pub details: bool,
    pub prefs: Prefs,
    pub library: Library,
    pub branch: String,
    pub images: Vec<Image>,
    queue: VecDeque<Turn>,
    pub paused: bool,
    diff_job: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    pub menu: Option<Menu>,
    // Inline suggestions leave the editor active.
    pub command_index: Option<usize>,
    pub permissions: VecDeque<V>,
    commands: Vec<(String, String)>,
    pub conf: Vec<V>,
    pub sid: Option<String>,
    pub version: String,
    pub title: String,
    pub state: String,
    pub usage: Option<(u64, u64)>,
    pub tip: String,
    pub busy: Option<Instant>,
    pub cancelling: bool,
    pub exit: bool,
    pub connect: bool,
    pub disconnect: bool,
    pub outbox: Vec<V>,
    pub ask_exit: bool,
    pub connected: bool,
    pub waiting: Option<Instant>,
    pub spinner: usize,
    pending: HashMap<u64, Request>,
    next: u64,
    capabilities: V,
    initial: Option<String>,
    staging: Option<Vec<V>>,
    demo_step: usize,
    demo_clock: Instant,
}
pub const LOCAL: &[(&str, &str)] = &[
    ("/help", "快捷鍵與指令"),
    ("/new", "開始新對話"),
    ("/resume", "接續這個目錄的對話"),
    ("/model", "選擇模型"),
    ("/effort", "調整思考程度"),
    ("/mode", "選擇權限模式"),
    ("/tools", "展開或收合工具結果"),
    ("/theme", "使用終端機色盤、日間或夜間"),
    ("/mouse", "切換滑鼠捲動與文字選取"),
    ("/retry", "重新連線"),
    ("/find", "搜尋目前對話 · F2"),
    ("/copy", "複製回覆、程式碼或工具輸出"),
    ("/diff", "預覽 Git 變更 · Tab 切換暫存區"),
    ("/queue", "查看、移除或繼續排隊訊息"),
    ("/paste", "從剪貼簿貼上圖片 · Ctrl V"),
    ("/image", "附加圖片 · /image 路徑"),
    ("/detach", "移除最後一張圖片 · Ctrl X"),
    ("/export", "匯出 Markdown · 可指定檔名"),
    ("/settings", "偏好設定與快捷鍵"),
    ("/notify", "切換 tmux 背景通知"),
    ("/quit", "結束 agy-ui"),
];
const HELP:&str="Enter    送出訊息\nCtrl J   換行，或用 Alt Enter\n↑ ↓      移動一行或叫回草稿\nCtrl A / E    行首、行尾\nCtrl U / K    刪到行首、行尾\nCtrl W   刪除前一個字詞\n/        顯示指令，繼續輸入可篩選\n↑ ↓      選擇指令，Tab 補全，Enter 確定\nF2       搜尋對話 · F3 下一則 · Ctrl G 回到底部\nCtrl Y   複製最新回覆 · /copy 選擇內容\nCtrl V   貼上圖片 · Ctrl X 移除圖片\n/queue   管理排隊訊息 · /diff 查看變更\n/export  匯出 Markdown · /settings 偏好\nCtrl L   重新連線，保留草稿\nCtrl N   開啟新對話\nCtrl R   開啟舊對話\nCtrl T   切換工具細節\nPgUp / PgDn   捲動紀錄\nCtrl G   回到最新訊息\nEsc      關閉選單或停止回覆\nCtrl C   取消或清空草稿\nCtrl D   結束";
impl App {
    pub fn new(cwd: PathBuf, demo: bool, theme: String, initial: Option<String>) -> Self {
        let mut a = Self {
            cwd,
            demo,
            theme,
            mouse: true,
            editor: Editor::default(),
            items: vec![],
            scroll: None,
            view_h: 20,
            doc_h: 0,
            details: false,
            prefs: Prefs::default(),
            library: Library::default(),
            branch: String::new(),
            images: vec![],
            queue: VecDeque::new(),
            paused: false,
            diff_job: None,
            menu: None,
            command_index: None,
            permissions: VecDeque::new(),
            commands: vec![],
            conf: vec![],
            sid: None,
            version: String::new(),
            title: String::new(),
            state: "正在連線".into(),
            usage: None,
            tip: String::new(),
            busy: None,
            cancelling: false,
            exit: false,
            connect: !demo,
            disconnect: false,
            outbox: vec![],
            connected: false,
            waiting: None,
            spinner: 0,
            pending: HashMap::new(),
            next: 1,
            capabilities: V::Null,
            initial,
            staging: None,
            demo_step: 0,
            demo_clock: Instant::now(),
            ask_exit: false,
        };
        if demo {
            a.demo_data()
        }
        a
    }
    pub fn snapshot_scene(&mut self, scene: &str) {
        if !self.demo {
            return;
        }
        match scene {
            "sessions" => {
                self.prefs.data["projects"][self.cwd.to_str().unwrap_or("")]["sessions"]
                    ["preview"]["star"] = json!(true);
                self.demo_sessions();
            }
            "code" => {
                self.open(Some("demo-tools".into()));
                self.prefs.data["frame"] = json!(true);
            }
            "diff" => self.diff_menu(false),
            _ => {}
        }
    }
    pub fn push(&mut self, k: Kind, text: impl Into<String>) {
        self.items.push(Entry::new(k, text))
    }
    fn call(&mut self, req: Request, method: &str, params: V) {
        self.next += 1;
        self.pending.insert(self.next, req);
        self.outbox
            .push(json!({"jsonrpc":"2.0","id":self.next,"method":method,"params":params}))
    }
    pub fn init(&mut self) {
        self.waiting = Some(Instant::now());
        self.state = "正在連線".into();
        self.call(Request::Init, "initialize", acp::init())
    }
    fn close_session(&mut self, sid: &str) {
        if !self.demo
            && self
                .capabilities
                .pointer("/sessionCapabilities/close")
                .is_some()
        {
            self.call(Request::Close, "session/close", json!({"sessionId":sid}))
        }
    }
    pub fn shutdown(&mut self) {
        if self.busy.is_some() {
            self.cancel()
        }
        self.cancel_permissions();
        if let Some(id) = self.sid.take() {
            self.close_session(&id)
        }
    }
    pub fn failed(&mut self, why: String) {
        self.pause_queue();
        self.disconnect = true;
        self.connected = false;
        self.waiting = None;
        self.busy = None;
        self.cancelling = false;
        self.state = "離線".into();
        self.staging = None;
        self.permissions.clear();
        self.menu = None;
        self.pending.clear();
        self.outbox.clear();
        self.tip = "Ctrl L  重新連線".into();
        self.push(Kind::Error, why)
    }
    fn open(&mut self, id: Option<String>) {
        if (!self.queue.is_empty() && self.queue.front().map(|q| &q.sid) != id.as_ref())
            || (!self.images.is_empty() && self.sid.is_some() && id != self.sid)
        {
            self.tip = "切換前請先處理 /queue 或用 /detach 移除附件".into();
            return;
        }
        if !self.connected {
            self.tip = "尚未連線，請用 /retry".into();
            return;
        }
        if self.busy.is_some() || self.waiting.is_some() {
            return;
        }
        if id.is_some() && id == self.sid {
            self.tip = "已在這個對話中".into();
            return;
        }
        if self.demo {
            self.items.clear();
            self.library.clear_search();
            self.scroll = None;
            self.sid = id.or_else(|| Some("fresh".to_string()));
            match self.sid.as_deref() {
                Some("preview") => self.demo_data(),
                Some("demo-tools") => {
                    self.push(Kind::User, "怎麼只列出需要檢查的檔案？");
                    self.push(Kind::Agent,"先用 Git 取得未暫存的檔案。\n\n~~~python\nimport subprocess\n\npaths = subprocess.check_output(\n    [\"git\", \"diff\", \"--name-only\"], text=True\n)\nfor path in paths.splitlines():\n    print(path)  # 每行一個檔名\n~~~\n\n用 **/copy** 複製這段程式，或按 **F5** 查看範例差異。");
                }
                _ => {}
            }
            return;
        }
        let method = if id.is_some() {
            "session/load"
        } else {
            "session/new"
        };
        self.state = if id.is_some() {
            "載入紀錄"
        } else {
            "開啟對話"
        }
        .into();
        self.waiting = Some(Instant::now());
        self.staging = Some(vec![]);
        // Keep a requested ID through a failed session/load or a dropped connection.
        if self.sid.is_none() {
            self.initial = id.clone();
        }
        let args = acp::session(&self.cwd, id.as_deref());
        self.call(Request::Open(id), method, args)
    }
    fn sessions(&mut self, cursor: Option<String>) {
        if self.demo {
            self.demo_sessions();
            return;
        }
        if !self.connected || self.waiting.is_some() || self.busy.is_some() {
            self.tip = "請等連線或回覆完成".into();
            return;
        }
        if cursor.is_none() {
            self.library.reset_list();
        }
        let mut p = json!({"cwd":self.cwd});
        if let Some(c) = cursor {
            p["cursor"] = json!(c)
        }
        self.waiting = Some(Instant::now());
        self.state = "讀取對話".into();
        self.call(Request::List, "session/list", p);
    }
    fn finish(&mut self) {
        self.busy = None;
        self.cancelling = false;
        self.cancel_permissions();
        self.state = if self.sid.is_some() {
            "就緒"
        } else {
            "未選擇對話"
        }
        .into();
    }
    pub fn receive(&mut self, m: V) {
        if let Some(method) = m["method"].as_str() {
            let p = &m["params"];
            if method == "session/request_permission" && m.get("id").is_some() {
                if self.cancelling
                    || self.busy.is_none()
                    || self.sid.as_deref() != p["sessionId"].as_str()
                {
                    self.outbox.push(acp::permission(&m["id"], None));
                } else {
                    self.permissions.push_back(m);
                    if self.permissions.len() == 1 {
                        self.show_permission()
                    }
                }
            } else if m.get("id").is_some() {
                self.outbox.push(json!({"jsonrpc":"2.0","id":m["id"],"error":{"code":-32601,"message":"Unsupported client method"}}))
            } else if method == "session/update" {
                if let Some(q) = &mut self.staging {
                    q.push(m)
                } else if self.sid.is_some() && self.sid.as_deref() == p["sessionId"].as_str() {
                    self.update(&p["update"], false)
                }
            }
            return;
        }
        let Some(req) = m["id"].as_u64().and_then(|n| self.pending.remove(&n)) else {
            return;
        };
        if matches!(req, Request::Close) {
            return;
        }
        self.waiting = None;
        if m.get("error").is_some() {
            self.staging = None;
            let why = acp::failure(&m);
            if matches!(req, Request::Init) {
                self.failed(why);
                return;
            }
            if matches!(req, Request::Prompt) {
                self.pause_queue();
                self.notice("回覆失敗");
            }
            let cancelled = self.cancelling;
            self.finish();
            if !cancelled {
                self.push(Kind::Error, why)
            }
            self.tip = if self.sid.is_none() {
                "/retry  重新連線  ·  /resume  選擇對話"
            } else {
                "↑  叫回上一則輸入"
            }
            .into();
            return;
        }
        let r = &m["result"];
        match req {
            Request::Init => {
                if r["protocolVersion"] != 1 {
                    self.failed("agy 的 ACP 版本不相容。".into());
                    return;
                }
                self.version = strv(&r["agentInfo"], "version");
                self.capabilities = r["agentCapabilities"].clone();
                self.connected = true;
                let start = self.initial.clone();
                if start.as_deref() == Some("") {
                    self.sessions(None)
                } else {
                    self.open(start)
                }
            }
            Request::Open(id) => {
                let resuming = id.is_some();
                let Some(sid) = r["sessionId"]
                    .as_str()
                    .map(str::to_string)
                    .or(id)
                    .filter(|s| !s.is_empty())
                else {
                    self.failed("agy 未提供有效的對話代號。".into());
                    return;
                };
                if let Some(old) = self.sid.replace(sid) {
                    if self.sid.as_ref() != Some(&old) {
                        self.close_session(&old)
                    }
                }
                self.items.clear();
                self.library.clear_search();
                self.initial = None;
                self.commands.clear();
                self.scroll = None;
                self.usage = None;
                self.title.clear();
                self.conf.clear();
                self.tip.clear();
                for x in self.staging.take().unwrap_or_default() {
                    if x["params"]["sessionId"].as_str() == self.sid.as_deref() {
                        self.update(&x["params"]["update"], true)
                    }
                }
                self.set_conf(r);
                self.finish();
                if resuming {
                    self.remember_session();
                }
            }
            Request::List => {
                self.finish();
                self.session_page(r)
            }
            Request::Prompt => {
                let stop = strv(r, "stopReason");
                if self.cancelling || stop == "cancelled" {
                    self.tip = "已停止回覆".into()
                } else if !matches!(stop.as_str(), "" | "end_turn") {
                    self.tip = format!("回覆結束 · {stop}")
                }
                let success = !self.cancelling && stop == "end_turn";
                self.finish();
                self.end_turn(success);
            }
            Request::Config => {
                self.set_conf(r);
                self.finish();
                self.tip = "設定已更新".into()
            }
            Request::Close => {}
        }
    }

    fn update(&mut self, u: &V, replay: bool) {
        let ty = strv(u, "sessionUpdate");
        match ty.as_str() {
            "user_message_chunk" | "agent_message_chunk" => {
                let who = if ty.starts_with("user") {
                    Kind::User
                } else {
                    Kind::Agent
                };
                if !replay && who == Kind::User {
                    return;
                }
                let c = &u["content"];
                let text = match c["type"].as_str().unwrap_or("text") {
                    "text" => strv(c, "text"),
                    "resource_link" => format!("{}  {}", strv(c, "name"), strv(c, "uri")),
                    kind => format!("[{kind}]"),
                };
                if text.is_empty() {
                    return;
                }
                let id = strv(u, "messageId");
                if let Some(last) = self
                    .items
                    .last_mut()
                    .filter(|l| l.kind == who && (id.is_empty() || l.id == id))
                {
                    last.text.push_str(&text);
                    last.cache = None
                } else {
                    let mut entry = Entry::new(who, text);
                    entry.id = id;
                    self.items.push(entry)
                }
            }
            "tool_call" | "tool_call_update" => {
                let id = strv(u, "toolCallId");
                let idx = self
                    .items
                    .iter()
                    .rposition(|e| e.kind == Kind::Tool && !id.is_empty() && id == e.id)
                    .unwrap_or_else(|| {
                        let mut e = Entry::new(Kind::Tool, "工具");
                        e.id = id;
                        self.items.push(e);
                        self.items.len() - 1
                    });
                let e = &mut self.items[idx];
                if let Some(title) = u["title"].as_str() {
                    e.text = title.into()
                }
                if let Some(st) = u["status"].as_str() {
                    e.status = st.into()
                }
                if self.cancelling && !matches!(e.status.as_str(), "failed" | "completed") {
                    e.status = "cancelled".into()
                }
                let detail = tool_details(u);
                if !detail.is_empty() {
                    e.detail = detail.chars().take(32000).collect()
                }
                e.cache = None
            }
            "plan" => {
                let txt = array(u, "entries")
                    .iter()
                    .map(|p| {
                        format!(
                            "{} {}",
                            match strv(p, "status").as_str() {
                                "completed" => "✓",
                                "in_progress" => "›",
                                _ => "·",
                            },
                            strv(p, "content")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                if let Some(e) = self
                    .items
                    .iter_mut()
                    .rev()
                    .take_while(|e| e.kind != Kind::User)
                    .find(|e| e.kind == Kind::Plan)
                {
                    e.text = txt;
                    e.cache = None
                } else if !txt.is_empty() {
                    self.push(Kind::Plan, txt)
                }
            }
            "config_option_update" => self.set_conf(u),
            "current_mode_update" => {
                if let Some(c) = self.conf.iter_mut().find(|x| x["id"] == "mode") {
                    c["currentValue"] = u["currentModeId"].clone()
                }
            }
            "available_commands_update" => {
                let mut seen: HashSet<_> = LOCAL
                    .iter()
                    .map(|(s, _)| s.trim_start_matches('/'))
                    .collect();
                self.commands = array(u, "availableCommands")
                    .iter()
                    .filter_map(|c| {
                        let name = c["name"].as_str()?.trim_start_matches('/');
                        if name.is_empty()
                            || name.contains(char::is_whitespace)
                            || safe(name) != name
                            || !seen.insert(name)
                        {
                            return None;
                        }
                        Some((format!("/{name}"), strv(c, "description")))
                    })
                    .collect();
            }
            "session_info_update" => {
                if let Some(t) = u["title"].as_str() {
                    self.title = words(t)
                }
            }
            "usage_update" => {
                if let (Some(a), Some(b)) = (u["used"].as_u64(), u["size"].as_u64()) {
                    if b > 0 {
                        self.usage = Some((a, b))
                    }
                }
            }
            _ => {}
        }
    }
    fn set_conf(&mut self, r: &V) {
        if let Some(c) = r["configOptions"].as_array() {
            self.conf = c.clone();
            return;
        }
        for (key, id, cur, opts, val) in [
            (
                "models",
                "model",
                "currentModelId",
                "availableModels",
                "modelId",
            ),
            ("modes", "mode", "currentModeId", "availableModes", "id"),
        ] {
            if r[key][cur].is_null() {
                continue;
            }
            let list: Vec<_> = array(&r[key], opts)
                .iter()
                .map(|o| json!({"name":o["name"],"value":o[val]}))
                .collect();
            self.conf.retain(|x| x["id"] != id);
            self.conf
                .push(json!({"id":id,"currentValue":r[key][cur],"options":list,"legacy":true}));
        }
    }
    pub fn label(&self, id: &str) -> String {
        if let Some(c) = self.conf.iter().find(|c| c["id"] == id) {
            let val = strv(c, "currentValue");
            for item in choices(c) {
                if item["value"] == val && item["name"].is_string() {
                    return words(&strv(item, "name"));
                }
            }
            return words(&val);
        }
        String::new()
    }
    fn config_menu(&mut self, key: &str, title: &str) {
        if self.busy.is_some() || self.waiting.is_some() {
            self.tip = "請等目前回覆完成".into();
            return;
        }
        if let Some(c) = self.conf.iter().find(|x| x["id"] == key) {
            let mut opts = vec![];
            let mut sel = 0;
            for row in choices(c) {
                if row["value"].is_null() {
                    continue;
                }
                let value = strv(row, "value");
                let name = row["name"].as_str().unwrap_or(&value);
                let active = c["currentValue"] == row["value"];
                if active {
                    sel = opts.len()
                }
                opts.push(OptionRow::new(
                    format!("{}{}", if active { "✓ " } else { "" }, name),
                    strv(row, "description"),
                    Action::Config(key.into(), value),
                ));
            }
            if !opts.is_empty() {
                let mut m = Menu::new(title, opts);
                m.sel = sel;
                self.menu = Some(m);
                return;
            }
        }
        self.tip = "目前的模型或工作階段沒有提供此選項".into();
    }
    fn show_permission(&mut self) {
        let Some(m) = self.permissions.front() else {
            return;
        };
        let p = &m["params"];
        let tool = &p["toolCall"];
        let mut rows = vec![OptionRow::new(
            "取消這次請求",
            "不執行",
            Action::Decide(None),
        )];
        for opt in array(p, "options") {
            let Some(id) = opt["optionId"].as_str() else {
                continue;
            };
            let scope = match strv(opt, "kind").as_str() {
                "allow_once" => "允許一次",
                "allow_always" => "持續允許",
                "reject_once" => "拒絕一次",
                "reject_always" => "持續拒絕",
                _ => "自訂選項",
            };
            rows.push(OptionRow::new(
                scope,
                strv(opt, "name"),
                Action::Decide(Some(id.into())),
            ))
        }
        let mut menu = Menu::new("需要你的確認", rows);
        let details = tool_details(tool);
        menu.info = format!("{}\n{}", strv(tool, "title"), details);
        if let Some(raw) = tool.get("rawInput").filter(|v| !v.is_null()) {
            menu.info.push('\n');
            menu.info
                .push_str(&serde_json::to_string_pretty(raw).unwrap_or_default())
        }
        menu.permission = true;
        self.notice("需要確認");
        self.menu = Some(menu)
    }
    fn decide(&mut self, value: Option<&str>) {
        if let Some(m) = self.permissions.pop_front() {
            if self.demo {
                self.push(Kind::Note, "預覽完成，沒有執行任何命令。");
                self.finish();
                self.end_turn(true)
            } else {
                self.outbox.push(acp::permission(&m["id"], value))
            }
        }
        self.menu = None;
        if !self.permissions.is_empty() {
            self.show_permission()
        }
    }
    fn cancel_permissions(&mut self) {
        if self.menu.as_ref().is_some_and(|m| m.permission) {
            self.menu = None
        }
        for p in self.permissions.drain(..) {
            if !self.demo {
                self.outbox.push(acp::permission(&p["id"], None))
            }
        }
    }
    pub fn cancel(&mut self) {
        self.pause_queue();
        self.cancel_permissions();
        if self.demo {
            self.demo_step = 0;
            self.finish();
            self.tip = "已停止預覽".into();
            return;
        }
        if self.cancelling || self.busy.is_none() {
            return;
        }
        self.cancelling = true;
        self.state = "正在停止".into();
        for e in self
            .items
            .iter_mut()
            .rev()
            .take_while(|e| e.kind != Kind::User)
        {
            if e.kind == Kind::Tool && !matches!(e.status.as_str(), "completed" | "failed") {
                e.status = "cancelled".into();
                e.cache = None
            }
        }
        self.outbox.push(
            json!({"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":self.sid}}),
        )
    }
    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Local(s) => {
                self.local(&s);
            }
            Action::Command(s) => self.editor.replace(s + " "),
            Action::Load(s) => self.open(Some(s)),
            Action::More(c) => self.sessions(Some(c)),
            Action::Decide(opt) => self.decide(opt.as_deref()),
            Action::Help => {}
            Action::Jump(idx) => self.jump(idx),
            Action::Copy(s) => self.copy_text(&s),
            Action::Dequeue(i) => self.remove_queued(i),
            Action::Continue => self.continue_queue(),
            Action::Highlight => self.toggle_highlight(),
            Action::Frame => self.toggle_frame(),
            Action::Shortcut(n) => self.choose_shortcut(n),
            Action::Bind(n, action) => self.bind_key(n, action),
            Action::Config(id, v) => {
                if id == "appearance" {
                    self.theme = v;
                    self.tip = "配色已切換".into();
                    self.save(&["theme"], json!(self.theme));
                    return;
                }
                if self.demo {
                    if let Some(c) = self.conf.iter_mut().find(|o| o["id"] == id) {
                        c["currentValue"] = json!(v)
                    }
                    return;
                }
                if self.busy.is_some() || self.waiting.is_some() {
                    return;
                }
                self.waiting = Some(Instant::now());
                self.state = "更新設定".into();
                if self
                    .conf
                    .iter()
                    .any(|o| o["id"] == id && o["legacy"] == true)
                {
                    let (method, key) = if id == "mode" {
                        ("session/set_mode", "modeId")
                    } else {
                        ("session/set_model", "modelId")
                    };
                    self.call(
                        Request::Config,
                        method,
                        json!({"sessionId":self.sid,(key):v}),
                    )
                } else {
                    self.call(
                        Request::Config,
                        "session/set_config_option",
                        json!({"sessionId":self.sid,"configId":id,"value":v}),
                    )
                }
            }
        }
    }
    pub fn command_menu(&self) -> Option<Menu> {
        let index = self.command_index?;
        let prefix = &self.editor.value;
        if self.menu.is_some() || !prefix.starts_with('/') || prefix.contains(char::is_whitespace) {
            return None;
        }
        let mut rows = vec![];
        for &(s, note) in LOCAL {
            if s.starts_with(prefix) {
                rows.push(OptionRow::new(s, note, Action::Local(s.into())))
            }
        }
        for (cmd, note) in &self.commands {
            if cmd.starts_with(prefix) {
                rows.push(OptionRow::new(cmd, note, Action::Command(cmd.clone())))
            }
        }
        if rows.is_empty() {
            return None;
        }
        // An exact /mode must win over the longer /model, even when typed quickly.
        if let Some(i) = rows.iter().position(|row| row.title == *prefix) {
            rows[..=i].rotate_right(1);
        }
        let mut menu = Menu::new("指令", rows);
        menu.sel = index.min(menu.options.len() - 1);
        Some(menu)
    }
    pub fn local(&mut self, s: &str) -> bool {
        if self.extra_command(s) {
            return true;
        }
        match s {
            "/quit" | "/exit" => {
                if self.queue.is_empty() && self.images.is_empty() {
                    self.exit = true
                } else {
                    self.tip = "尚有排隊訊息或附件，請先處理，或按兩次 Ctrl D 離開".into();
                }
            }
            "/tools" => {
                self.details = !self.details;
                self.save(&["tools"], json!(self.details));
                self.tip = if self.details {
                    "已展開工具結果"
                } else {
                    "已收合工具結果"
                }
                .into()
            }
            "/mouse" => {
                self.mouse = !self.mouse;
                self.save(&["mouse"], json!(self.mouse));
                self.tip = if self.mouse {
                    "滑鼠捲動已開啟"
                } else {
                    "可選取文字，使用 PgUp 翻頁"
                }
                .into()
            }
            "/new" => self.open(None),
            "/resume" => self.sessions(None),
            "/model" => self.config_menu("model", "模型"),
            "/mode" => self.config_menu("mode", "權限模式"),
            "/effort" => self.config_menu("thought_level", "思考程度"),
            "/help" => {
                let mut m = Menu::new("快捷鍵", vec![OptionRow::new("返回對話", "", Action::Help)]);
                m.info = HELP.into();
                self.menu = Some(m)
            }
            "/theme" => {
                let mut menu = Menu::new(
                    "文字配色",
                    [
                        ("auto", "使用終端機色盤"),
                        ("day", "日間"),
                        ("night", "夜間"),
                    ]
                    .into_iter()
                    .map(|(v, name)| {
                        OptionRow::new(
                            name,
                            if v == self.theme { "使用中" } else { "" },
                            Action::Config("appearance".into(), v.into()),
                        )
                    })
                    .collect(),
                );
                menu.sel = match self.theme.as_str() {
                    "day" => 1,
                    "night" => 2,
                    _ => 0,
                };
                self.menu = Some(menu)
            }
            "/retry" => {
                if self.demo {
                    return true;
                }
                if self.busy.is_some() {
                    self.tip = "先按 Esc 停止回覆".into();
                    return true;
                }
                if let Some(current) = self.sid.take() {
                    self.initial = Some(current);
                }
                self.connected = false;
                self.pending.clear();
                self.outbox.clear();
                self.waiting = None;
                self.staging = None;
                self.disconnect = true;
                self.connect = true;
                self.state = "重新連線".into()
            }
            _ => return false,
        }
        true
    }
    pub fn tick(&mut self) -> bool {
        let changed = self.poll_diff();
        if self.demo_step > 0 && self.demo_clock.elapsed() > Duration::from_millis(100) {
            self.demo_clock = Instant::now();
            let chunks = [
                "這是本機預覽。",
                "訊息只會留在這個畫面，",
                "沒有傳送給 agy。",
                "\n\n按 **Ctrl T** ",
                "可展開工具結果。",
            ];
            self.update(&json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":chunks[self.demo_step-1]}}),false);
            self.demo_step += 1;
            if self.demo_step > chunks.len() {
                self.demo_step = 0;
                self.finish();
                self.end_turn(true)
            }
            return true;
        }
        if self
            .waiting
            .is_some_and(|t| t.elapsed() > Duration::from_secs(60))
        {
            self.failed("等待 agy 逾時，可用 /retry 重新連線。".into());
            return true;
        }
        changed
    }
    fn demo_data(&mut self) {
        self.connected = true;
        self.sid = Some("preview".into());
        self.branch = "main".into();
        self.usage = Some((3200, 10000));
        self.finish();
        self.conf = vec![
            json!({"id":"model","currentValue":"gemini","options":[{"value":"gemini","name":"Gemini Neon"}]}),
            json!({"id":"thought_level","currentValue":"high","options":[{"value":"high","name":"High"},{"value":"low","name":"Low"}]}),
            json!({"id":"mode","currentValue":"default","options":[{"value":"default","name":"Default"}]}),
        ];
        self.push(Kind::User, "這次改了哪些檔案？");
        self.update(&json!({"sessionUpdate":"tool_call","toolCallId":"a","status":"completed","title":"git diff --stat","content":[{"type":"content","content":{"text":"src/view.rs    +24  −8\nsrc/text.rs    +12  −3"}}]}),false);
        self.push(
            Kind::Agent,
            "改了 `src/view.rs` 和 `src/text.rs`。按 **Ctrl T** 可以查看各檔案的增刪行數。",
        );
        self.push(Kind::User, "明天要怎麼接著這段對話做？");
        self.push(
            Kind::Agent,
            "回到這個專案執行 `agy-ui --resume`，或在對話中按 **Ctrl R** 選擇紀錄。",
        );
    }
}
fn choices(c: &V) -> Vec<&V> {
    let mut v = vec![];
    for x in array(c, "options") {
        if x["options"].is_array() {
            v.extend(array(x, "options"))
        } else {
            v.push(x)
        }
    }
    v
}
fn tool_details(u: &V) -> String {
    let mut parts = vec![];
    for l in array(u, "locations") {
        if let Some(p) = l["path"].as_str() {
            parts.push(p.to_string())
        }
    }
    for o in array(u, "content") {
        if o["type"] == "diff" {
            parts.push(strv(o, "path"));
            for (field, prefix) in [("oldText", "− "), ("newText", "+ ")] {
                if let Some(t) = o[field].as_str() {
                    parts.extend(t.lines().map(|s| format!("{prefix}{s}")))
                }
            }
        } else if let Some(s) = o["content"]["text"].as_str().or(o["text"].as_str()) {
            parts.push(s.to_string())
        }
    }
    parts.join("\n")
}
