//! ACP v1 over newline-delimited JSON-RPC. Never provide a client-side shell.
use serde_json::{json, Value as V};
use std::{
    env,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

pub fn init() -> V {
    json!({"protocolVersion":1, "clientInfo":{"name":"agy-ui","version":env!("CARGO_PKG_VERSION")},
           "clientCapabilities":{}})
}
pub fn session(cwd: &Path, id: Option<&str>) -> V {
    let mut v = json!({"cwd":cwd,"mcpServers":[]});
    if let Some(s) = id {
        v["sessionId"] = json!(s)
    }
    v
}
pub fn prompt(id: &str, text: &str, images: &[crate::desktop::Image]) -> V {
    let mut blocks = vec![];
    if !text.is_empty() {
        blocks.push(json!({"type":"text","text":text}));
    }
    for img in images {
        blocks.push(json!({"type":"image","mimeType":img.mime,"data":img.encoded()}));
    }
    json!({"sessionId":id,"prompt":blocks})
}
pub fn permission(id: &V, option: Option<&str>) -> V {
    let answer = match option {
        Some(o) => json!({"outcome":"selected","optionId":o}),
        None => json!({"outcome":"cancelled"}),
    };
    json!({"jsonrpc":"2.0","id":id,"result":{"outcome":answer}})
}
pub fn failure(msg: &V) -> String {
    let s = msg["error"]["message"]
        .as_str()
        .unwrap_or("伺服器沒有回傳錯誤訊息");
    if msg["error"]["code"] == -32000 || s.contains("uthentication required") {
        return "請先在終端機執行 agy 完成登入，再用 /retry 重試。".into();
    }
    if s.contains("bind: operation not permitted") {
        return "目前的執行環境禁止 agy 建立本機連線。請在允許本機連線的終端機中開啟 agy-ui。"
            .into();
    }
    s.chars().take(480).collect()
}
pub fn executable() -> PathBuf {
    if let Some(x) = env::var_os("AGY_UI_BIN") {
        return x.into();
    }
    let p = PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/bin/agy");
    if p.is_file() {
        p
    } else {
        "agy".into()
    }
}
pub struct Client {
    child: Child,
    input: Option<ChildStdin>,
    pub inbox: Receiver<Result<V, String>>,
}
impl Client {
    pub fn start(cwd: &Path) -> Result<Self, String> {
        let mut child = Command::new(executable())
            .arg("acp")
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("無法啟動 agy acp（{e}）"))?;
        let input = child.stdin.take();
        let output = child.stdout.take().unwrap();
        let (tx, inbox) = mpsc::sync_channel(512);
        thread::spawn(move || {
            let mut reader = BufReader::new(output);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => {
                        let _ = tx.send(Err("與 agy 的連線已結束。".into()));
                        break;
                    }
                    Ok(_) => {}
                }
                if buf.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                let Ok(m) = serde_json::from_slice::<V>(&buf) else {
                    continue;
                };
                if m.is_object() && tx.send(Ok(m)).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            inbox,
        })
    }
    pub fn send(&mut self, msg: &V) -> Result<(), String> {
        fn push(f: &mut ChildStdin, v: &V) -> io::Result<()> {
            let mut data = serde_json::to_vec(v)?;
            data.push(b'\n');
            f.write_all(&data)?;
            f.flush()
        }
        push(self.input.as_mut().unwrap(), msg).map_err(|_| "無法寫入 agy 連線。".into())
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.input.take();
        for _ in 0..30 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn check(cwd: &Path, open: bool) -> Result<(), String> {
    let mut client = Client::start(cwd)?;
    let mut call = |id: u32, method: &str, params: V| -> Result<V, String> {
        client.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))?;
        let until = std::time::Instant::now() + Duration::from_secs(35);
        loop {
            let d = until.saturating_duration_since(std::time::Instant::now());
            let m = client
                .inbox
                .recv_timeout(d)
                .map_err(|_| "等待 agy 回應逾時。".to_string())??;
            if m.get("method").is_some() {
                if m.get("id").is_some() {
                    let reply = if m["method"] == "session/request_permission" {
                        permission(&m["id"], None)
                    } else {
                        json!({"jsonrpc":"2.0","id":m["id"],"error":{"code":-32601,"message":"Unsupported"}})
                    };
                    client.send(&reply)?;
                }
            } else if m["id"] == id {
                if m.get("error").is_some() {
                    return Err(failure(&m));
                }
                return Ok(m["result"].clone());
            }
        }
    };
    let r = call(1, "initialize", init())?;
    if r["protocolVersion"] != 1 {
        return Err("不相容的 ACP 版本。".into());
    }
    println!(
        "✓ agy {} · ACP v1",
        r["agentInfo"]["version"].as_str().unwrap_or("—")
    );
    if open {
        let s = call(2, "session/new", session(cwd, None))?;
        let id = s["sessionId"].as_str().ok_or("回應缺少 sessionId")?;
        println!("✓ 工作階段已建立，沒有傳送提示詞。");
        if r.pointer("/agentCapabilities/sessionCapabilities/close")
            .is_some()
        {
            call(3, "session/close", json!({"sessionId":id}))?;
            println!("✓ 工作階段已關閉。")
        }
    }
    Ok(())
}
