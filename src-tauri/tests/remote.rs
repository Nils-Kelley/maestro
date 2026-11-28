//! Remote access as a device meets it: a `maestro --remote` of this build is started on a port of its own, with a config
//! of its own beside the program, and a made-up device talks to it over HTTP and the WebSocket. What is checked here is
//! what `docs/remote.md` promises: who is let in, what a new device may do, what a watch-only device is refused, and what
//! happens to a token that was replaced.
//!
//! Nothing here reaches the real machine's sessions or screens: the config has no projects, the device is never given
//! the screens, and the things that would change something (`say`, `dark`) are only sent by a device that may only watch.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tungstenite::client::IntoClientRequest;

type Socket = tungstenite::WebSocket<TcpStream>;

/// The server under test and the files it was given: all of it goes away when the test ends, however it ends.
struct Server {
    child: Child,
    port: u16,
    config: PathBuf,
    log_was_there: bool,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.config);
        let _ = std::fs::remove_file(self.config.with_extension("json.bak"));
        if !self.log_was_there { let _ = std::fs::remove_file(self.config.with_file_name("maestro.log")); }
    }
}
impl Server {
    /// Start it and wait for the pairing link it prints: the server, the long code and the code to type.
    fn start() -> (Server, String, String) {
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_maestro"));
        let dir = exe.parent().expect("the program is in a folder").to_path_buf();
        let config = dir.join("maestro.config.json");
        // a config somebody put here to try the server by hand is theirs: it is not written over
        if config.exists() {
            let theirs = std::fs::read_to_string(&config).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|c| c["conformance"] != true).unwrap_or(true);
            assert!(!theirs, "{} is in the way: this test keeps a config of its own there. Move it and run the test again.", config.display());
        }
        let port = std::net::TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).expect("a free port").port();
        std::fs::write(&config, json!({ "conformance": true, "projects": [], "remote": { "port": port } }).to_string()).expect("the config could be written");
        let log_was_there = dir.join("maestro.log").exists();
        let mut child = Command::new(&exe).arg("--remote").current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("maestro --remote starts");
        let out = child.stdout.take().expect("what it prints can be read");
        let mut server = Server { child, port, config, log_was_there };
        // (read on a thread of its own, so a server that prints nothing fails the test and does not hang it)
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || { for line in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(line).is_err() { break; } } });
        let (mut code, mut short, mut seen) = (String::new(), String::new(), String::new());
        while short.is_empty() {
            let line = match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(l) => l,
                Err(_) => {
                    let mut err = String::new();
                    let _ = server.child.kill();
                    if let Some(mut e) = server.child.stderr.take() { let _ = e.read_to_string(&mut err); }
                    panic!("maestro --remote did not print a pairing link.\nprinted: {seen}\nerrors: {err}");
                }
            };
            seen.push_str(&line);
            seen.push('\n');
            if let Some((_, c)) = line.split_once("/#") { code = c.trim().to_string(); }
            if let Some((_, c)) = line.split_once("type on the page:") { short = c.trim().to_string(); }
        }
        assert!(code.len() >= 32, "the pairing link carries a long code: {seen}");
        (server, code, short)
    }
    fn config(&self) -> Value { serde_json::from_str(&std::fs::read_to_string(&self.config).expect("the config is there")).expect("the config is JSON") }
    /// Change what is written down about the one paired device, as the Remote access screen would.
    fn device(&self, change: impl Fn(&mut Value)) {
        let mut c = self.config();
        change(&mut c["remote"]["devices"][0]);
        std::fs::write(&self.config, c.to_string()).expect("the config could be written");
        // what a device may do is looked up at most once a second
        std::thread::sleep(Duration::from_millis(1200));
    }
    /// One request, and the whole answer: the status line, the head and the body.
    fn http(&self, method: &str, path: &str) -> (String, String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).expect("the server answers on its port");
        let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
        write!(s, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", self.port).expect("the request is sent");
        let mut all = vec![];
        let _ = s.read_to_end(&mut all);
        let cut = all.windows(4).position(|w| w == b"\r\n\r\n").expect("an answer with a head");
        let head = String::from_utf8_lossy(&all[..cut]).to_string();
        (head.lines().next().unwrap_or("").to_string(), head, all[cut + 4..].to_vec())
    }
    /// Open the WebSocket as a page would, saying which page it is (`origin`), or as something that is not the page.
    fn socket(&self, origin: Option<&str>) -> Result<Socket, String> {
        let mut req = format!("ws://127.0.0.1:{}/ws", self.port).into_client_request().map_err(|e| e.to_string())?;
        if let Some(o) = origin { req.headers_mut().insert("Origin", o.parse().map_err(|_| "not a header value".to_string())?); }
        let s = TcpStream::connect(("127.0.0.1", self.port)).map_err(|e| e.to_string())?;
        let _ = s.set_read_timeout(Some(Duration::from_secs(15)));
        match tungstenite::client::client(req, s) {
            Ok((ws, _)) => Ok(ws),
            Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(r))) => Err(r.status().as_u16().to_string()),
            Err(e) => Err(e.to_string()),
        }
    }
    /// Connect as the page and say hello with a pairing code or a token: the server's first answer.
    fn hello(&self, how: Value) -> (Socket, Value) {
        let mut ws = self.socket(Some(&format!("http://127.0.0.1:{}", self.port))).expect("the page served here may connect");
        let mut first = how;
        first["op"] = json!("hello");
        say(&mut ws, first);
        let answer = next(&mut ws, &["hello", "denied"]);
        (ws, answer)
    }
}
fn say(ws: &mut Socket, m: Value) { ws.send(tungstenite::Message::text(m.to_string())).expect("the message is sent"); }
/// The next message that is one of `ops`; whatever else arrives before it is passed over.
fn next(ws: &mut Socket, ops: &[&str]) -> Value {
    for _ in 0..200 {
        match ws.read() {
            Ok(m) if m.is_text() => {
                let v: Value = serde_json::from_str(m.into_text().expect("text").as_str()).expect("the server speaks JSON");
                if ops.iter().any(|o| v["op"] == *o) { return v; }
            }
            Ok(_) => {}
            Err(e) => panic!("waiting for {ops:?}: {e}"),
        }
    }
    panic!("{ops:?} never came");
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

#[test]
fn a_device_meets_remote_access() {
    use base64::Engine;
    use sha2::Digest;
    let (server, code, _short) = Server::start();

    // ---- the page, and what a browser is told about it
    let (status, head, body) = server.http("GET", "/");
    assert!(status.contains("200"), "the page is served: {status}");
    let csp = head.lines().find(|l| l.to_ascii_lowercase().starts_with("content-security-policy:")).expect("the page comes with a policy");
    let scripts = csp.split(';').find(|p| p.trim().starts_with("script-src")).expect("the policy says which scripts run");
    assert!(!scripts.contains("unsafe-inline") && !scripts.contains("unsafe-eval"), "no script written into the page runs: {scripts}");
    let text = String::from_utf8_lossy(&body).replace("\r\n", "\n");
    let mut blocks = 0;
    let mut rest = text.as_str();
    while let Some(at) = rest.find("<script>") {
        let inner = &rest[at + 8..];
        let end = inner.find("</script>").expect("a script block ends");
        let sum = base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(inner[..end].as_bytes()));
        assert!(scripts.contains(&format!("'sha256-{sum}'")), "each script of the page is named by what it adds up to");
        blocks += 1;
        rest = &inner[end..];
    }
    assert!(blocks >= 1, "the page has its script");
    assert_eq!(scripts.matches("'sha256-").count(), blocks, "and no other script is named");
    assert!(head.contains("X-Frame-Options: DENY"), "the page cannot be put in a frame");
    assert!(server.http("GET", "/nothing-here").0.contains("404"));
    assert!(server.http("POST", "/").0.contains("405"));
    assert!(server.http("GET", "/../maestro.config.json").0.contains("400"), "a path that climbs is not a request");

    // ---- only the page served here may open the WebSocket
    assert_eq!(server.socket(None).err().as_deref(), Some("403"), "no origin");
    assert_eq!(server.socket(Some("http://elsewhere.example")).err().as_deref(), Some("403"), "another page");

    // ---- a wrong code is refused; the right one works, once; the token itself is not written down
    let (_, answer) = server.hello(json!({ "pair": "0".repeat(32), "name": "nobody" }));
    assert_eq!(answer["op"], "denied");
    let (ws, answer) = server.hello(json!({ "pair": code, "name": "A phone\nwith\ttwo lines" }));
    assert_eq!(answer["op"], "hello", "the code pairs a device: {answer}");
    let first = answer["token"].as_str().expect("a paired device is handed its token").to_string();
    assert!(first.len() >= 32);
    assert!(!answer["device"].as_str().unwrap_or("\n").contains(['\n', '\t']), "the name is made one line");
    drop(ws);
    let kept = std::fs::read_to_string(&server.config).unwrap();
    assert!(!kept.contains(&first), "only the hash of a token is kept");
    assert_eq!(server.config()["remote"]["devices"].as_array().map(|d| d.len()), Some(1));
    let (_, answer) = server.hello(json!({ "pair": code, "name": "again" }));
    assert_eq!(answer["op"], "denied", "a code works once");

    // ---- the token lets the device back in, and a new device has neither the screens nor, without projects, anything to see
    let (mut ws, answer) = server.hello(json!({ "token": first }));
    assert_eq!(answer["op"], "hello");
    assert!(answer["token"].is_null(), "a token of today is not replaced");
    say(&mut ws, json!({ "op": "list" }));
    let list = next(&mut ws, &["list"]);
    assert_eq!(list["sessions"].as_array().map(|s| s.len()), Some(0));
    assert_eq!(list["canDark"], false, "without a window there is nothing to make dark");
    say(&mut ws, json!({ "op": "screen", "pick": "", "width": 800 }));
    let screens = next(&mut ws, &["screens"]);
    assert_eq!(screens["allowed"], false, "the screens are off for a new device");
    assert_eq!(screens["items"].as_array().map(|s| s.len()), Some(0));
    drop(ws);

    // ---- a device that may only watch: nothing is typed, ended or switched from it
    server.device(|d| d["type"] = json!(false));
    let (mut ws, answer) = server.hello(json!({ "token": first }));
    assert_eq!(answer["op"], "hello");
    for refused in [json!({ "op": "say", "name": "maestro-x-claude-1", "text": "hello" }), json!({ "op": "end", "name": "maestro-x-claude-1" }), json!({ "op": "dark", "on": true }), json!({ "op": "new", "id": "t1", "kind": "claude", "proj": 0 })] {
        say(&mut ws, refused.clone());
        let err = next(&mut ws, &["err", "opened", "list"]);
        assert_eq!(err["op"], "err", "{refused} is refused");
        assert!(err["text"].as_str().unwrap_or("").contains("only watch"), "and the device is told why: {err}");
    }
    // (it still sees)
    say(&mut ws, json!({ "op": "list" }));
    assert_eq!(next(&mut ws, &["list"])["op"], "list");
    drop(ws);
    server.device(|d| d["type"] = json!(true));

    // ---- a token a day old is replaced; the replaced one, shown again after the new one was used, ends the pairing
    server.device(|d| { d["added"] = json!(now() - 2 * 86400); if let Some(o) = d.as_object_mut() { o.remove("rotated"); } });
    let (ws, answer) = server.hello(json!({ "token": first }));
    let second = answer["token"].as_str().expect("a day-old token is replaced").to_string();
    assert_ne!(second, first);
    drop(ws);
    // (the answer that carried the new token may have been lost: until the new one is used, the old one still works)
    let (ws, answer) = server.hello(json!({ "token": first }));
    assert_eq!(answer["op"], "hello", "the replaced token works until the new one has been used");
    drop(ws);
    let (ws, answer) = server.hello(json!({ "token": second }));
    assert_eq!(answer["op"], "hello");
    assert!(answer["token"].is_null());
    drop(ws);
    let (_, answer) = server.hello(json!({ "token": first }));
    assert_eq!(answer["op"], "denied", "a replaced token shown again is refused");
    assert_eq!(server.config()["remote"]["devices"].as_array().map(|d| d.len()), Some(0), "and the device is no longer paired");
    let (_, answer) = server.hello(json!({ "token": second }));
    assert_eq!(answer["op"], "denied", "its newest token is worth nothing either");
}
