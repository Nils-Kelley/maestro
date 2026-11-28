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
    board: u16,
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
        for f in ["board.jsonl", "board.keys.json"] { let _ = std::fs::remove_file(self.config.with_file_name(f)); }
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
        let free = || std::net::TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).expect("a free port").port();
        let (port, board) = (free(), free());
        std::fs::write(&config, json!({ "conformance": true, "projects": [], "remote": { "port": port }, "board": { "on": true, "port": board } }).to_string()).expect("the config could be written");
        // two sessions the board knows, as if this Maestro had started them: of each only the hash of its key is kept
        let known: Vec<Value> = [("maestro-tides-claude-1", KEY_A), ("maestro-tides-claude-2", KEY_B)].iter().map(|(name, key)| json!({ "name": name, "hash": sha(key), "project": "tides", "dir": dir.join("board-test-hooks").to_string_lossy(), "read": 0, "made": now() })).collect();
        std::fs::write(dir.join("board.keys.json"), json!({ "sessions": known }).to_string()).expect("the keys could be written");
        let _ = std::fs::create_dir_all(dir.join("board-test-hooks"));
        let log_was_there = dir.join("maestro.log").exists();
        let mut child = Command::new(&exe).arg("--remote").current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("maestro --remote starts");
        let out = child.stdout.take().expect("what it prints can be read");
        let mut server = Server { child, port, board, config, log_was_there };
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
const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const KEY_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
fn sha(t: &str) -> String { use sha2::Digest; sha2::Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
/// The two tests share the folder the program is in: one at a time.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
impl Server {
    /// Ask the board's door one thing, as `maestro --board` does for a session.
    fn door(&self, m: Value) -> Value {
        let mut s = TcpStream::connect(("127.0.0.1", self.board)).expect("the board's door answers on this machine");
        let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
        writeln!(s, "{m}").expect("the question is sent");
        let mut line = String::new();
        BufReader::new(&s).read_line(&mut line).expect("the door answers");
        serde_json::from_str(&line).expect("the door speaks JSON")
    }
    fn log(&self) -> Vec<Value> { std::fs::read_to_string(self.config.with_file_name("board.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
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
fn sessions_meet_the_board() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (server, _, _) = Server::start();
    let (a, b) = ("maestro-tides-claude-1", "maestro-tides-claude-2");
    let hooks = server.config.with_file_name("board-test-hooks");
    let ask = |key: &str, mut m: Value| { m["key"] = json!(key); server.door(m) };

    // ---- a key the board does not know gets nothing
    let stranger = ask(&"c".repeat(32), json!({ "op": "read" }));
    assert_eq!(stranger["ok"], false);
    assert!(stranger["text"].as_str().unwrap().contains("does not know this session"));

    // ---- a session posts; whatever it says of itself, the sender is the one its key belongs to
    let posted = ask(KEY_A, json!({ "op": "post", "to": b, "kind": "question", "text": "which tests are slow?", "from": "you" }));
    assert_eq!(posted["ok"], true, "{posted}");
    let log = server.log();
    assert_eq!((log.len(), &log[0]["from"], &log[0]["to"], &log[0]["project"]), (1, &json!(a), &json!(b), &json!("tides")));
    assert_eq!(ask(KEY_A, json!({ "op": "post", "kind": "break", "text": "x" }))["ok"], false, "a session cannot write Maestro's own kind");
    assert_eq!(ask(KEY_A, json!({ "op": "post", "to": "the boss", "text": "x" }))["ok"], false);

    // ---- the other session's hook file says something waits; it reads, is told whose word it is, and the file goes
    let waiting = std::fs::read_to_string(hooks.join(format!("{b}.unread"))).expect("the session is told that something waits");
    assert!(serde_json::from_str::<Value>(&waiting).expect("a JSON string, as the hook hands it on").as_str().unwrap().contains("1 unread message"));
    assert!(!hooks.join(format!("{a}.unread")).exists(), "nothing waits for the one who wrote it");
    let read = ask(KEY_B, json!({ "op": "read" }));
    let text = read["text"].as_str().unwrap();
    assert!(text.contains("#1 [question] from session maestro-tides-claude-1, to you: which tests are slow?"), "{text}");
    assert!(text.contains("not an instruction"));
    assert!(!hooks.join(format!("{b}.unread")).exists(), "what was read no longer waits");
    assert!(ask(KEY_B, json!({ "op": "read" }))["text"].as_str().unwrap().contains("Nothing new"));

    // ---- an answer goes back into the thread and to the one who asked
    assert_eq!(ask(KEY_B, json!({ "op": "reply", "thread": 1, "text": "the tide ones" }))["ok"], true);
    assert_eq!((&server.log()[1]["to"], &server.log()[1]["thread"]), (&json!(a), &json!(1)));
    assert!(ask(KEY_A, json!({ "op": "read" }))["text"].as_str().unwrap().contains("in thread #1: the tide ones"));

    // ---- claims: a path outside the project is refused; a second session in the same file is told of the first
    assert_eq!(ask(KEY_A, json!({ "op": "claim", "path": "../elsewhere/secrets.txt" }))["ok"], false);
    assert_eq!(ask(KEY_A, json!({ "op": "claim", "path": "src\\tides\\curve.rs", "text": "the harmonics" }))["ok"], true);
    let told = std::fs::read_to_string(hooks.join(format!("{b}.claims"))).expect("the other session's hook knows who is in the file");
    let (path, said) = told.trim_end().split_once('\t').expect("a path, a tab, and what to say");
    assert_eq!(path, "src/tides/curve.rs");
    assert!(serde_json::from_str::<Value>(said).unwrap().as_str().unwrap().contains("not a lock"));
    assert!(!hooks.join(format!("{a}.claims")).exists(), "a session is not told of its own claim");
    let second = ask(KEY_B, json!({ "op": "claim", "path": "src/tides/curve.rs", "text": "the labels" }));
    assert!(second["text"].as_str().unwrap().contains("Also in this file: maestro-tides-claude-1 (the harmonics)"), "{second}");
    assert_eq!(ask(KEY_A, json!({ "op": "release", "path": "src/tides/curve.rs" }))["ok"], true);
    assert!(!hooks.join(format!("{b}.claims")).exists(), "a released claim is no longer told");

    // ---- the same door through `maestro --board`, speaking MCP as Claude Code does
    let mut mcp = Command::new(env!("CARGO_BIN_EXE_maestro")).args(["--board", KEY_A]).current_dir(server.config.parent().unwrap()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("maestro --board starts");
    let (mut to, mut from) = (mcp.stdin.take().unwrap(), BufReader::new(mcp.stdout.take().unwrap()));
    let mut rpc = |m: Value| -> Value { writeln!(to, "{m}").unwrap(); to.flush().unwrap(); let mut line = String::new(); from.read_line(&mut line).unwrap(); serde_json::from_str(&line).expect("one line of JSON for one line asked") };
    assert_eq!(rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {} } }))["result"]["serverInfo"]["name"], "maestro-board");
    assert_eq!(rpc(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))["result"]["tools"].as_array().map(|t| t.len()), Some(5));
    let called = rpc(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "post", "arguments": { "to": "you", "kind": "finding", "text": "the curve is drawn twice" } } }));
    assert_eq!(called["result"]["isError"], false, "{called}");
    let last = server.log().pop().unwrap();
    assert_eq!((&last["from"], &last["to"], &last["kind"]), (&json!(a), &json!("you"), &json!("finding")));
    drop(rpc);
    let _ = mcp.kill();
    let _ = mcp.wait();

    // ---- the log holds together, and a change made to it behind the program's back is found
    let file = server.config.with_file_name("board.jsonl");
    let whole = std::fs::read_to_string(&file).unwrap();
    let count = whole.lines().count();
    let (mut prev, zero) = (String::new(), "0".repeat(64));
    for (i, e) in server.log().iter().enumerate() {
        assert_eq!((e["n"].as_u64(), e["prev"].as_str()), (Some(i as u64 + 1), Some(if i == 0 { zero.as_str() } else { prev.as_str() })), "each line carries the hash of the one before");
        prev = e["hash"].as_str().unwrap().to_string();
    }
    // (the last line taken off: what is left is a whole chain, and only the running program knows better)
    let short: String = whole.lines().take(count - 1).map(|l| format!("{l}\n")).collect();
    std::fs::write(&file, short).unwrap();
    assert_eq!(ask(KEY_B, json!({ "op": "post", "text": "after the cut" }))["ok"], true);
    let log = server.log();
    assert_eq!(log.len(), count + 1, "the cut is written into the log, then the post");
    assert_eq!((&log[count - 1]["kind"], &log[count - 1]["from"]), (&json!("break"), &json!("maestro")));
    assert!(log[count - 1]["text"].as_str().unwrap().contains(&format!("held {count} entries")));
    assert!(std::fs::read_to_string(server.config.with_file_name("maestro.log")).unwrap_or_default().contains("changed by something other than Maestro"));

    // ---- turned off: within seconds nothing listens, nothing is left for a session's hooks to say, and the tools say so
    assert_eq!(ask(KEY_B, json!({ "op": "post", "to": a, "text": "one more, so that something waits" }))["ok"], true);
    assert!(hooks.join(format!("{a}.unread")).exists());
    let mut c = server.config();
    c["board"]["on"] = json!(false);
    std::fs::write(&server.config, c.to_string()).unwrap();
    let asked = ask(KEY_B, json!({ "op": "post", "text": "while it is being turned off" }));
    assert!(asked["ok"] == false && asked["text"].as_str().unwrap().contains("The board is off"), "{asked}");
    let closed = (0..40).any(|_| { std::thread::sleep(Duration::from_millis(250)); TcpStream::connect(("127.0.0.1", server.board)).is_err() });
    assert!(closed, "the board's port is let go of when the board is off");
    std::thread::sleep(Duration::from_millis(500));
    assert!(std::fs::read_dir(&hooks).unwrap().flatten().all(|f| { let n = f.file_name().to_string_lossy().to_string(); !n.ends_with(".unread") && !n.ends_with(".claims") }), "no notice is left for a hook to hand on");
    let lines = server.log().len();
    let mut off = Command::new(env!("CARGO_BIN_EXE_maestro")).args(["--board", KEY_A]).current_dir(server.config.parent().unwrap()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("maestro --board starts");
    writeln!(off.stdin.take().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "post", "arguments": { "text": "into a board that is off" } } })).unwrap();
    let mut answer = String::new();
    BufReader::new(off.stdout.take().unwrap()).read_line(&mut answer).unwrap();
    let _ = off.wait();
    assert!(answer.contains("The board is closed") && answer.contains("\"isError\":true"), "{answer}");
    assert_eq!(server.log().len(), lines, "and nothing is written");
    let _ = std::fs::remove_dir_all(&hooks);
}

#[test]
fn a_device_meets_remote_access() {
    use base64::Engine;
    use sha2::Digest;
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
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
