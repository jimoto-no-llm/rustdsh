//! Real executable + filesystem + loopback HTTP tests. No model credentials.
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "rdsh-e2e-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        fs::create_dir(p.join("dsh")).unwrap();
        // Per-fixture temp root: every spawned rdsh (and its delegated dsh)
        // confines its temp files here, so tests never touch the host's.
        fs::create_dir(p.join("tmp")).unwrap();
        Self(p)
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rdsh"));
        cmd.env_clear();
        for key in ["PATH", "SystemRoot", "WINDIR", "COMSPEC", "TEMP", "TMP"] {
            if let Some(v) = std::env::var_os(key) {
                cmd.env(key, v);
            }
        }
        cmd.args(args)
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env("USERPROFILE", &self.0)
            .env("DSH_HOME", self.0.join("dsh"))
            .env("TMPDIR", self.0.join("tmp"))
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("RDSH_ORIG_BIN", self.0.join("no-original-dsh"))
            // Search tests pin their own fixture engine; a hermetic run must
            // never download the sidecar through the on-demand installer.
            .env("RUSTXNG_SKIP_INSTALL", "1")
            // Never reach a sidecar another test on this machine recorded.
            .env("RUSTXNG_BIN", self.0.join("no-rustxng"));
        cmd
    }
    fn run(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    }
    fn ok(&self, args: &[&str], input: &[u8]) -> Vec<u8> {
        let output = self.run(args, input);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }
    fn settings(&self, value: Value) {
        fs::write(self.0.join("dsh/rdsh.json"), value.to_string()).unwrap();
    }
    fn sessions(&self) -> Value {
        serde_json::from_slice(&self.ok(&["sessions", "--tokens", "--json"], b"")).unwrap()
    }
    fn session(&self, name: &str, raw: &[u8], known_size: bool) -> PathBuf {
        let dir = self.0.join("dsh/sessions/project").join(name);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("messages.jsonl.zstd");
        fs::write(&p, raw_frame(raw, known_size)).unwrap();
        p
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
#[test]
fn dsh_alias_preserves_language_argument_bytes_for_delegation() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let fixture = Fixture::new();
    fs::remove_dir(fixture.0.join("dsh")).unwrap();
    let alias = fixture.0.join("dsh");
    symlink(env!("CARGO_BIN_EXE_rdsh"), &alias).unwrap();
    let original = fixture.0.join("original-dsh");
    fs::write(
        &original,
        "#!/bin/sh\nprintf 'ARGS:'\nprintf '<%s>' \"$@\"\nprintf '\\n'\nprintf 'original stderr 日本語\\n' >&2\nexit 23\n",
    )
    .unwrap();
    fs::set_permissions(&original, fs::Permissions::from_mode(0o755)).unwrap();
    let private_dsh = fixture.0.join("private-dsh");
    fs::create_dir(&private_dsh).unwrap();
    fs::write(
        private_dsh.join(".credentials.yaml"),
        "version: 1\nrefs:\n  TEST: 'yes'\n",
    )
    .unwrap();
    let output = Command::new(&alias)
        .args(["--language", "ja", "tui", "--resume", "日本語"])
        .env("DSH_HOME", private_dsh)
        .env("RDSH_ORIG_BIN", &original)
        // Pin the temp root so the tmp guard stays inside this fixture.
        .env("TMPDIR", fixture.0.join("tmp"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(23), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ARGS:<--language><ja><tui><--resume><日本語>\n"
    );
    assert_eq!(output.stderr, "original stderr 日本語\n".as_bytes());
}

#[test]
fn dashboard_uses_the_persisted_product_language_without_changing_api_data() {
    let fixture = Fixture::new();
    fixture.settings(json!({
        "extras": { "enable": ["serve"] },
        "general": { "language": "zh-CN" }
    }));
    let server = Server::start(&fixture, &["serve", "--port", "0"]);
    let (status, body) = server.request("GET", "/", "", false, "");
    assert_eq!(status, 200);
    assert!(
        body.contains("<html lang=\"zh-CN\" data-rdsh-locale=\"zh-CN\">"),
        "{body}"
    );
    assert!(body.contains("RDSH_UI_LOCALE"));
}

#[test]
fn setup_page_uses_the_resolved_product_language() {
    let fixture = Fixture::new();
    fixture.settings(json!({ "general": { "language": "zh-CN" } }));
    let server = Server::start(&fixture, &["setup", "--web", "--port", "0"]);
    let (status, body) = server.request("GET", "/", "", false, "");
    assert_eq!(status, 200);
    assert!(body.contains("<html lang=\"zh-CN\" data-rdsh-locale=\"zh-CN\">"));
    assert!(body.contains("连接模型"));
}

#[test]
fn empty_browser_connections_close_silently_and_fragmented_headers_are_accepted() {
    for args in [
        vec!["serve", "--port", "0"],
        vec!["setup", "--web", "--port", "0"],
    ] {
        let fixture = Fixture::new();
        fixture.settings(json!({"extras":{"enable":["serve"]}}));
        let server = Server::start(&fixture, &args);
        let mut idle = connect_within(server.port);
        idle.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        idle.shutdown(Shutdown::Write).unwrap();
        let mut bytes = Vec::new();
        idle.read_to_end(&mut bytes).unwrap();
        assert!(
            bytes.is_empty(),
            "idle browser sockets must not cache an HTTP error"
        );

        let mut client = connect_within(server.port);
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        client.write_all(b"GET / HTTP/1.1\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        client
            .write_all(format!("Host: 127.0.0.1:{}\r\n\r\n", server.port).as_bytes())
            .unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    }
}

// Valid RFC 8878 raw-block frames: independent of a compressor or token cache.
fn raw_frame(body: &[u8], known_size: bool) -> Vec<u8> {
    let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd];
    if known_size {
        frame.push(0xa0);
        frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    } else {
        frame.extend_from_slice(&[0, 0x38]);
    }
    let chunks = body.chunks(128 * 1024).collect::<Vec<_>>();
    for (i, chunk) in chunks.iter().enumerate() {
        let header = ((chunk.len() as u32) << 3) | u32::from(i + 1 == chunks.len());
        frame.extend_from_slice(&header.to_le_bytes()[..3]);
        frame.extend_from_slice(chunk);
    }
    frame
}

#[cfg(unix)]
#[test]
fn sessions_known_and_concatenated_frames_cache_and_growth() {
    let f = Fixture::new();
    let p = f.session("one", &vec![b'a'; 4096], true);
    let mut frames = raw_frame(&vec![b'b'; 2048], true);
    frames.extend(raw_frame(&vec![b'c'; 2048], true));
    let two = f.session("two", b"xxxx", true);
    fs::write(two, frames).unwrap();
    for _ in 0..2 {
        for s in f.sessions()["sessions"].as_array().unwrap() {
            assert_eq!(s["tokens"], 1024);
            assert_eq!(s["tokens_exact"], true);
        }
    }
    fs::write(p, raw_frame(&vec![b'd'; 8192], true)).unwrap();
    let rows = f.sessions();
    let s = rows["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "one")
        .unwrap();
    assert_eq!(s["tokens"], 2048);
    assert_eq!(s["tokens_exact"], true);
    fs::write(f.0.join("cache/rdsh/sessions-tokens.json"), b"{broken").unwrap();
    assert_eq!(f.sessions(), rows);
}

#[cfg(unix)]
#[test]
fn sessions_json_preserves_legacy_object_key_order() {
    let f = Fixture::new();
    f.session("one", b"hello", true);
    let output = String::from_utf8(f.ok(&["sessions", "--tokens", "--json"], b"")).unwrap();
    let row = output
        .split("\"sessions\":[{")
        .nth(1)
        .expect("one session row in JSON output");
    let positions = [
        "\"bytes\":",
        "\"id\":",
        "\"mtime\":",
        "\"project\":",
        "\"tokens\":",
        "\"tokens_exact\":",
    ]
    .map(|key| row.find(key).expect("session output field"));
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "legacy session JSON key order changed: {output}"
    );
}

#[test]
fn legacy_cache_cannot_promote_an_old_estimate_to_exact() {
    let f = Fixture::new();
    let p = f.session("one", &vec![b'a'; 8192], true);
    let metadata = fs::metadata(p).unwrap();
    let mtime = metadata
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    // `DSH_HOME` is taken verbatim and `TokensCache::key` joins with a
    // literal "/", so a key built from that same directory plus "/" separators
    // matches the CLI on every host, Windows backslash paths included.
    let key = format!("{}/sessions/project/one", f.0.join("dsh").display());
    let cache = f.0.join("cache/rdsh/sessions-tokens.json");
    fs::create_dir_all(cache.parent().unwrap()).unwrap();
    fs::write(
        cache,
        json!({key:{"mtime":mtime,"bytes":metadata.len(),"decomp":4096,"ts":0}}).to_string(),
    )
    .unwrap();
    let rows = f.sessions();
    let row = &rows["sessions"][0];
    // The schemaless entry claims 4096 decompressed bytes (1024 tokens). It
    // must never surface, or it would promote an old estimate to exact.
    assert_ne!(row["tokens"], 1024, "legacy estimate was promoted: {row}");
    // Unix re-measures the 8192-byte body exactly. Windows session reads fail
    // closed in `open_session_file` (a parent junction swapped after
    // enumeration cannot be opened beneath a trusted handle there), so the row
    // legitimately stays on the stored-bytes/4 estimate instead.
    if cfg!(unix) {
        assert_eq!(row["tokens"], 2048);
        assert_eq!(row["tokens_exact"], true);
    } else {
        // Without a safe beneath-directory open, use a fresh inexact estimate.
        // The legacy cache's decompressed size must not become an exact result.
        assert_eq!(row["tokens"], metadata.len() / 4);
        assert_ne!(row["tokens"], 1024);
        assert_eq!(row["tokens_exact"], false);
    }
}

#[test]
fn unreadable_session_is_inexact_on_first_and_cached_multi_session_views() {
    let f = Fixture::new();
    f.session("good", b"abcdabcd", true);
    let p = f.session("bad", b"abcd", true);
    fs::write(p, b"not zstd!").unwrap();
    for _ in 0..2 {
        let rows = f.sessions();
        let s = rows["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "bad")
            .unwrap();
        assert_eq!(
            s["tokens_exact"], false,
            "corrupt frame was labelled exact: {s}"
        );
    }
}

#[test]
fn partly_corrupt_session_never_reports_an_exact_partial_total() {
    for count in [1, 2] {
        let f = Fixture::new();
        for i in 0..count {
            let p = f.session(&format!("session-{i}"), &vec![b'a'; 4096], true);
            fs::write(p.parent().unwrap().join("broken.jsonl.zstd"), b"not zstd!").unwrap();
        }
        for _ in 0..2 {
            for s in f.sessions()["sessions"].as_array().unwrap() {
                assert_eq!(
                    s["tokens_exact"], false,
                    "partial total labelled exact: {s}"
                );
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn missing_compressed_file_never_reports_an_exact_partial_total() {
    let f = Fixture::new();
    let p = f.session("one", &vec![b'a'; 4096], true);
    std::os::unix::fs::symlink("nonexistent", p.parent().unwrap().join("broken.jsonl.zstd"))
        .unwrap();
    for _ in 0..2 {
        assert_eq!(f.sessions()["sessions"][0]["tokens_exact"], false);
    }
}

#[cfg(unix)]
#[test]
fn streaming_growth_stays_inexact_until_recomputed_single_and_parallel() {
    for count in [1, 2] {
        let f = Fixture::new();
        f.settings(json!({"sessions":{"stale_secs":3600}}));
        for i in 0..count {
            f.session(&format!("session-{i}"), &vec![b'a'; 4096], false);
        }
        for s in f.sessions()["sessions"].as_array().unwrap() {
            assert_eq!(s["tokens"], 1024);
            assert_eq!(s["tokens_exact"], true);
        }
        for i in 0..count {
            f.session(&format!("session-{i}"), &vec![b'b'; 8192], false);
        }
        for _ in 0..2 {
            for s in f.sessions()["sessions"].as_array().unwrap() {
                assert_eq!(s["tokens"], 1024);
                assert_eq!(
                    s["tokens_exact"], false,
                    "stale value promoted to exact: {s}"
                );
            }
        }
        f.settings(json!({"sessions":{"stale_secs":0}}));
        for s in f.sessions()["sessions"].as_array().unwrap() {
            assert_eq!(s["tokens"], 2048);
            assert_eq!(s["tokens_exact"], true);
        }
    }
}

#[cfg(unix)]
#[test]
fn concurrent_session_writers_leave_parseable_correct_cache() {
    let f = Fixture::new();
    for i in 0..20 {
        f.session(&format!("session-{i}"), &vec![b'a'; 4096 + 4 * i], true);
    }
    for _ in 0..8 {
        let cache = f.0.join("cache/rdsh/sessions-tokens.json");
        let _ = fs::remove_file(&cache);
        let children = (0..4)
            .map(|_| {
                f.command(&["sessions", "--tokens", "--json"])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap()
            })
            .collect::<Vec<_>>();
        for child in children {
            let o = child.wait_with_output().unwrap();
            assert!(o.status.success());
            let v: Value = serde_json::from_slice(&o.stdout).unwrap();
            assert_eq!(v["sessions"].as_array().unwrap().len(), 20);
            for s in v["sessions"].as_array().unwrap() {
                let i: usize = s["id"]
                    .as_str()
                    .unwrap()
                    .strip_prefix("session-")
                    .unwrap()
                    .parse()
                    .unwrap();
                assert_eq!(s["tokens"], 1024 + i);
                assert_eq!(s["tokens_exact"], true);
            }
        }
        let value: Value = serde_json::from_slice(&fs::read(cache).unwrap()).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 20);
    }
}

/// Connect to a fixture port, waiting up to 15s for a loaded runner to accept.
fn connect_within(port: u16) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        // On Windows an unreachable loopback port can block for ~2 s per
        // attempt, so connect to the deadline rather than through a fixed
        // number of tries.
        let attempt = std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_secs(1),
        );
        match attempt {
            Ok(stream) => return stream,
            Err(error) => {
                assert!(
                    Instant::now() < deadline,
                    "server did not accept within 15s (port {port}): {error}"
                );
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
}

struct Server {
    child: Child,
    port: u16,
    token: String,
    handoff_path: std::path::PathBuf,
}
impl Server {
    fn start(f: &Fixture, args: &[&str]) -> Self {
        let mut child = f
            .command(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut address = None;
            let mut handoff_path = None;
            let mut startup_lines = Vec::new();
            let mut ready = false;
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if ready {
                    continue;
                }
                startup_lines.push(line.clone());
                if let Some(url) = line
                    .split_whitespace()
                    .find(|s| s.starts_with("http://127.0.0.1:"))
                {
                    address = Some(url.trim_end_matches('/').to_owned());
                }
                for label in [
                    "token handoff file: ",
                    "令牌交接文件: ",
                    "トークン引き渡しファイル: ",
                ] {
                    if let Some((_, path)) = line.split_once(label) {
                        handoff_path = Some(std::path::PathBuf::from(path.trim()));
                        break;
                    }
                }
                if let (Some(address), Some(path)) = (&address, &handoff_path) {
                    let token = std::fs::read_to_string(path).unwrap_or_default();
                    let logged_token =
                        !token.is_empty() && startup_lines.iter().any(|line| line.contains(&token));
                    let has_key_fragment = startup_lines.iter().any(|line| line.contains("#key="));
                    let _ = tx.send((
                        address.clone(),
                        path.clone(),
                        logged_token,
                        has_key_fragment,
                    ));
                    // Keep draining until the child exits: closing the pipe here
                    // would make the server's next log write fail.
                    startup_lines.clear();
                    ready = true;
                }
            }
        });
        let (url, handoff_path, logged_token, has_key_fragment) =
            match rx.recv_timeout(Duration::from_secs(15)) {
                Ok(values) => values,
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("server did not become ready: {error}");
                }
            };
        assert!(!logged_token, "server must not print the bearer token");
        assert!(
            !has_key_fragment,
            "server must not print a token-bearing URL"
        );
        // The token handoff file is written right after the URL is printed, but
        // a loaded runner can delay it; wait on a wall-clock deadline.
        let token_deadline = Instant::now() + Duration::from_secs(15);
        let mut token = None;
        while Instant::now() < token_deadline {
            if let Ok(text) = std::fs::read_to_string(&handoff_path) {
                token = Some(text);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let token = token.expect("server should create its protected token handoff file");
        let address = url.trim_start_matches("http://127.0.0.1:");
        Self {
            child,
            port: address.parse().unwrap(),
            token,
            handoff_path,
        }
    }
    fn request(
        &self,
        method: &str,
        path: &str,
        body: &str,
        authorized: bool,
        extra: &str,
    ) -> (u16, String) {
        let key = if authorized {
            format!("X-RDSH-Token: {}\r\n", self.token)
        } else {
            String::new()
        };
        let mut bytes = Vec::new();
        // Loaded CI runners refuse or reset the loopback connection while the
        // server is still coming up, so retry against a wall-clock deadline
        // instead of a fixed attempt count.
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let mut stream = connect_within(self.port);
            stream
                .set_read_timeout(Some(Duration::from_secs(60)))
                .unwrap();
            write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{key}{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", self.port, body.len()).unwrap();
            bytes.clear();
            let read_failed = stream.read_to_end(&mut bytes).is_err();
            // A reset can truncate the response, so only accept a complete
            // status line; anything else retries until the deadline.
            let response = String::from_utf8_lossy(&bytes).into_owned();
            if let Some((head, body)) = response.split_once("\r\n\r\n") {
                if let Some(status) = head
                    .split_whitespace()
                    .nth(1)
                    .and_then(|value| value.parse().ok())
                {
                    return (status, body.to_owned());
                }
            }
            assert!(
                Instant::now() < deadline,
                "no complete HTTP response within 15s (read failed: {read_failed})"
            );
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    fn stopped(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(TcpStream::connect(("127.0.0.1", self.port)).is_err());
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.handoff_path);
    }
}

#[test]
fn setup_extras_follow_explicit_feature_switches() {
    // Issue #384: an explicit features.<id> must drive both the value the setup
    // UI shows and the value its switches write.
    let f = Fixture::new();
    f.settings(serde_json::json!({"features": {"serve": false}}));
    let setup = Server::start(&f, &["setup", "--web", "--port", "0"]);
    let (status, body) = setup.request("GET", "/api/extras", "", true, "");
    assert_eq!(status, 200);
    let listed: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(listed["enable"], serde_json::json!(["search-web"]));
    assert_eq!(
        setup
            .request("POST", "/api/extras", r#"{"enable":["serve"]}"#, true, "")
            .0,
        200
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(f.0.join("dsh/rdsh.json")).unwrap()).unwrap();
    assert_eq!(saved["features"]["serve"], serde_json::json!(true));
    assert_eq!(saved["extras"]["enable"], serde_json::json!(["serve"]));
    setup.request("POST", "/api/done", "{}", true, "");
}

#[test]
fn setup_save_extras_restart_serve_and_use_real_http_api() {
    let f = Fixture::new();
    let mut setup = Server::start(&f, &["setup", "--web", "--port", "0"]);
    assert_eq!(setup.request("GET", "/api/status", "", false, "").0, 401);
    assert_eq!(setup.request("POST", "/api/done", "{}", false, "").0, 401);
    assert_eq!(setup.request("GET", "/api/status", "", true, "").0, 200);
    assert_eq!(
        setup
            .request(
                "POST",
                "/api/extras",
                r#"{"enable":["serve"]}"#,
                true,
                "Origin: https://evil.example\r\n"
            )
            .0,
        403
    );
    assert_eq!(
        setup
            .request("POST", "/api/extras", r#"{"enable":["serve"]}"#, true, "")
            .0,
        200
    );
    let saved = fs::read(f.0.join("dsh/rdsh.json")).unwrap();
    assert_eq!(
        setup
            .request("POST", "/api/extras", r#"{"enable":false}"#, true, "")
            .0,
        400
    );
    assert_eq!(fs::read(f.0.join("dsh/rdsh.json")).unwrap(), saved);
    assert_eq!(
        setup.request("POST", "/api/done", "{}", true, ""),
        (200, r#"{"ok":true}"#.to_owned())
    );
    setup.stopped();
    fs::create_dir_all(f.0.join("dsh/skills/available")).unwrap();
    fs::create_dir_all(f.0.join("dsh/profiles/default")).unwrap();
    let serve = Server::start(&f, &["serve", "--port", "0"]);
    assert_eq!(serve.request("GET", "/", "", false, "").0, 200);
    for path in ["/api/skills", "/api/profiles", "/api/bench?n=1"] {
        assert_eq!(serve.request("GET", path, "", false, "").0, 401, "{path}");
    }
    assert_eq!(
        serve
            .request("POST", "/api/tokens", r#"{"text":"abcd日本語"}"#, false, "")
            .0,
        401
    );
    let (status, body) = serve.request("POST", "/api/tokens", r#"{"text":"abcd日本語"}"#, true, "");
    assert_eq!(status, 200);
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["tokens"], 4);
    let text = "日本語abcd".repeat(1000);
    let (status, body) = serve.request(
        "POST",
        "/api/prune",
        &json!({"text":text,"max_tokens":100}).to_string(),
        true,
        "",
    );
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert!(v["after"].as_u64().unwrap() <= 100);
    let (status, body) = serve.request("GET", "/api/skills", "", true, "");
    assert_eq!(status, 200);
    let skills: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(skills["kind"], "skills");
    assert!(skills["names"]
        .as_array()
        .unwrap()
        .iter()
        .any(|name| name == "available"));
    let (status, body) = serve.request("GET", "/api/profiles", "", true, "");
    assert_eq!(status, 200);
    let profiles: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(profiles["kind"], "profiles");
    assert!(profiles["names"]
        .as_array()
        .unwrap()
        .iter()
        .any(|name| name == "default"));
    let (status, body) = serve.request("GET", "/api/bench?n=1", "", true, "");
    assert_eq!(status, 200);
    let bench: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(bench["n"], 1);
    let timings = bench["rdsh_version_ms"].as_array().unwrap();
    assert_eq!(timings.len(), 1);
    assert!(timings[0].as_f64().is_some_and(|ms| ms >= 0.0));
    assert_eq!(
        serve
            .request("GET", "/api/version", "", true, "Host: evil.example\r\n")
            .0,
        400
    );
    assert_eq!(fs::read(f.0.join("dsh/rdsh.json")).unwrap(), saved);
}

#[cfg(unix)]
#[test]
fn path_search_skips_non_executable_dsh_and_node_candidates() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn write_mode(path: &std::path::Path, contents: &str, mode: u32) {
        fs::write(path, contents).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    let f = Fixture::new();
    let first = f.0.join("first");
    let second = f.0.join("second");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    let search_path = format!("{}:{}", first.display(), second.display());
    let second_dsh = second.join("dsh");
    write_mode(&second_dsh, "#!/bin/sh\necho DUMMY_VALID_DSH\n", 0o755);
    let second_node = second.join("node");
    write_mode(
        &second_node,
        "#!/bin/sh\nprintf 'DUMMY_VALID_NODE\\n'\n",
        0o755,
    );

    let run_stub = |original: Option<&std::path::Path>| {
        let mut command = f.command(&["--no-slim", "--profile", "web"]);
        command
            .env("PATH", &search_path)
            .env_remove("RDSH_ORIG_BIN")
            .env_remove("DSH_ORIG_BIN");
        if let Some(original) = original {
            command.env("RDSH_ORIG_BIN", original);
        }
        command.output().unwrap()
    };
    let assert_marker = |output: Output, marker: &str| {
        assert!(
            output.status.success(),
            "delegation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            stdout.contains(marker),
            "expected {marker:?}, got {stdout:?}"
        );
    };

    // A directory and a non-executable file must both be skipped in favor of
    // the later usable DSH; a PATH entry resolving to rdsh itself stays skipped.
    let first_dsh = first.join("dsh");
    fs::create_dir(&first_dsh).unwrap();
    let output = run_stub(None);
    assert_marker(output, "DUMMY_VALID_DSH");

    fs::remove_dir(&first_dsh).unwrap();
    write_mode(&first_dsh, "not executable\n", 0o644);
    let output = run_stub(None);
    assert_marker(output, "DUMMY_VALID_DSH");

    fs::remove_file(&first_dsh).unwrap();
    symlink(env!("CARGO_BIN_EXE_rdsh"), &first_dsh).unwrap();
    let output = run_stub(None);
    assert_marker(output, "DUMMY_VALID_DSH");

    // An explicit original path keeps priority even when it is outside PATH.
    let explicit_dsh = f.0.join("explicit/dsh");
    fs::create_dir_all(explicit_dsh.parent().unwrap()).unwrap();
    write_mode(
        &explicit_dsh,
        "#!/bin/sh\nprintf 'EXPLICIT_DSH\\n'\n",
        0o755,
    );
    let output = run_stub(Some(&explicit_dsh));
    assert_marker(output, "EXPLICIT_DSH");

    // A .js override still uses Node, but skips a non-executable earlier Node.
    let first_node = first.join("node");
    write_mode(&first_node, "not executable\n", 0o644);
    let original_js = f.0.join("original.js");
    fs::write(&original_js, "process.stdout.write('DUMMY_JS\\n')\n").unwrap();
    let output = run_stub(Some(&original_js));
    assert_marker(output, "DUMMY_VALID_NODE");
}

#[test]
fn http_browser_origin_guard_preserves_authenticated_native_clients() {
    let f = Fixture::new();
    f.settings(json!({"extras":{"enable":[]}}));
    let saved = fs::read(f.0.join("dsh/rdsh.json")).unwrap();
    let mut setup = Server::start(&f, &["setup", "--web", "--port", "0"]);
    for metadata in [
        "Sec-Fetch-Site: same-origin\r\n",
        "Sec-Fetch-Dest: empty\r\n",
        "Sec-Fetch-User: ?1\r\n",
        "sEc-FeTcH-sItE: \r\n",
    ] {
        for (path, body) in [
            ("/api/extras", r#"{"enable":["serve"]}"#),
            ("/api/done", "{}"),
        ] {
            assert_eq!(
                setup.request("POST", path, body, true, metadata).0,
                403,
                "{path}: {metadata}"
            );
        }
        assert_eq!(fs::read(f.0.join("dsh/rdsh.json")).unwrap(), saved);
        assert_eq!(
            setup.request("GET", "/api/status", "", true, metadata).0,
            200
        );
    }
    let origin = format!(
        "Origin: http://127.0.0.1:{}\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Dest: empty\r\n",
        setup.port
    );
    assert_eq!(
        setup
            .request(
                "POST",
                "/api/extras",
                r#"{"enable":["serve"]}"#,
                false,
                &origin
            )
            .0,
        401
    );
    assert_eq!(fs::read(f.0.join("dsh/rdsh.json")).unwrap(), saved);
    assert_eq!(
        setup
            .request(
                "POST",
                "/api/extras",
                r#"{"enable":["serve"]}"#,
                true,
                &origin
            )
            .0,
        200
    );
    assert_eq!(
        setup.request("POST", "/api/done", "{}", true, &origin).0,
        200
    );
    setup.stopped();

    let serve = Server::start(&f, &["serve", "--port", "0"]);
    for metadata in [
        "Sec-Fetch-Site: cross-site\r\n",
        "Sec-Fetch-Dest: empty\r\n",
        "Sec-Fetch-User: ?1\r\n",
    ] {
        assert_eq!(
            serve
                .request("POST", "/api/tokens", r#"{"text":"abcd"}"#, true, metadata)
                .0,
            403
        );
    }
    let origin = format!(
        "Origin: http://localhost:{}\r\nSec-Fetch-Site: same-origin\r\n",
        serve.port
    );
    for headers in ["", "Sec-Fetch-Mode: cors\r\n", origin.as_str()] {
        assert_eq!(
            serve
                .request("POST", "/api/tokens", r#"{"text":"abcd"}"#, false, headers)
                .0,
            401
        );
        let (status, body) =
            serve.request("POST", "/api/tokens", r#"{"text":"abcd"}"#, true, headers);
        assert_eq!(status, 200);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["tokens"], 1);
    }
}

#[test]
fn http_truncated_and_oversized_requests_do_not_damage_serve() {
    let f = Fixture::new();
    f.settings(json!({"extras":{"enable":["serve"]}}));
    let server = Server::start(&f, &["serve", "--port", "0"]);
    for (index, request) in [
        format!(
            "POST /api/tokens HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 10\r\n\r\nx",
            server.port
        ),
        format!(
            "POST /api/tokens HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 70000\r\n\r\n",
            server.port
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut stream = connect_within(server.port);
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        stream.shutdown(Shutdown::Write).unwrap();
        let mut response = Vec::new();
        if let Err(error) = stream.read_to_end(&mut response) {
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset,
                "malformed request {index} did not finish its response: {error}"
            );
        }
        if response.is_empty() {
            assert_eq!(
                index, 0,
                "an oversized request should receive an explicit 413 response"
            );
            continue;
        }
        let response = String::from_utf8(response).unwrap();
        let (head, body) = response
            .split_once("\r\n\r\n")
            .expect("malformed requests receive an HTTP error response");
        let status = head.split_whitespace().nth(1).unwrap();
        assert!(
            status == "400" || status == "413",
            "unexpected HTTP status {status}"
        );
        let content_length = head
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length: "))
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert_eq!(body.len(), content_length, "truncated error response");
    }
    assert_eq!(server.request("GET", "/api/version", "", false, "").0, 401);
    assert_eq!(server.request("GET", "/api/version", "", true, "").0, 200);
}

#[test]
fn cli_tokens_prune_compact_search_logs_guard_and_settings_work_together() {
    let f = Fixture::new();
    assert_eq!(
        serde_json::from_slice::<Value>(&f.ok(&["tokens"], "abcd日本語".as_bytes())).unwrap()
            ["tokens"],
        4
    );
    let source = "START\n".to_owned() + &"日本語 context\n".repeat(1000) + "END";
    let pruned = f.ok(&["prune", "--max-tokens", "100"], source.as_bytes());
    assert!(String::from_utf8_lossy(&pruned).contains("START"));
    assert!(String::from_utf8_lossy(&pruned).contains("END"));
    assert!(
        serde_json::from_slice::<Value>(&f.ok(&["tokens"], &pruned)).unwrap()["tokens"]
            .as_u64()
            .unwrap()
            <= 101
    ); // CLI appends a newline.
    let file = f.0.join("conversation.jsonl");
    let conversation = "{\"role\":\"system\",\"content\":\"START\"}\n".to_owned()
        + &"{\"role\":\"tool\",\"content\":\"old context\"}\n".repeat(1000)
        + "{\"role\":\"user\",\"content\":\"END\"}";
    fs::write(&file, &conversation).unwrap();
    let compact = f.ok(
        &["compact", file.to_str().unwrap(), "--max-tokens", "300"],
        b"",
    );
    assert!(String::from_utf8_lossy(&compact).contains("START"));
    assert!(String::from_utf8_lossy(&compact).contains("END"));
    assert_eq!(fs::read_to_string(file).unwrap(), conversation);
    for count in [8, 40] {
        let dir = f.0.join(format!("search-{count}"));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("node_modules")).unwrap();
        fs::write(dir.join("node_modules/ignored.txt"), "needle").unwrap();
        for i in 0..count {
            fs::write(dir.join(format!("{i}.txt")), "nothing\nneedle\n").unwrap();
        }
        let output = f.run(
            &[
                "search",
                "needle",
                "--dir",
                dir.to_str().unwrap(),
                "--max",
                "3",
            ],
            b"",
        );
        if cfg!(unix) {
            assert!(
                output.status.success(),
                "search: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let text = String::from_utf8(output.stdout).unwrap();
            assert_eq!(text.lines().count(), 3);
            assert!(!text.contains("ignored.txt"));
        } else {
            // #184 security gate: native search is Unix-only.
            assert!(!output.status.success());
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("unavailable on this platform")
            );
        }
    }
    // Positive log selection stays under the approved logs root. Outside-file
    // refusals are pinned separately in log_session_boundaries.rs.
    let logs_dir = f.0.join("dsh/logs");
    fs::create_dir_all(&logs_dir).unwrap();
    let log = logs_dir.join("test.log");
    fs::write(&log, "old\nerror first\nnormal\nerror last\n").unwrap();
    assert!(String::from_utf8(f.ok(
        &[
            "logs",
            "--file",
            log.to_str().unwrap(),
            "--tail",
            "2",
            "--grep",
            "error"
        ],
        b""
    ))
    .unwrap()
    .contains("error last"));
    fs::write(logs_dir.join("named.log"), "named log\n").unwrap();
    assert!(
        String::from_utf8(f.ok(&["logs", "--file", "named.log"], b""))
            .unwrap()
            .contains("named log")
    );
    f.ok(&["settings", "set", "guard.deny", "danger*"], b"");
    assert_eq!(
        f.run(&["guard"], b"danger operation").status.code(),
        Some(2)
    );
    assert!(f.run(&["guard"], b"safe operation").status.success());

    let allowed = f.0.join("policy-project");
    let outside = f.0.join("policy-outside");
    fs::create_dir_all(&allowed).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(allowed.join("same.txt"), "same operation text").unwrap();
    fs::write(outside.join("same.txt"), "same operation text").unwrap();
    let policy_path = f.0.join("hook-policy.json");
    fs::write(
        &policy_path,
        json!({
            "schema": 1,
            "rules": [{
                "id": "project-read",
                "tool": "Read",
                "access": "read",
                "roots": [allowed.to_string_lossy()]
            }]
        })
        .to_string(),
    )
    .unwrap();
    let policy_path = policy_path.to_str().unwrap();
    let hook = |cwd: &std::path::Path, tool: &str, file: &str| {
        let tool_input = if tool == "Write" {
            json!({ "file_path": file, "content": "same operation text" })
        } else {
            json!({ "file_path": file })
        };
        json!({
            "cwd": cwd.to_string_lossy(),
            "description": "same operation text",
            "tool_name": tool,
            "tool_input": tool_input
        })
        .to_string()
    };
    let classify = |input: String| {
        let result = f.run(
            &["guard", "--policy-file", policy_path, "--json"],
            input.as_bytes(),
        );
        assert!(
            result.status.success(),
            "structured JSON decision should use stdout: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let permitted = classify(hook(&allowed, "Read", "same.txt"));
    assert_eq!(permitted["classification"], "allow");
    assert!(permitted.get("decision").is_none());
    assert_eq!(permitted["rule_id"], "project-read");
    let paged_read = classify(
        json!({
            "cwd": allowed.to_string_lossy(),
            "description": "same operation text",
            "tool_name": "Read",
            "tool_input": { "file_path": "same.txt", "offset": 2, "limit": 8 }
        })
        .to_string(),
    );
    assert_eq!(paged_read["classification"], "allow");
    let outside_file = classify(hook(&outside, "Read", "same.txt"));
    assert_eq!(outside_file["classification"], "deny");
    assert_eq!(outside_file["reason"], "path_outside_allowed_root");
    let changed_tool = classify(hook(&allowed, "Write", "same.txt"));
    assert_eq!(changed_tool["classification"], "deny");
    assert_eq!(changed_tool["reason"], "tool_not_allowed");
    let unsupported_shell = classify(
        json!({
            "cwd": allowed.to_string_lossy(),
            "tool_name": "Bash",
            "tool_input": { "command": "cat same.txt" }
        })
        .to_string(),
    );
    assert_eq!(unsupported_shell["classification"], "unknown");
    assert_eq!(
        unsupported_shell["reason"],
        "shell_command_parse_unsupported"
    );
    let unsupported_argument = classify(
        json!({
            "cwd": allowed.to_string_lossy(),
            "tool_name": "Read",
            "tool_input": { "file_path": "same.txt", "command": "cat same.txt" }
        })
        .to_string(),
    );
    assert_eq!(unsupported_argument["classification"], "unknown");
    assert_eq!(unsupported_argument["reason"], "tool_schema_unsupported");
    let malformed = classify("{broken".to_owned());
    assert_eq!(malformed["classification"], "unknown");
    assert_eq!(malformed["reason"], "invalid_json");
    assert!(!outside_file
        .to_string()
        .contains(outside.to_string_lossy().as_ref()));

    f.ok(&["settings", "set", "search.max", "42"], b"");
    assert!(!f
        .run(&["settings", "set", "search.max", "bad"], b"")
        .status
        .success());
    assert_eq!(
        String::from_utf8(f.ok(&["settings", "get", "search.max"], b""))
            .unwrap()
            .trim(),
        "42"
    );
}

#[test]
fn web_search_gate_and_real_http_results_and_failure() {
    let f = Fixture::new();
    // search-web は既定ON。ゲートの確認は明示的な opt-out で行う。
    f.settings(json!({"features":{"search-web":false}}));
    assert!(!f.run(&["search-web", "hello"], b"").status.success());
    for status in [200, 503] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        f.settings(json!({"extras":{"enable":["search-web"]},"search":{"searxng_url":format!("http://127.0.0.1:{port}/fixture")}}));
        let handler = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "search never connected");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            // Accepted sockets can inherit the listener's nonblocking mode.
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            assert!(first.starts_with("GET /fixture/search?q=hello+%E6%97%A5%E6%9C%AC%E8%AA%9E"));
            let mut line = String::new();
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
            }
            let body = r#"<article class="result"><h3><a href="https://example.com/a">Alpha</a></h3><p class="content">A &amp; B</p></article><article class="result"><h3><a href="https://example.com/b">Beta</a></h3></article>"#;
            write!(stream, "HTTP/1.1 {status} Fixture\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        });
        let result = f.run(
            &["search-web", "hello 日本語", "--limit", "1", "--json"],
            b"",
        );
        handler.join().unwrap();
        if status == 200 {
            assert!(result.status.success());
            let value: Value = serde_json::from_slice(&result.stdout).unwrap();
            assert_eq!(value["results"].as_array().unwrap().len(), 1);
            assert_eq!(value["results"][0]["title"], "Alpha");
            assert_eq!(value["results"][0]["content"], "A & B");
        } else {
            assert!(!result.status.success());
            assert!(String::from_utf8_lossy(&result.stderr).contains("HTTP 503"));
        }
    }
}

/// #388: 2文字ASCII語（CI/UI/Go）のセッション検索が0件にならない。
///
/// セッション本文は Unix 専用の no-follow open（`file_security::Root`）でしか
/// 読めないため、Windows では元から `# sessions (0)` になる。そこでここでは
/// 「検索語を受け付けて正常終了し、セッション節を必ず出す」ことだけを共通で見て、
/// 実際のヒットは Unix でのみ検証する。語の採否そのものは src/context.rs の
/// 単体テスト（two_char_ascii_terms_are_searchable）が全OSで担保する。
#[test]
fn context_search_finds_two_char_ascii_terms() {
    let f = Fixture::new();
    f.settings(json!({"features": {"context_engine": true}}));
    let dir = f.0.join("dsh/sessions/p/s");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("transcript.jsonl"),
        "{\"content\":\"CI pipeline UI Go TypeScript \u{65e5}\u{672c}\u{8a9e}\u{691c}\u{7d22}\"}\n",
    )
    .unwrap();
    for query in [
        "CI",
        "UI",
        "Go",
        "pipeline",
        "\u{65e5}\u{672c}\u{8a9e}\u{691c}\u{7d22}",
    ] {
        let out = f.ok(&["context", "search", query], b"");
        let text = String::from_utf8_lossy(&out);
        assert!(
            text.contains("# sessions ("),
            "query {query:?} should report the session section, got:\n{text}"
        );
        #[cfg(unix)]
        assert!(
            text.contains("# sessions (1)") && text.contains("[session]"),
            "query {query:?} should hit the fixture session, got:\n{text}"
        );
    }
}

/// #389: tokens/compute の chars は文字数（Unicode scalar 数）。
#[test]
fn tokens_chars_counts_characters_not_bytes() {
    let f = Fixture::new();
    let v: Value =
        serde_json::from_slice(&f.ok(&["tokens"], "\u{65e5}\u{672c}\u{8a9e}".as_bytes())).unwrap();
    assert_eq!(v["tokens"], 3);
    assert_eq!(v["chars"], 3);
    let line = "{\"v\":1,\"id\":\"review\",\"op\":\"tokens.estimate\",\"text\":\"\u{65e5}\u{672c}\u{8a9e}\"}\n";
    let v: Value = serde_json::from_slice(&f.ok(&["compute", "--once"], line.as_bytes())).unwrap();
    assert_eq!(v["chars"], 3);
    let batch = "{\"v\":1,\"id\":\"review\",\"op\":\"tokens.estimate_batch\",\"texts\":[\"\u{65e5}\u{672c}\u{8a9e}\",\"\u{e9}\",\"abc\"]}\n";
    let v: Value = serde_json::from_slice(&f.ok(&["compute", "--once"], batch.as_bytes())).unwrap();
    assert_eq!(v["chars"], serde_json::json!([3, 1, 3]));
}

/// The tmp guard: a delegated run gets its own TMPDIR, quiet orphans go on
/// the next delegated start, and RDSH_NO_TMP_GUARD=1 keeps the old behavior.
#[cfg(unix)]
#[test]
fn delegated_runs_get_a_scoped_tmpdir_and_orphans_are_reclaimed() {
    use std::os::unix::fs::PermissionsExt;

    fn age(path: &std::path::Path, hours: u64) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(
                std::fs::FileTimes::new()
                    .set_modified(std::time::SystemTime::now() - Duration::from_secs(hours * 3600)),
            )
            .unwrap();
    }

    let fixture = Fixture::new();
    let tmp_root = fixture.0.join("tmp");
    // A legacy dsh-workspace-changes orphan, quiet for over 24 hours.
    let orphan = tmp_root.join("dsh-workspace-changes-e2e");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("snap.bin"), vec![0u8; 2048]).unwrap();
    age(&orphan.join("snap.bin"), 25);

    let original = fixture.0.join("original-dsh");
    fs::write(
        &original,
        "#!/bin/sh\nprintf '%s' \"$TMPDIR\"\ntouch \"$TMPDIR/alive\"\n",
    )
    .unwrap();
    fs::set_permissions(&original, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        fixture.0.join("dsh/.credentials.yaml"),
        "version: 1\nrefs:\n  TEST: 'yes'\n",
    )
    .unwrap();

    let boot = |extra_env: &[(&str, &str)]| -> Output {
        let mut command = fixture.command(&["boot", "--profile", "tui"]);
        command.env("RDSH_ORIG_BIN", &original);
        for (key, value) in extra_env {
            command.env(key, value);
        }
        command.output().unwrap()
    };

    // 1. First delegated run: the quiet orphan is reclaimed with one stderr
    //    line, and dsh runs inside a fresh rdsh-tmp-<pid> directory.
    let first = boot(&[]);
    assert!(first.status.success(), "{first:?}");
    let first_dir = String::from_utf8(first.stdout).unwrap();
    assert!(
        first_dir.starts_with(tmp_root.join("rdsh-tmp-").to_str().unwrap()),
        "child TMPDIR must live under the temp root, got {first_dir}"
    );
    assert!(std::path::Path::new(&first_dir).is_dir());
    assert!(std::path::Path::new(&first_dir).join("alive").is_file());
    let stderr = String::from_utf8_lossy(&first.stderr);
    assert!(
        stderr.contains("tmp guard: removed 1 orphan snapshot dir"),
        "expected the reclaim line, got: {stderr}"
    );
    assert!(!orphan.exists(), "the quiet orphan must be gone");

    // 2. On unix, delegation is exec: the first run's dir survives its own
    //    process, and the next delegated start reclaims it (dead owner pid).
    let second = boot(&[]);
    assert!(second.status.success(), "{second:?}");
    let second_dir = String::from_utf8(second.stdout).unwrap();
    assert_ne!(second_dir, first_dir);
    assert!(
        !std::path::Path::new(&first_dir).exists(),
        "the dead-owner dir must be reclaimed by the next start"
    );
    assert!(std::path::Path::new(&second_dir).is_dir());

    // 3. Opt-out: the environment is handed over untouched and nothing is
    //    reclaimed while RDSH_NO_TMP_GUARD=1 is set.
    let quiet = tmp_root.join("dsh-workspace-changes-quiet");
    fs::create_dir_all(&quiet).unwrap();
    fs::write(quiet.join("snap.bin"), vec![0u8; 128]).unwrap();
    age(&quiet.join("snap.bin"), 25);
    let opted_out = boot(&[("RDSH_NO_TMP_GUARD", "1")]);
    assert!(opted_out.status.success(), "{opted_out:?}");
    assert_eq!(
        String::from_utf8(opted_out.stdout).unwrap(),
        tmp_root.to_str().unwrap(),
        "the child must see the caller's TMPDIR verbatim"
    );
    let stderr = String::from_utf8_lossy(&opted_out.stderr);
    assert!(!stderr.contains("tmp guard"), "got: {stderr}");
    assert!(quiet.is_dir(), "the orphan must stay while opted out");
}

/// `rdsh doctor` reports snapshot bloat sources and leftover orphans
/// read-only: it never deletes anything.
#[test]
fn doctor_reports_orphan_snapshots_and_large_untracked_paths() {
    let fixture = Fixture::new();
    // Make the fixture a working tree so the untracked-path check has one.
    let init = Command::new("git")
        .arg("-C")
        .arg(&fixture.0)
        .args(["init", "-q"])
        .output()
        .unwrap();
    assert!(init.status.success(), "{init:?}");
    // A sparse untracked file over the 100 MB warning threshold.
    fs::File::create(fixture.0.join("huge-untracked.bin"))
        .unwrap()
        .set_len(120 * 1024 * 1024)
        .unwrap();
    // A quiet orphan under the fixture temp root.
    let orphan = fixture.0.join("tmp/dsh-workspace-changes-doctor");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("snap.bin"), vec![0u8; 4096]).unwrap();
    fs::File::options()
        .write(true)
        .open(orphan.join("snap.bin"))
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_modified(std::time::SystemTime::now() - Duration::from_secs(25 * 3600)),
        )
        .unwrap();

    let report = fixture.run(&["doctor"], b"");
    let text = String::from_utf8_lossy(&report.stdout);
    assert!(
        text.contains("tmp guard: untracked 'huge-untracked.bin'"),
        "expected the untracked-path warning, got: {text}"
    );
    // Orphan reclaim and its doctor warning are Linux/macOS only.
    if cfg!(unix) {
        assert!(
            text.contains("tmp guard: 1 orphan dsh workspace snapshot dir"),
            "expected the orphan warning, got: {text}"
        );
    }
    assert!(orphan.is_dir(), "doctor must not delete anything");

    let json = fixture.run(&["doctor", "--json"], b"");
    let v: Value = serde_json::from_slice(&json.stdout).unwrap();
    let warnings = v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(warnings.contains("huge-untracked.bin"), "{warnings}");
    if cfg!(unix) {
        assert!(
            warnings.contains("1 orphan dsh workspace snapshot dir"),
            "{warnings}"
        );
    }
}
