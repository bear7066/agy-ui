use super::*;
use app::{Action, Kind};
use crossterm::event::{Event, KeyCode as Key, KeyEvent};
use serde_json::json;
use text::{Fill, Theme, Tone};
fn fake() -> App {
    App::new("/test".into(), true, "day".into(), None)
}
fn client() -> App {
    let mut a = App::new("/test".into(), false, "auto".into(), None);
    a.init();
    let i = a.outbox.pop().unwrap();
    assert_eq!(i["method"], "initialize");
    a.receive(json!({"id":i["id"],"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}));
    let n = a.outbox.pop().unwrap();
    assert_eq!(n["method"], "session/new");
    assert_eq!(n["params"]["cwd"], "/test");
    a.receive(json!({"id":n["id"],"result":{"sessionId":"abc"}}));
    a
}
fn press(a: &mut App, key: Key) {
    a.input(Event::Key(KeyEvent::from(key)), 82);
}
fn type_text(a: &mut App, s: &str) {
    for c in s.chars() {
        press(a, Key::Char(c));
    }
}
#[test]
fn slash_lists_commands_beside_the_live_editor() {
    let mut a = fake();
    press(&mut a, Key::Char('/'));
    for (w, h) in [(20, 8), (32, 12), (82, 23)] {
        let frame = view::make(&mut a, w, h);
        let (x, y) = frame.cursor.unwrap();
        assert_eq!((x, y), (3, h - 3));
        assert_eq!(frame.rows[y].plain(), "› /");
        assert!(frame.rows[..y]
            .iter()
            .any(|r| r.fill == Fill::Focus && r.plain().contains("/help")));
    }
    press(&mut a, Key::Up);
    let menu = a.command_menu().unwrap();
    assert_eq!(menu.options[menu.sel].title, "/quit");
    press(&mut a, Key::Esc);
    assert!(a.editor.value.is_empty() && a.command_menu().is_none() && !a.exit);
    press(&mut a, Key::Tab);
    assert!(a.command_menu().is_some());
    type_text(&mut a, "mo");
    press(&mut a, Key::Down);
    press(&mut a, Key::Tab);
    assert_eq!(a.editor.value, "/mode");
    assert!(a.menu.is_none() && a.command_menu().is_none());
    press(&mut a, Key::Backspace);
    assert_eq!(a.command_menu().unwrap().options.len(), 2);
    type_text(&mut a, "e");
    press(&mut a, Key::Enter);
    assert_eq!(a.menu.as_ref().unwrap().title, "權限模式");
    press(&mut a, Key::Esc);
    type_text(&mut a, "/model");
    press(&mut a, Key::Enter);
    assert_eq!(a.menu.as_ref().unwrap().title, "模型");
    assert!(a.outbox.is_empty());
}
#[test]
fn slash_dismissal_and_ordinary_text_keep_the_draft() {
    let mut a = fake();
    type_text(&mut a, "/th");
    press(&mut a, Key::Esc);
    assert!(a.command_menu().is_none());
    assert_eq!(a.editor.value, "/th");
    press(&mut a, Key::Backspace);
    assert!(a.command_menu().is_some());
    a.input(Event::Paste("mp/筆記".into()), 82);
    assert!(a.command_menu().is_none());
    assert_eq!(a.editor.value, "/tmp/筆記");
    for text in [
        "查一下 /model",
        "/model x",
        "/mo\n請說明",
        "https://example.com",
    ] {
        a.editor.replace(String::new());
        a.input(Event::Paste(text.into()), 82);
        assert!(a.command_menu().is_none());
        assert_eq!(a.editor.value, text);
    }
    assert!(a.outbox.is_empty());
}
#[test]
fn slash_picks_up_agent_commands_without_sending_on_completion() {
    let mut a = client();
    type_text(&mut a, "/rev");
    assert!(a.command_menu().is_none());
    a.receive(
        json!({"method":"session/update","params":{"sessionId":"abc","update":{
            "sessionUpdate":"available_commands_update","availableCommands":[
                {"name":"review","description":"Review files"},{"name":"/review"},
                {"name":"model"},{"name":"rev\u{1b}[2J"}
            ]
        }}}),
    );
    assert_eq!(a.command_menu().unwrap().options.len(), 1);
    press(&mut a, Key::Enter);
    assert_eq!(a.editor.value, "/review ");
    assert!(a.command_menu().is_none() && a.outbox.is_empty());
    type_text(&mut a, "src/");
    press(&mut a, Key::Enter);
    assert_eq!(a.outbox[0]["params"]["prompt"][0]["text"], "/review src/");
}
#[test]
fn cancel_never_grants_concurrent_requests() {
    let mut a = client();
    a.editor.insert("go");
    a.submit();
    for id in 1..=2 {
        a.receive(
            json!({"id":id,"method":"session/request_permission","params":{"sessionId":"abc",
        "options":[{"kind":"allow_once","name":"Only here","optionId":"one"}]}}),
        )
    }
    let menu = a.menu.as_ref().unwrap();
    assert!(matches!(
        menu.options[menu.sel].action,
        Action::Decide(None)
    ));
    a.cancel();
    assert_eq!(a.outbox[1], acp::permission(&json!(1), None));
    assert_eq!(a.outbox[2], acp::permission(&json!(2), None));
    assert_eq!(a.outbox[3]["method"], "session/cancel");
    assert!(a.outbox[3].get("id").is_none());
}
#[test]
fn unknown_methods_and_wrong_sessions() {
    let mut a = client();
    a.receive(json!({"method":"fs/write_text_file","id":9,"params":{}}));
    assert_eq!(a.outbox[0]["error"]["code"], -32601);
    a.receive(json!({"method":"session/update","params":{"sessionId":"other","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"unexpected"}}}}));
    assert!(a.items.is_empty());
    a.receive(
        json!({"id":"other","method":"session/request_permission","params":{"sessionId":"other"}}),
    );
    assert_eq!(a.outbox[1], acp::permission(&json!("other"), None))
}
#[test]
fn offline_preserves_draft() {
    let mut a = client();
    a.failed("offline".into());
    a.editor.insert("還未送出");
    a.submit();
    assert_eq!(a.editor.value, "還未送出");
    assert!(a.busy.is_none() && a.outbox.is_empty());
    a.local("/retry");
    assert!(a.connect);
    assert_eq!(a.editor.value, "還未送出")
}
#[test]
fn top_anchor_and_history() {
    let mut a = fake();
    for n in 0..25 {
        a.push(Kind::User, format!("問題 {n}"));
        a.push(Kind::Agent, "回覆")
    }
    let _ = view::make(&mut a, 82, 23);
    a.scroll_by(true, 10000);
    let before = view::make(&mut a, 82, 23);
    assert!(before.rows[..3].iter().all(|r| r.fill == Fill::Question));
    let prompt = before.rows[1].plain();
    a.push(Kind::Agent, "串流還在繼續");
    let after = view::make(&mut a, 82, 23);
    assert_eq!(after.rows[1].plain(), prompt);
    assert_eq!(after.rows[1].plain(), "› 這次改了哪些檔案？");
    assert!(after.rows[19..22].iter().all(|r| r.fill == Fill::Editor));
    assert_eq!(after.rows[20].spans[0].tone, Tone::Gold);
}
#[test]
fn ansi_safe_and_inline_numeric() {
    let rows = text::markdown("**結果** `api/v2` \x1b]52;c;test\u{7}", 80, true);
    assert!(rows[0].spans.iter().any(|v| v.text == "2" && v.bold));
    assert!(!rows[0].plain().contains('\x1b'));
    for theme in [Theme::Auto, Theme::Day, Theme::Night] {
        let s = rows[0].ansi(theme, 80);
        assert!(!s.contains("\x1b[48;") && !s.contains("\x1b]"));
    }
}
#[test]
fn edit_and_history() {
    let mut e = editor::Editor::default();
    e.insert("獨立😺e\u{301}");
    e.back();
    e.back();
    assert_eq!(e.value, "獨立");
    e.insert("\r\n換行");
    assert_eq!(e.rows(12).1, 1);
    let first = e.submit();
    e.insert("新的草稿");
    e.vertical(true, 40);
    assert_eq!(e.value, first);
    e.vertical(false, 40);
    assert_eq!(e.value, "新的草稿");
    e.home();
    e.right();
    e.delete();
    assert_eq!(e.value, "新草稿")
}
#[test]
fn resize_and_wide_glyphs() {
    let mut a = fake();
    a.editor
        .insert("中文字…\n🌕🌖\n多行草稿\n換行\n第六行\n第七行");
    for w in [0, 1, 19, 20, 23, 38, 55, 82, 147] {
        for h in [0, 1, 7, 8, 9, 12, 23, 51] {
            for panel in ["", "/help", "/theme", "/model"] {
                a.menu = None;
                if !panel.is_empty() {
                    a.local(panel);
                }
                let frame = view::make(&mut a, w, h);
                assert_eq!(frame.rows.len(), h);
                if let Some((x, y)) = frame.cursor {
                    assert!(x < w && y < h)
                }
            }
        }
    }
}
#[test]
fn replay_is_transactional() {
    let mut a = client();
    a.push(Kind::Agent, "原來的對話");
    a.perform(Action::Load("old".into()));
    let id = a.outbox.pop().unwrap()["id"].clone();
    a.receive(json!({"method":"session/update","params":{"sessionId":"old","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"舊訊息"}}}}));
    a.receive(json!({"id":id,"error":{"code":-1,"message":"fail"}}));
    assert_eq!(a.sid.as_deref(), Some("abc"));
    assert!(a.items.iter().all(|i| i.text != "舊訊息"));
}
#[test]
fn only_changed_rows_redraw() {
    let mut a = fake();
    let mut prev = vec![];
    let mut bytes = vec![];
    let s = view::make(&mut a, 82, 23);
    view::draw(&mut bytes, &s, &mut prev).unwrap();
    assert!(bytes.len() > 500);
    bytes.clear();
    view::draw(&mut bytes, &s, &mut prev).unwrap();
    assert!(bytes.len() < 64);
    a.editor.insert("怎麼改？");
    bytes.clear();
    view::draw(&mut bytes, &view::make(&mut a, 82, 23), &mut prev).unwrap();
    let d = String::from_utf8(bytes).unwrap();
    assert!(d.contains("怎麼改？") && !d.contains("明天要怎麼"))
}

#[test]
fn conversation_missing_values_and_picker() {
    let mut empty = Vec::<String>::new().into_iter().peekable();
    for flag in ["--conversation", "--resume-id"] {
        assert!(conversation_arg(flag, None, &mut empty).is_err());
        assert!(conversation_arg(flag, Some(""), &mut empty).is_err());
        assert!(conversation_arg(flag, Some("  "), &mut empty).is_err());
    }
    for flag in ["--resume", "-r"] {
        assert_eq!(conversation_arg(flag, None, &mut empty).unwrap(), "");
        let mut next = vec![String::from("--cwd"), String::from(".")]
            .into_iter()
            .peekable();
        assert_eq!(conversation_arg(flag, None, &mut next).unwrap(), "");
        assert_eq!(next.next().as_deref(), Some("--cwd"));
        let mut dir = vec![String::from(".")].into_iter().peekable();
        assert_eq!(conversation_arg(flag, None, &mut dir).unwrap(), "");
        assert_eq!(dir.next().as_deref(), Some("."));
    }
}
#[test]
fn retry_failed_initial_load_keeps_requested_conversation() {
    let mut a = App::new("/test".into(), false, "auto".into(), Some("old".into()));
    for _ in 0..2 {
        a.init();
        let init = a.outbox.pop().unwrap();
        a.receive(json!({"id":init["id"],"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}));
        let msg = a.outbox.pop().unwrap();
        assert_eq!(msg["method"], "session/load");
        assert_eq!(msg["params"]["sessionId"], "old");
        a.receive(json!({"id":msg["id"],"error":{"code":-1,"message":"temporary"}}));
        a.local("/retry");
    }
}
