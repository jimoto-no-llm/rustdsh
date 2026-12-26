// Credential inventory and explicit, source-scoped sharing.
//
// Only selected entries from well-known external login stores are mirrored into
// `$DSH_HOME/.credentials.yaml`, which is the only writable credential layer
// dsh itself reads for OAuth grants:
//
//   ~/.codex/auth.json                  (Codex CLI: ChatGPT OAuth + optional key)
//   $XDG_DATA_HOME/opencode/auth.json   (opencode logins, e.g. openai OAuth)
//   ~/.local/share/opencode/auth.json   (same, default data dir)
//
// Safety rules (the file holds live secrets, dsh refreshes them in place):
//   1. never delete or rename anything, only add/replace single entries
//   2. never overwrite a record with an older grant (compare `expires`,
//      fall back to source-file mtime vs credentials-file mtime)
//   3. keep the file at 0600, otherwise dsh refuses to read it
//   4. every other byte of the document is preserved (line surgery, no re-emit)

// Issue #87 epic memo (87-1 design decision, comment only, no routing logic yet):
//   - Placement UNDECIDED: rdsh is a launcher/sim (passthrough delegation in
//     src/main.rs), not an LLM gateway. Candidates: (a) advise profile choice
//     at startup only, (b) rewrite agent-default-model in cordis.patch.yml,
//     (c) relay requests. No implementation until 87-1 picks one.
//   - Price source: official pages only (URL/format/refresh TBD for 2 firms);
//     start with a manual table (87-2), auto-fetch comes later (87-3).
//   - Formula (units fixed in 87-1): effective price = API price x model
//     multiplier x (monthly fee / Credits); two worked examples TBD in 87-1.
//   - Related: provider_needs_in(&grants, &doc) detection (ok/importable/missing) excludes
//     unusable routes in 87-2; ZDR mode is split out to 87-5 (requirements first).

pub(crate) mod native_oauth;

use crate::auth_sharing::{AuthArgs, SharingLock, SharingPolicy};
use std::collections::HashMap;

const RECORD_SCOPE: &str = "llm-pi-ai";

pub(crate) fn home() -> Option<String> {
    crate::inspect::home_dir()
}

pub fn creds_path() -> String {
    format!("{}/.credentials.yaml", crate::inspect::dsh_home())
}

fn data_dir() -> Option<String> {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return Some(x);
        }
    }
    // opencode on native Windows keeps auth under %APPDATA% (Roaming).
    #[cfg(target_os = "windows")]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            if !a.is_empty() {
                return Some(a);
            }
        }
    }
    home().map(|h| format!("{h}/.local/share"))
}

/// Where `opencode.json` (the OpenCode settings file) lives. Shown by
/// `rdsh setup` so first-run users can find the settings screen.
pub(crate) fn config_dir() -> Option<String> {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.is_empty() {
            return Some(x);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            if !a.is_empty() {
                return Some(a);
            }
        }
    }
    home().map(|h| format!("{h}/.config"))
}

fn opencode_config_path() -> Option<String> {
    config_dir().map(|c| format!("{c}/opencode/opencode.json"))
}

/// opencode's provider key -> dsh record id. Only `openai` needs renaming
/// (dsh's route is `openai-codex`); everything else passes through verbatim
/// when it fits the record-id grammar, otherwise it is skipped with a note.
fn provider_id(opencode_key: &str) -> Option<String> {
    if opencode_key == "openai" {
        return Some("openai-codex".to_string());
    }
    if opencode_key.len() <= 128 && is_record_id(opencode_key) {
        return Some(opencode_key.to_string());
    }
    None
}

pub(crate) fn is_record_id(s: &str) -> bool {
    let mut c = s.chars();
    match c.next() {
        Some(f) if f.is_ascii_lowercase() => {}
        _ => return false,
    }
    s.chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

#[derive(Clone)]
struct OauthGrant {
    provider: String,
    access: String,
    refresh: String,
    expires: Option<i64>,
    account_id: Option<String>,
    from: String,
    source_path: String,
    src_mtime_ms: u64,
}

impl std::fmt::Debug for OauthGrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OauthGrant")
            .field("provider", &self.provider)
            .field("access", &"[REDACTED]")
            .field("refresh", &"[REDACTED]")
            .field("expires", &self.expires)
            .field("account_id", &self.account_id)
            .field("from", &self.from)
            .field("source_path", &self.source_path)
            .field("src_mtime_ms", &self.src_mtime_ms)
            .finish()
    }
}

impl Drop for OauthGrant {
    fn drop(&mut self) {
        crate::secure_mem::zero_string(&mut self.access);
        crate::secure_mem::zero_string(&mut self.refresh);
    }
}

#[derive(Clone)]
struct ApiKey {
    name: String,
    value: String,
    from: String,
    source_path: String,
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiKey")
            .field("name", &self.name)
            .field("value", &"[REDACTED]")
            .field("from", &self.from)
            .field("source_path", &self.source_path)
            .finish()
    }
}

impl Drop for ApiKey {
    fn drop(&mut self) {
        crate::secure_mem::zero_string(&mut self.value);
    }
}

fn mtime_ms(p: &str) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn read_json(path: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn str_field(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn num_field(v: &serde_json::Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}

// --- JWT exp (best effort, no deps) ----------------------------------------

fn b64url_val(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut n = 0;
    for &c in bytes {
        if c == b'=' {
            break;
        }
        let v = b64url_val(c)?;
        buf = (buf << 6) | v;
        n += 1;
        if n == 4 {
            out.push((buf >> 16) as u8);
            out.push((buf >> 8) as u8);
            out.push(buf as u8);
            buf = 0;
            n = 0;
        }
    }
    match n {
        0 => {}
        2 => {
            out.push((buf >> 4) as u8);
        }
        3 => {
            out.push((buf >> 10) as u8);
            out.push((buf >> 2) as u8);
        }
        _ => return None,
    }
    Some(out)
}

/// Seconds-since-epoch `exp` claim of a JWT access token, in milliseconds.
fn jwt_exp_ms(token: &str) -> Option<i64> {
    let mut parts = token.split('.');
    let payload = parts.nth(1)?;
    let raw = b64url_decode(payload)?;
    let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    v.get("exp")?.as_i64()?.checked_mul(1000)
}

// --- external stores --------------------------------------------------------

fn scan_codex(grants: &mut Vec<OauthGrant>, keys: &mut Vec<ApiKey>) {
    let h = match home() {
        Some(h) => h,
        None => return,
    };
    let path = format!("{h}/.codex/auth.json");
    let v = match read_json(&path) {
        Some(v) => v,
        None => return,
    };
    let mt = mtime_ms(&path);
    if let Some(k) = v.get("OPENAI_API_KEY").and_then(|x| x.as_str()) {
        if !k.is_empty() {
            keys.push(ApiKey {
                name: "OPENAI_API_KEY".to_string(),
                value: k.to_string(),
                from: "codex".to_string(),
                source_path: path.clone(),
            });
        }
    }
    if let Some(t) = v.get("tokens") {
        let access = str_field(t, "access_token").unwrap_or_default();
        let refresh = str_field(t, "refresh_token").unwrap_or_default();
        if !access.is_empty() && !refresh.is_empty() {
            grants.push(OauthGrant {
                provider: "openai-codex".to_string(),
                access: access.clone(),
                refresh,
                expires: jwt_exp_ms(&access),
                account_id: str_field(t, "account_id"),
                from: "codex".to_string(),
                source_path: path.clone(),
                src_mtime_ms: mt,
            });
        }
    }
}

fn scan_opencode(grants: &mut Vec<OauthGrant>, notes: &mut Vec<String>) {
    let mut paths = Vec::new();
    if let Some(d) = data_dir() {
        paths.push(format!("{d}/opencode/auth.json"));
    }
    if let Some(h) = home() {
        let alt = format!("{h}/.config/opencode/auth.json");
        if !paths.contains(&alt) {
            paths.push(alt);
        }
    }
    for path in paths {
        let v = match read_json(&path) {
            Some(v) => v,
            None => continue,
        };
        let obj = match v.as_object() {
            Some(o) => o,
            None => continue,
        };
        let mt = mtime_ms(&path);
        for (key, entry) in obj {
            if entry.get("type").and_then(|v| v.as_str()) != Some("oauth") {
                continue;
            }
            let access = str_field(entry, "access").unwrap_or_default();
            let refresh = str_field(entry, "refresh").unwrap_or_default();
            if access.is_empty() || refresh.is_empty() {
                continue;
            }
            match provider_id(key) {
                Some(provider) => grants.push(OauthGrant {
                    provider,
                    access,
                    refresh,
                    expires: num_field(entry, "expires"),
                    account_id: str_field(entry, "accountId"),
                    from: "opencode".to_string(),
                    source_path: path.clone(),
                    src_mtime_ms: mt,
                }),
                // Provider names in external files are untrusted as well.
                None => notes.push("opencode login skipped: invalid provider id".to_string()),
            }
        }
    }
}

// --- credentials.yaml (minimal line-preserving reader/writer) ---------------

#[derive(Clone, Default)]
struct StoredGrant {
    kind: String,
    access: Option<String>,
    expires: Option<i64>,
}

impl std::fmt::Debug for StoredGrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredGrant")
            .field("kind", &self.kind)
            .field("access", &self.access.as_ref().map(|_| "[REDACTED]"))
            .field("expires", &self.expires)
            .finish()
    }
}

impl Drop for StoredGrant {
    fn drop(&mut self) {
        if let Some(access) = self.access.as_mut() {
            crate::secure_mem::zero_string(access);
        }
    }
}

#[derive(Default)]
struct CredsDoc {
    text: String,
    version_ok: bool,
    grants: HashMap<String, StoredGrant>,
    refs: HashMap<String, String>,
}

impl std::fmt::Debug for CredsDoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredsDoc")
            .field("text", &"[REDACTED]")
            .field("version_ok", &self.version_ok)
            .field("grants", &self.grants)
            .field("refs_count", &self.refs.len())
            .finish()
    }
}

impl Drop for CredsDoc {
    fn drop(&mut self) {
        crate::secure_mem::zero_string(&mut self.text);
        for value in self.refs.values_mut() {
            crate::secure_mem::zero_string(value);
        }
    }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].replace("''", "'")
    } else {
        s.to_string()
    }
}

fn parse_num(s: &str) -> Option<i64> {
    s.trim().parse::<i64>().ok()
}

fn flush_entry(
    doc: &mut CredsDoc,
    section: &str,
    cur_key: &str,
    cur_kind: &str,
    cur_access: &Option<String>,
    cur_expires: Option<i64>,
) {
    if section == "records" && !cur_key.is_empty() {
        doc.grants.insert(
            cur_key.to_string(),
            StoredGrant {
                kind: cur_kind.to_string(),
                access: cur_access.clone(),
                expires: cur_expires,
            },
        );
    }
}

fn load_doc(path: &str) -> CredsDoc {
    // dsh refuses to read a credentials file that others can read, so a
    // 0644 file turns into a silent "no key"; tell the person at the terminal.
    // A pipe (tests, delegation) keeps stderr clean for the child's output.
    {
        use std::io::IsTerminal as _;
        if std::io::stderr().is_terminal()
            && crate::file_security::others_can_read(std::path::Path::new(path))
        {
            eprintln!("[rdsh] credentials file is readable by others; run chmod 600 {path}");
        }
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return CredsDoc::default(),
    };
    parse_doc_text(text)
}

/// The parser behind [load_doc], usable on an already-open file handle so the
/// permission check and the read share one descriptor (no check/open race).
fn load_doc_from_reader<R: std::io::Read>(mut reader: R) -> CredsDoc {
    let mut text = String::new();
    if reader.read_to_string(&mut text).is_err() {
        return CredsDoc::default();
    }
    parse_doc_text(text)
}

fn parse_doc_text(text: String) -> CredsDoc {
    let mut doc = CredsDoc::default();
    // Parse borrowed lines instead of allocating a String per line.
    let mut section = "";
    let mut cur_key = String::new();
    let mut cur_kind = String::new();
    let mut cur_access: Option<String> = None;
    let mut cur_expires: Option<i64> = None;
    let mut in_payload = false;
    for line in text.lines() {
        let ind = indent_of(line);
        let t: &str = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if ind == 0 {
            flush_entry(
                &mut doc,
                section,
                &cur_key,
                &cur_kind,
                &cur_access,
                cur_expires,
            );
            cur_key.clear();
            in_payload = false;
            if t == "version: 1" {
                doc.version_ok = true;
            }
            if t == "records:" || t == "refs:" {
                section = if t == "records:" { "records" } else { "refs" };
            } else {
                section = "";
            }
            continue;
        }
        if section == "records" && ind == 2 && t.ends_with(':') {
            flush_entry(
                &mut doc,
                section,
                &cur_key,
                &cur_kind,
                &cur_access,
                cur_expires,
            );
            cur_key = t[..t.len() - 1].to_string();
            cur_kind.clear();
            cur_access = None;
            cur_expires = None;
            in_payload = false;
        } else if section == "refs" && ind == 2 {
            if let Some(i) = t.find(':') {
                let name = t[..i].trim().to_string();
                let val = unquote(&t[i + 1..]);
                if !name.is_empty() {
                    doc.refs.insert(name, val);
                }
            }
        } else if section == "records" && ind == 4 && !cur_key.is_empty() {
            if let Some(rest) = t.strip_prefix("kind:") {
                cur_kind = rest.trim().to_string();
                in_payload = false;
            } else {
                in_payload = t == "payload:";
            }
        } else if section == "records" && ind >= 6 && in_payload && !cur_key.is_empty() {
            if let Some(rest) = t.strip_prefix("access:") {
                cur_access = Some(unquote(rest));
            } else if let Some(rest) = t.strip_prefix("expires:") {
                cur_expires = parse_num(rest);
            }
        }
    }
    flush_entry(
        &mut doc,
        section,
        &cur_key,
        &cur_kind,
        &cur_access,
        cur_expires,
    );
    doc.text = text;
    if doc.text.trim().is_empty() {
        doc.version_ok = true;
    }
    doc
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn safe_scalar(s: &str, locale: crate::locale::Locale) -> anyhow::Result<()> {
    if s.chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        anyhow::bail!(crate::locale::pick(
            locale,
            "credential value contains a line or control character",
            "凭据值包含换行或控制字符",
            "認証情報の値に改行または制御文字が含まれています",
        ));
    }
    Ok(())
}

fn ensure_writable_doc(doc: &CredsDoc, locale: crate::locale::Locale) -> anyhow::Result<()> {
    if doc.text.is_empty() {
        return Ok(());
    }
    anyhow::ensure!(
        doc.version_ok,
        crate::locale::pick(
            locale,
            "unsupported credential store layout; no credentials were copied",
            "凭据存储格式不受支持；未复制凭据",
            "認証情報ストアの形式は未対応です。認証情報はコピーされていません"
        )
    );
    // The line editor must not append a second YAML key to a flow-style,
    // duplicated, or inline record. Leave unfamiliar layouts untouched.
    let mut sections = std::collections::HashSet::new();
    let mut entries = std::collections::HashSet::new();
    let mut section = "";
    for line in doc
        .text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
    {
        if indent_of(line) == 0 {
            section = "";
            for name in ["records", "refs"] {
                if line.starts_with(&format!("{name}:")) {
                    anyhow::ensure!(
                        line == format!("{name}:") && sections.insert(name),
                        crate::locale::pick(
                            locale,
                            "ambiguous credential store layout; no credentials were copied",
                            "凭据存储格式不明确；未复制凭据",
                            "認証情報ストアの形式が曖昧です。認証情報はコピーされていません"
                        )
                    );
                    section = name;
                }
            }
        } else if !section.is_empty() && indent_of(line) == 2 {
            let (key, value) = line.trim().split_once(':').ok_or_else(|| {
                anyhow::anyhow!(crate::locale::pick(
                    locale,
                    "unsupported credential entry; no credentials were copied",
                    "凭据条目不受支持；未复制凭据",
                    "認証情報エントリは未対応です。認証情報はコピーされていません"
                ))
            })?;
            anyhow::ensure!(
                entries.insert((section, key)) && (section != "records" || value.is_empty()),
                crate::locale::pick(
                    locale,
                    "ambiguous credential entry; no credentials were copied",
                    "凭据条目不明确；未复制凭据",
                    "認証情報エントリが曖昧です。認証情報はコピーされていません"
                )
            );
        }
    }
    Ok(())
}

fn grant_block(key: &str, g: &OauthGrant) -> Vec<String> {
    let mut b = vec![
        format!("  {key}:"),
        "    kind: grant".to_string(),
        "    payload:".to_string(),
        format!("      access: {}", quote(&g.access)),
        format!("      refresh: {}", quote(&g.refresh)),
    ];
    if let Some(e) = g.expires {
        b.push(format!("      expires: {e}"));
    }
    if let Some(a) = &g.account_id {
        if !a.is_empty() {
            b.push(format!("      accountId: {}", quote(a)));
        }
    }
    b.push("      type: oauth".to_string());
    b
}

/// Replace-or-insert one 2-space entry inside a top-level section.
fn splice_entry(text: &str, section: &str, key: &str, block: &[String]) -> Option<String> {
    // Keep original line endings and all bytes outside the changed entry.
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let bare = |line: &str| line.trim_end_matches(['\r', '\n']).to_string();
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let replacement: Vec<String> = block.iter().map(|l| format!("{l}{newline}")).collect();
    let sec_line = lines.iter().position(|l| bare(l) == format!("{section}:"));
    let sec_line = match sec_line {
        Some(i) => i,
        None => {
            if section != "records" && section != "refs" {
                return None;
            }
            if let Some(last) = lines.last_mut() {
                if !last.ends_with('\n') {
                    last.push_str(newline);
                }
            }
            lines.push(format!("{section}:{newline}"));
            lines.len() - 1
        }
    };
    let is_target = |line: &String| -> bool {
        if indent_of(line) != 2 {
            return false;
        }
        let t = line.trim();
        if t.is_empty() {
            return false;
        }
        if t.starts_with(35 as char) {
            return false;
        }
        match t.find(58 as char) {
            Some(i) => t[..i].trim() == key,
            None => false,
        }
    };
    let mut sec_end = lines.len();
    let mut k = sec_line + 1;
    while k < lines.len() {
        let l = &lines[k];
        if indent_of(l) == 0 && !l.trim().is_empty() {
            sec_end = k;
            break;
        }
        k += 1;
    }
    let mut hits: Vec<usize> = Vec::new();
    let mut j = sec_line + 1;
    while j < sec_end {
        if is_target(&lines[j]) {
            hits.push(j);
        }
        j += 1;
    }
    if !hits.is_empty() {
        let first = hits[0];
        let mut r = hits.len();
        while r > 0 {
            r -= 1;
            let pos = hits[r];
            let mut end = pos + 1;
            while end < lines.len() {
                let l = &lines[end];
                if l.trim().is_empty() {
                    end += 1;
                    continue;
                }
                if indent_of(l) <= 2 {
                    break;
                }
                end += 1;
            }
            lines.drain(pos..end);
        }
        let at = first.min(lines.len());
        lines.splice(at..at, replacement);
    } else {
        let mut ins = sec_line + 1;
        while ins < lines.len() {
            let l = &lines[ins];
            if !l.trim().is_empty() && indent_of(l) == 0 {
                break;
            }
            ins += 1;
        }
        if ins > 0 && !lines[ins - 1].ends_with('\n') {
            lines[ins - 1].push_str(newline);
        }
        lines.splice(ins..ins, replacement);
    }
    Some(lines.concat())
}

pub(crate) fn write_creds(path: &str, text: &str) -> anyhow::Result<()> {
    use std::io::Write;
    if let Some(parent) = std::path::Path::new(path).parent() {
        crate::file_security::ensure_private_dir(parent)?;
    }
    let tmp = format!("{path}.tmp.{}", crate::local_http::random_token()?);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Set the mode on the new inode before it becomes visible at `path`.
        options.mode(0o600);
    }
    let result = (|| -> anyhow::Result<()> {
        let mut file = options.open(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        // Windows has no Unix mode bits: strip inherited ACLs so only the
        // current user keeps access. This must happen BEFORE the rename makes
        // the file visible at `path` (the ACL travels with the rename), and a
        // failure must fail the whole write instead of leaving a readable
        // credentials file behind.
        #[cfg(target_os = "windows")]
        lockdown_creds_file(&tmp)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Windows-only: confine a credentials file to the current user via icacls.
/// No shell is involved (argv only). Returns Err when whoami/icacls is
/// missing or refuses; write_creds fails closed in that case.
#[cfg(target_os = "windows")]
fn lockdown_creds_file(path: &str) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system_root = std::env::var_os("SystemRoot")
        .ok_or_else(|| anyhow::anyhow!("SystemRoot unavailable; cannot lock down credentials"))?;
    let system32 = std::path::PathBuf::from(system_root).join("System32");
    let who = std::process::Command::new(system32.join("whoami.exe"))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| anyhow::anyhow!("whoami unavailable: {e}"))?;
    if !who.status.success() {
        anyhow::bail!("whoami failed");
    }
    let user = String::from_utf8_lossy(&who.stdout).trim().to_string();
    if user.is_empty() || user.len() > 256 {
        anyhow::bail!("unexpected whoami output");
    }
    let output = std::process::Command::new(system32.join("icacls.exe"))
        .arg(path)
        .arg("/inheritance:r")
        .arg("/grant:r")
        .arg(format!("{user}:F"))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| anyhow::anyhow!("icacls unavailable: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        anyhow::bail!("icacls exited {}", output.status)
    }
}

// --- decisions ----------------------------------------------------------------

#[derive(Debug)]
enum DecisionReason {
    OtherKind(String),
    Missing,
    Matches,
    Refresh,
    Newer,
}

#[derive(Debug)]
struct Decision {
    provider: String,
    from: String,
    action: &'static str,
    detail: String,
    reason: DecisionReason,
    grant: Option<OauthGrant>,
}

fn decisions_for(grants: &[OauthGrant], doc: &CredsDoc, creds_mtime: u64) -> Vec<Decision> {
    let mut best: HashMap<String, OauthGrant> = HashMap::new();
    for g in grants {
        match best.get(&g.provider) {
            Some(cur) if g.expires.unwrap_or(0) > cur.expires.unwrap_or(0) => {
                best.insert(g.provider.clone(), g.clone());
            }
            Some(_) => {}
            None => {
                best.insert(g.provider.clone(), g.clone());
            }
        }
    }
    let mut providers: Vec<String> = best.keys().cloned().collect();
    providers.sort();
    let mut decisions = Vec::new();
    for p in providers {
        let g = best.remove(&p).unwrap();
        let key = format!("{RECORD_SCOPE}/{p}");
        match doc.grants.get(&key) {
            Some(stored) if stored.kind != "grant" => decisions.push(Decision {
                provider: p,
                from: g.from.clone(),
                action: "ok",
                detail: format!("record {key} is {}, left alone", stored.kind),
                reason: DecisionReason::OtherKind(stored.kind.clone()),
                grant: None,
            }),
            None => decisions.push(Decision {
                provider: p,
                from: g.from.clone(),
                action: "import",
                detail: format!("no record {key}: would import from {}", g.from),
                reason: DecisionReason::Missing,
                grant: Some(g),
            }),
            Some(stored) if stored.access.as_deref() == Some(g.access.as_str()) => {
                decisions.push(Decision {
                    provider: p,
                    from: g.from.clone(),
                    action: "ok",
                    detail: format!("record {key} already matches {}", g.from),
                    reason: DecisionReason::Matches,
                    grant: None,
                });
            }
            Some(stored) if fresher_than(&g, stored, creds_mtime) => {
                decisions.push(Decision {
                    provider: p,
                    from: g.from.clone(),
                    action: "refresh",
                    detail: format!("record {key} is older: would refresh from {}", g.from),
                    reason: DecisionReason::Refresh,
                    grant: Some(g),
                });
            }
            Some(_) => decisions.push(Decision {
                provider: p,
                from: g.from.clone(),
                action: "ok",
                detail: format!("record {key} kept: dsh-side token is newer than {}", g.from),
                reason: DecisionReason::Newer,
                grant: None,
            }),
        }
    }
    decisions
}

fn decision_text(decision: &Decision, locale: crate::locale::Locale) -> String {
    use crate::locale::Locale;
    let key = format!("{RECORD_SCOPE}/{}", decision.provider);
    let source = &decision.from;
    match (&decision.reason, locale) {
        (_, Locale::English) => decision.detail.clone(),
        (DecisionReason::OtherKind(kind), Locale::Chinese) => {
            format!("记录 {key} 的类型是 {kind}；保持不变")
        }
        (DecisionReason::OtherKind(kind), Locale::Japanese) => {
            format!("レコード {key} は {kind} です。変更しません")
        }
        (DecisionReason::Missing, Locale::Chinese) => format!("没有记录 {key}：可从 {source} 导入"),
        (DecisionReason::Missing, Locale::Japanese) => {
            format!("レコード {key} がありません：{source} からインポートできます")
        }
        (DecisionReason::Matches, Locale::Chinese) => format!("记录 {key} 已与 {source} 一致"),
        (DecisionReason::Matches, Locale::Japanese) => {
            format!("レコード {key} は {source} と一致しています")
        }
        (DecisionReason::Refresh, Locale::Chinese) => {
            format!("记录 {key} 较旧：可从 {source} 更新")
        }
        (DecisionReason::Refresh, Locale::Japanese) => {
            format!("レコード {key} が古いため {source} から更新できます")
        }
        (DecisionReason::Newer, Locale::Chinese) => {
            format!("保留记录 {key}：dsh 的令牌比 {source} 更新")
        }
        (DecisionReason::Newer, Locale::Japanese) => {
            format!("レコード {key} を維持します：dsh 側のトークンが {source} より新しいためです")
        }
    }
}

fn fresher_than(source: &OauthGrant, stored: &StoredGrant, creds_mtime: u64) -> bool {
    if stored.access.as_deref() == Some(source.access.as_str()) {
        return false;
    }
    match (source.expires, stored.expires) {
        (Some(s), Some(t)) => s > t,
        _ => source.src_mtime_ms > creds_mtime && creds_mtime > 0,
    }
}

/// A command-local snapshot; external login stores are scanned once.
struct Scan {
    grants: Vec<OauthGrant>,
    keys: Vec<ApiKey>,
    notes: Vec<String>,
    doc: CredsDoc,
    decisions: Vec<Decision>,
    path: String,
}

fn scan() -> Scan {
    scan_selected(None, None, None)
}

fn filter_external_credentials(
    grants: &mut Vec<OauthGrant>,
    keys: &mut Vec<ApiKey>,
    provider: Option<&str>,
    source: Option<&str>,
    key_ref: Option<&str>,
) {
    if provider.is_none() && source.is_none() && key_ref.is_none() {
        return;
    }

    // `--source` by itself selects both kinds of external login. Provider and
    // ref selectors keep their existing type-specific behavior.
    let include_grants = provider.is_some() || (source.is_some() && key_ref.is_none());
    let include_keys = key_ref.is_some() || (source.is_some() && provider.is_none());
    grants.retain(|g| {
        include_grants
            && provider.is_none_or(|v| v == g.provider)
            && source.is_none_or(|v| v == g.from)
    });
    keys.retain(|k| {
        include_keys && key_ref.is_none_or(|v| v == k.name) && source.is_none_or(|v| v == k.from)
    });
}

fn scan_selected(provider: Option<&str>, source: Option<&str>, key_ref: Option<&str>) -> Scan {
    let mut grants: Vec<OauthGrant> = Vec::new();
    let mut keys: Vec<ApiKey> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    scan_codex(&mut grants, &mut keys);
    scan_opencode(&mut grants, &mut notes);
    // Environment credentials are references only; importing one requires an
    // explicit selector just like a key found in a source CLI store.
    for name in KNOWN_ENV_KEYS {
        if let Ok(value) = std::env::var(name) {
            if !value.trim().is_empty() {
                keys.push(ApiKey {
                    name: name.to_string(),
                    value,
                    from: "env".to_string(),
                    source_path: format!("environment:{name}"),
                });
            }
        }
    }
    filter_external_credentials(&mut grants, &mut keys, provider, source, key_ref);
    let path = creds_path();
    let doc = load_doc(&path);
    let creds_mtime = mtime_ms(&path);

    let decisions = decisions_for(&grants, &doc, creds_mtime);
    Scan {
        grants,
        keys,
        notes,
        doc,
        decisions,
        path,
    }
}

fn autosync_enabled() -> bool {
    std::env::var("RDSH_AUTH_AUTOSYNC").as_deref() != Ok("0")
}

/// Apply only previously selected sharing, then optionally print first-run guidance.
/// With no selected sources, the sync path does not scan external login stores.
/// Best-effort mirror before delegating to dsh (boot/dump/plugin/raw).
/// Never fails: a broken store must not break launching. When `banner` is
/// set, a no-connection state also prints the first-run guidance once.
/// Fast path: banner decision needs only env + credentials doc (same result
/// as setup_needed_in), so external codex/opencode scans are skipped here.
/// Same stderr bytes out, 3 file reads + parses saved per boot.
pub fn pre_boot(banner: bool, locale: crate::locale::Locale) {
    auto_sync(locale);
    if !banner {
        return;
    }
    let doc = load_doc(&creds_path());
    if general_connection(&doc) {
        return;
    }
    // Rare: only a provider route key exists; let the profiles decide.
    if route_key_present(&doc) && !setup_needed_in(&scan()) {
        return;
    }
    first_boot_banner(locale);
}

/// Best-effort mirror before delegating to dsh (boot/dump/plugin/raw).
/// Never imports without a valid selection. A broken store does not block launch.
pub fn auto_sync(locale: crate::locale::Locale) {
    if !autosync_enabled() {
        return;
    }
    let root = crate::inspect::dsh_home();
    let result = (|| -> anyhow::Result<()> {
        // With no consent there is no need to create a directory or a lock.
        if SharingPolicy::load(&root)?.selected.is_empty() {
            return Ok(());
        }
        let _lock = SharingLock::acquire(&root)?;
        // Reload under the same lock used by unselect, preventing stale consent.
        let policy = SharingPolicy::load(&root)?;
        apply_imports(&policy, true, locale)?;
        Ok(())
    })();
    if let Err(e) = result {
        let diagnostic = e.to_string();
        let e = crate::locale::diagnostic(locale, &diagnostic);
        eprintln!(
            "{}",
            localized_format!(
                locale,
                "[rdsh auth] sync skipped: {e}",
                "[rdsh auth] 同步已跳过：{e}",
                "[rdsh auth] 同期をスキップしました: {e}"
            )
        );
    }
}

fn api_key_action(key: &ApiKey, doc: &CredsDoc) -> &'static str {
    match doc.refs.get(&key.name) {
        Some(value) if value == &key.value => "ok",
        Some(_) => "refresh",
        None => "import",
    }
}

/// Collapse identical selected values for one ref and reject ambiguous updates.
fn selected_api_keys<'a>(
    scan: &'a Scan,
    policy: &SharingPolicy,
) -> anyhow::Result<Vec<&'a ApiKey>> {
    let mut selected: Vec<&ApiKey> = Vec::new();
    for key in scan
        .keys
        .iter()
        .filter(|key| policy.allows(&key.from, &key.name))
    {
        if let Some(existing) = selected
            .iter()
            .copied()
            .find(|existing| existing.name.as_str() == key.name.as_str())
        {
            if existing.value.as_str() != key.value.as_str() {
                anyhow::bail!("conflicting selected sources provide different values for the same credential ref; no credentials were copied");
            }
        } else {
            selected.push(key);
        }
    }
    Ok(selected)
}

/// Import only entries whose source and credential were explicitly selected.
fn apply_imports(
    policy: &SharingPolicy,
    quiet: bool,
    locale: crate::locale::Locale,
) -> anyhow::Result<Vec<String>> {
    let scan = scan();
    apply_imports_from_scan(policy, &scan, quiet, locale)
}

/// Caller holds SharingLock; this lock serializes credential writes with DSH.
fn apply_imports_from_scan(
    policy: &SharingPolicy,
    scan: &Scan,
    quiet: bool,
    locale: crate::locale::Locale,
) -> anyhow::Result<Vec<String>> {
    let path = &scan.path;
    let _credential_lock =
        crate::file_lock::CredentialFileLock::exclusive_for(std::path::Path::new(path), locale)?;
    match std::fs::read_to_string(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => anyhow::bail!("credential store is unreadable; no credentials were copied"),
    }
    let doc = load_doc(path);
    if !doc.text.is_empty() && !doc.version_ok {
        if !quiet {
            eprintln!("{}", localized_format!(locale, "[rdsh auth] refuse: {path} uses the pre-release flat layout; add `version: 1` first", "[rdsh auth] 已拒绝：{path} 使用预发布扁平布局；请先添加 `version: 1`", "[rdsh auth] 拒否: {path} はプレリリースのフラット形式です。先に `version: 1` を追加してください"));
        }
        return Ok(Vec::new());
    }
    ensure_writable_doc(&doc, locale)?;
    // Validate all selected ref values before mutating OAuth records or key refs.
    // Multiple selected sources may expose the same destination ref.
    let selected_keys = selected_api_keys(scan, policy)?;
    let selected: Vec<_> = scan
        .grants
        .iter()
        .filter(|grant| policy.allows(&grant.from, &grant.provider))
        .cloned()
        .collect();
    let decisions = decisions_for(&selected, &doc, mtime_ms(path));
    let mut text = if doc.text.is_empty() {
        "version: 1\n".to_string()
    } else {
        doc.text.clone()
    };
    let mut done = Vec::new();
    for decision in decisions.iter().filter(|decision| decision.action != "ok") {
        if let Some(grant) = &decision.grant {
            safe_scalar(&grant.access, locale)?;
            safe_scalar(&grant.refresh, locale)?;
            if let Some(account) = &grant.account_id {
                safe_scalar(account, locale)?;
            }
            let key = format!("{RECORD_SCOPE}/{}", decision.provider);
            match splice_entry(&text, "records", &key, &grant_block(&key, grant)) {
                Some(updated) => {
                    text = updated;
                    done.push(localized_format!(
                        locale,
                        "{} {} from {}",
                        "{} {}，来源 {}",
                        "{} {} ソース {}",
                        crate::locale::diagnostic(locale, decision.action),
                        key,
                        grant.from
                    ));
                }
                None => {
                    if !quiet {
                        eprintln!(
                            "{}",
                            localized_format!(
                                locale,
                                "[rdsh auth] skip {}: section error",
                                "[rdsh auth] 跳过 {}：区段错误",
                                "[rdsh auth] {} をスキップ: セクションエラー",
                                key
                            )
                        );
                    }
                }
            }
        }
    }
    for key in selected_keys {
        let action = api_key_action(key, &doc);
        if action == "ok" {
            continue;
        }
        safe_scalar(&key.value, locale)?;
        let block = vec![format!("  {}: {}", key.name, quote(&key.value))];
        match splice_entry(&text, "refs", &key.name, &block) {
            Some(updated) => {
                text = updated;
                done.push(localized_format!(
                    locale,
                    "{} ref {} from {}",
                    "{} 引用 {}，来源 {}",
                    "{} 参照 {} ソース {}",
                    crate::locale::diagnostic(locale, action),
                    key.name,
                    key.from
                ));
            }
            None => {
                if !quiet {
                    eprintln!(
                        "{}",
                        localized_format!(
                            locale,
                            "[rdsh auth] skip credential ref: section error",
                            "[rdsh auth] 跳过凭据引用：区段错误",
                            "[rdsh auth] 認証情報参照をスキップ: セクションエラー"
                        )
                    );
                }
            }
        }
    }
    if done.is_empty() {
        return Ok(done);
    }
    write_creds(path, &text)?;
    for item in &done {
        eprintln!("[rdsh auth] {item} -> {path}");
    }
    Ok(done)
}

fn sharing_document(
    policy: &SharingPolicy,
    grants: &[OauthGrant],
    keys: &[ApiKey],
    doc: &CredsDoc,
    path: &str,
) -> serde_json::Value {
    let mut inventory = Vec::new();
    for grant in grants {
        let selected = policy.allows(&grant.from, &grant.provider);
        let decision = decisions_for(std::slice::from_ref(grant), doc, mtime_ms(path));
        let action = if selected {
            decision[0].action
        } else {
            "not_selected"
        };
        inventory.push(serde_json::json!({
            "selector": format!("{}:{}", grant.from, grant.provider),
            "provider": grant.provider,
            "from": grant.from,
            "kind": "oauth",
            "source": grant.source_path,
            "destination": path,
            "entry": format!("{RECORD_SCOPE}/{}", grant.provider),
            "persistent": true,
            "selected": selected,
            "action": action,
            "detail": if selected { &decision[0].detail } else { "sharing has not been selected" },
            "authentication": "not_verified",
        }));
    }
    for key in keys {
        let selected = policy.allows(&key.from, &key.name);
        let action = if selected {
            api_key_action(key, doc)
        } else {
            "not_selected"
        };
        inventory.push(serde_json::json!({
            "selector": format!("{}:{}", key.from, key.name),
            "provider": key.name,
            "from": key.from,
            "kind": "api_key",
            "source": key.source_path,
            "destination": path,
            "entry": format!("refs/{}", key.name),
            "persistent": true,
            "selected": selected,
            "action": action,
            "authentication": "not_verified",
        }));
    }
    let env_references: Vec<_> = keys
        .iter()
        .filter(|k| k.from == "env")
        .map(|k| serde_json::json!({
            "name": k.name,
            "source": k.source_path,
            "destination": "DSH child process environment",
            "persistent": false,
            "writes": [],
            "scope": "DSH and its child processes inherit the launching environment",
            "stop": "Stop the running DSH process and unset this variable before the next launch",
            "revoke": "Revoke or rotate the key at its provider",
            "authentication": "not_verified",
        }))
        .collect();
    serde_json::json!({
        "version": 1,
        "target_cli": "dsh",
        "policy": crate::auth_sharing::policy_path(&crate::inspect::dsh_home()),
        "selected": policy.selected,
        "autosync_enabled": autosync_enabled() && !policy.selected.is_empty(),
        "inventory": inventory,
        "environment_references": env_references,
        "persistent_destination": path,
        "scope": "Imported entries are available to every DSH profile using this DSH_HOME",
        "stop": "rdsh auth --unselect SOURCE:CREDENTIAL prevents all future rdsh imports of that selection",
        "remove_copy": "Unselect retains existing DSH copies. Stop DSH, then remove the named record/ref from the credential store to stop using the copy",
        "revoke": "Unselect does not revoke provider credentials. Revoke the OAuth grant or rotate the API key at its provider; source CLI logins may also stop working",
        "migration": "Existing DSH credentials are retained. A missing selection policy selects nothing; RDSH_AUTH_AUTOSYNC=1 is not consent",
    })
}

fn one_time_selection(args: &AuthArgs) -> anyhow::Result<Option<SharingPolicy>> {
    if args.provider.is_none() && args.source.is_none() && args.key_ref.is_none() {
        return Ok(None);
    }
    anyhow::ensure!(
        args.provider.is_some() || args.key_ref.is_some(),
        "credential import requires --provider <id> or --ref <name>"
    );
    anyhow::ensure!(
        args.select.is_empty() && args.unselect.is_empty(),
        "one-time import filters cannot be combined with persistent --select/--unselect"
    );
    if let Some(source) = args.source.as_deref() {
        anyhow::ensure!(
            matches!(source, "codex" | "opencode" | "env"),
            "unknown credential source"
        );
    }
    let inventory = scan_selected(
        args.provider.as_deref(),
        args.source.as_deref(),
        args.key_ref.as_deref(),
    );
    let mut policy = SharingPolicy::default();
    policy.selected.extend(
        inventory
            .grants
            .iter()
            .map(|grant| format!("{}:{}", grant.from, grant.provider)),
    );
    policy.selected.extend(
        inventory
            .keys
            .iter()
            .map(|key| format!("{}:{}", key.from, key.name)),
    );
    Ok(Some(policy))
}

pub fn cmd_auth(args: AuthArgs, dry: bool, locale: crate::locale::Locale) -> anyhow::Result<()> {
    let root = crate::inspect::dsh_home();
    let mut policy = SharingPolicy::load(&root)?;
    // Validate before creating a lock or writing any file.
    policy.change(&args.select, &args.unselect)?;
    let one_time = one_time_selection(&args)?;
    let mutating = args.import || !args.select.is_empty() || !args.unselect.is_empty();
    let _lock = if mutating && !dry {
        Some(SharingLock::acquire(&root)?)
    } else {
        None
    };
    if _lock.is_some() {
        policy = SharingPolicy::load(&root)?;
        policy.change(&args.select, &args.unselect)?;
    }
    let one_time_import = one_time.is_some();
    if let Some(selection) = one_time {
        policy = selection;
    }
    anyhow::ensure!(
        !args.import || !policy.selected.is_empty(),
        "no credential sharing selected; credential import requires --provider <id>, --ref <name>, or --select SOURCE:CREDENTIAL with an available source"
    );
    let path = creds_path();
    if mutating {
        eprintln!("{}", localized_format!(locale, "[rdsh auth] {}selection: {}; persistent destination: {path}; scope: all DSH profiles in this DSH_HOME", "[rdsh auth] {}选择：{}；持久保存位置：{path}；范围：此 DSH_HOME 的所有 DSH 配置文件", "[rdsh auth] {}選択: {}; 永続保存先: {path}; 対象: このDSH_HOMEの全DSHプロファイル",
            if dry { crate::locale::pick(locale, "preview ", "预览 ", "プレビュー ") } else { "" },
            policy.selected.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
        if one_time_import {
            eprintln!("{}", localized_format!(locale, "[rdsh auth] one-time selection is not saved; future credential copies remain governed by the existing sharing policy", "[rdsh auth] 一次性选择不会保存；今后的凭据复制仍由现有共享策略管理", "[rdsh auth] 1回限りの選択は保存されません。今後の認証情報コピーには既存の共有ポリシーが適用されます"));
        }
        eprintln!("{}", localized_format!(locale, "[rdsh auth] unselect stops future imports and retains existing copies; stop DSH and remove its record/ref to stop using a copy; provider revocation is separate", "[rdsh auth] 取消选择会停止将来导入并保留现有副本；要停止使用副本，请停止 DSH 并删除对应 record/ref；提供方撤销需单独进行", "[rdsh auth] 選択解除は今後のインポートを停止し既存コピーを保持します。利用を止めるにはDSHを停止し該当record/refを削除してください。発行元での失効は別途必要です"));
    }
    if !dry && (!args.select.is_empty() || !args.unselect.is_empty()) {
        policy.save(&root)?;
    }
    let wrote = if args.import && !dry {
        apply_imports(
            &policy,
            args.json,
            if args.json {
                crate::locale::Locale::English
            } else {
                locale
            },
        )?
    } else {
        Vec::new()
    };
    let Scan {
        grants,
        keys,
        notes,
        doc,
        decisions: _decisions,
        path: _,
    } = scan_selected(
        args.provider.as_deref(),
        args.source.as_deref(),
        args.key_ref.as_deref(),
    );
    let persistent_policy = SharingPolicy::load(&root)?;
    let display_policy = if one_time_import {
        &persistent_policy
    } else {
        &policy
    };
    let mut sharing = sharing_document(display_policy, &grants, &keys, &doc, &path);
    sharing["one_time_import"] = serde_json::json!(one_time_import);
    if one_time_import {
        sharing["one_time_selection"] = serde_json::json!(policy.selected);
    }
    if args.json {
        let inventory = sharing["inventory"].as_array().unwrap();
        println!(
            "{}",
            serde_json::json!({
                "credentials": path,
                "sources": inventory.iter().map(|i| serde_json::json!({"name": i["from"], "path": i["source"]})).collect::<Vec<_>>(),
                "records": inventory.iter().filter(|i| i["kind"] == "oauth").collect::<Vec<_>>(),
                "refs_known": keys.iter().map(|k| &k.name).collect::<Vec<_>>(),
                "notes": notes,
                "wrote": wrote,
                "dry_run": dry,
                "sharing": sharing,
            })
        );
        return Ok(());
    }
    println!("[rdsh auth] persistent credentials: {path}");
    note_env_dsh_home();
    println!(
        "{}",
        localized_format!(
            locale,
            "[rdsh auth] persistent credentials: {path}",
            "[rdsh auth] 持久凭据：{path}",
            "[rdsh auth] 永続保存する認証情報: {path}"
        )
    );
    println!(
        "{}",
        localized_format!(
            locale,
            "[rdsh auth] sharing policy: {}",
            "[rdsh auth] 共享策略：{}",
            "[rdsh auth] 共有ポリシー: {}",
            crate::auth_sharing::policy_path(&root).display()
        )
    );
    println!(
        "[rdsh auth] {}",
        crate::locale::diagnostic(locale, sharing["scope"].as_str().unwrap())
    );
    for item in sharing["inventory"].as_array().unwrap() {
        println!(
            "{}",
            localized_format!(
                locale,
                "[rdsh auth] {}: {} from {} -> {} ({})",
                "[rdsh auth] {}：{}，来源 {} -> {}（{}）",
                "[rdsh auth] {}: {} ソース {} -> {} ({})",
                item["selector"].as_str().unwrap(),
                crate::locale::diagnostic(locale, item["kind"].as_str().unwrap()),
                item["source"].as_str().unwrap(),
                item["entry"].as_str().unwrap(),
                crate::locale::diagnostic(locale, item["action"].as_str().unwrap())
            )
        );
        if let Some(detail) = item["detail"].as_str() {
            let human_detail = if item["selected"] == true {
                grants
                    .iter()
                    .find(|grant| {
                        Some(grant.provider.as_str()) == item["provider"].as_str()
                            && Some(grant.from.as_str()) == item["from"].as_str()
                    })
                    .map(|grant| {
                        let decisions =
                            decisions_for(std::slice::from_ref(grant), &doc, mtime_ms(&path));
                        decision_text(&decisions[0], locale)
                    })
            } else {
                None
            };
            println!(
                "[rdsh auth] {}",
                human_detail
                    .as_deref()
                    .unwrap_or_else(|| crate::locale::diagnostic(locale, detail))
            );
        }
    }
    for reference in sharing["environment_references"].as_array().unwrap() {
        println!("{}", localized_format!(locale, "[rdsh auth] {}: inherited environment reference, no file write; stop DSH and unset it to stop sharing", "[rdsh auth] {}：继承的环境变量引用，未写入文件；停止 DSH 并取消此变量可停止共享", "[rdsh auth] {}: 継承した環境変数の参照（ファイル保存なし）。共有を止めるにはDSHを停止し変数を解除してください",
            reference["name"].as_str().unwrap()
        ));
    }
    for need in provider_needs_in(&grants, &doc) {
        let mark = match need.state {
            "ok" => "credential ok",
            "importable" => "credential importable: run `rdsh auth --import --provider <id>`",
            _ => "credential missing: run `rdsh setup`",
        };
        println!("{}", localized_format!(locale, "[rdsh auth] dsh default: {} {}/{} ({}, {}; presence only, authentication not verified)", "[rdsh auth] dsh 默认：{} {}/{}（{}，{}；仅确认存在，未验证身份）", "[rdsh auth] dshの既定値: {} {}/{} ({}, {}; 存在のみ確認、認証の成功は未確認)",
            need.profile, need.provider, need.model, need.via, crate::locale::diagnostic(locale, mark)
        ));
    }
    for note in notes {
        let note = crate::locale::diagnostic(locale, &note);
        println!(
            "{}",
            localized_format!(
                locale,
                "[rdsh auth] note: {note}",
                "[rdsh auth] 提示：{note}",
                "[rdsh auth] 注記: {note}"
            )
        );
    }
    if policy.selected.is_empty() {
        println!(
            "{}",
            localized_format!(
                locale,
                "[rdsh auth] no sharing selected; existing DSH credentials are retained",
                "[rdsh auth] 未选择共享；现有 DSH 凭据已保留",
                "[rdsh auth] 共有は未選択です。既存のDSH認証情報は保持されます"
            )
        );
    } else if wrote.is_empty() && args.import {
        println!(
            "{}",
            localized_format!(
                locale,
                "[rdsh auth] nothing to write",
                "[rdsh auth] 没有要写入的内容",
                "[rdsh auth] 書き込む内容はありません"
            )
        );
    }
    let inventory = sharing["inventory"].as_array().unwrap();
    if inventory.iter().any(|i| i["selected"] == true)
        && inventory
            .iter()
            .filter(|i| i["selected"] == true)
            .all(|i| i["action"] == "ok")
    {
        println!(
            "{}",
            localized_format!(
                locale,
                "[rdsh auth] selected credentials already recognized",
                "[rdsh auth] 所选凭据已识别",
                "[rdsh auth] 選択した認証情報は認識済みです"
            )
        );
    }
    // A Codex grant only reaches the picker for models the profile lists: the
    // harness serves a catalog generated when it was published, so a model the
    // CLI already offers can still be missing from the profile's own list.
    if grants
        .iter()
        .any(|g| g.provider == crate::models::CODEX_PROVIDER)
    {
        println!("{}", localized_format!(locale, "[rdsh auth] hint: `rdsh models` lists Codex models a profile has not listed yet; `rdsh models sync` adds them", "[rdsh auth] 提示：`rdsh models` 会列出配置文件尚未列出的 Codex 模型；`rdsh models sync` 可以添加它们", "[rdsh auth] ヒント: `rdsh models` はプロファイルが未登録のCodexモデルを一覧します。`rdsh models sync` で追加できます"));
    }
    println!(
        "{}",
        localized_format!(
            locale,
            "[rdsh auth] preview: rdsh --dry-run auth --select SOURCE:CREDENTIAL --import",
            "[rdsh auth] 预览：rdsh --dry-run auth --select SOURCE:CREDENTIAL --import",
            "[rdsh auth] プレビュー: rdsh --dry-run auth --select SOURCE:CREDENTIAL --import"
        )
    );
    println!("{}", localized_format!(locale, "[rdsh auth] share: rdsh auth --select SOURCE:CREDENTIAL --import; selected entries then auto-sync unless RDSH_AUTH_AUTOSYNC=0", "[rdsh auth] 共享：rdsh auth --select SOURCE:CREDENTIAL --import；选定条目会自动同步，除非设置 RDSH_AUTH_AUTOSYNC=0", "[rdsh auth] 共有: rdsh auth --select SOURCE:CREDENTIAL --import; 選択したエントリは RDSH_AUTH_AUTOSYNC=0 以外で自動同期されます"));
    println!(
        "[rdsh auth] {}",
        crate::locale::diagnostic(locale, sharing["stop"].as_str().unwrap())
    );
    println!(
        "[rdsh auth] {}",
        crate::locale::diagnostic(locale, sharing["remove_copy"].as_str().unwrap())
    );
    println!(
        "[rdsh auth] {}",
        crate::locale::diagnostic(locale, sharing["revoke"].as_str().unwrap())
    );
    Ok(())
}
/// One line for `rdsh doctor` (never fails).
pub fn summary_line(locale: crate::locale::Locale) -> String {
    let policy = match SharingPolicy::load(&crate::inspect::dsh_home()) {
        Ok(p) => p,
        Err(_) => {
            return crate::locale::diagnostic(
                locale,
                "invalid sharing policy; imports disabled; authentication not verified",
            )
            .into()
        }
    };
    let Scan {
        grants: _grants,
        keys,
        notes: _notes,
        doc,
        decisions,
        path: _path,
    } = scan();
    if decisions.is_empty() && keys.is_empty() {
        return crate::locale::diagnostic(locale, "no external logins found (codex/opencode)")
            .to_string();
    }
    let mut parts: Vec<String> = decisions
        .iter()
        .map(|d| {
            format!(
                "{}={} [{}]",
                d.provider,
                crate::locale::diagnostic(locale, d.action),
                d.from
            )
        })
        .collect();
    for k in &keys {
        parts.push(format!(
            "{}={}",
            k.name,
            crate::locale::diagnostic(
                locale,
                if policy.allows(&k.from, &k.name) {
                    match api_key_action(k, &doc) {
                        "ok" => "stored",
                        "refresh" => "source-changed",
                        _ => "pending-import",
                    }
                } else if doc.refs.contains_key(&k.name) {
                    "stored"
                } else {
                    "not-selected"
                }
            )
        ));
    }
    parts.sort();
    localized_format!(
        locale,
        "{}; selected={}; authentication not verified",
        "{}；已选择={}；身份验证尚未确认",
        "{}; 選択済み={}; 認証の成功は未確認",
        parts.join(", "),
        policy.selected.len()
    )
}

// --- first-run setup ----------------------------------------------------------
//
// dsh's default route asks for a DeepSeek connection on first boot, which
// confuses newcomers (subscription OAuth via Codex/opencode needs no API key
// at all, but nothing says so). `rdsh setup` plus the first-boot banner
// below close that gap: detect, import, and otherwise show the exact next
// step instead of a bare credential prompt.

/// API-key env vars that count as "already connected".
const KNOWN_ENV_KEYS: &[&str] = &["DEEPSEEK_API_KEY", "OPENAI_API_KEY", "ANTHROPIC_API_KEY"];

/// Keys of routes that `rdsh provider add` registers. dsh does not ship these
/// routes, so the key alone is not a connection: it counts only once a
/// profile's default model resolves to a route that uses it
/// ([`provider_needs_in`] state `ok`).
const PROVIDER_ROUTE_KEYS: &[&str] = &[
    "HAI_API_KEY",
    "LOCAL_OPENAI_API_KEY",
    "SARASHINA_API_KEY",
    "COMMANDCODE_API_KEY",
];

fn env_key_set(name: &str) -> bool {
    std::env::var(name)
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

/// True when DSH has no stored credential and no known API-key env reference.
/// An unselected external OAuth login does not count as a DSH connection. This is the
/// "first boot demands a DeepSeek connection and I have no idea why" state.
pub fn setup_needed() -> bool {
    // Only the DSH store and inherited environment can make DSH ready.
    // Do not crawl unrelated external login stores a second time after import.
    let doc = load_doc(&creds_path());
    if general_connection(&doc) {
        return false;
    }
    // A provider route key (HAI, local, Sarashina) alone is not a connection:
    // it counts once a profile's default model resolves a route that uses it.
    // External stores are scanned only for this rare case.
    if route_key_present(&doc) {
        return setup_needed_in(&scan());
    }
    true
}

/// A connection that needs no route lookup: a stored grant, a stored ref or
/// env key of a well-known provider.
fn general_connection(doc: &CredsDoc) -> bool {
    !doc.grants.is_empty()
        || doc
            .refs
            .keys()
            .any(|k| !PROVIDER_ROUTE_KEYS.contains(&k.as_str()))
        || KNOWN_ENV_KEYS.iter().any(|k| env_key_set(k))
}

/// A route key (stored or exported) exists, so the profiles decide.
fn route_key_present(doc: &CredsDoc) -> bool {
    PROVIDER_ROUTE_KEYS
        .iter()
        .any(|k| doc.refs.contains_key(*k) || env_key_set(k))
}

/// External stores are only candidates for import. A connection requires a
/// credential already stored for DSH or a usable API-key environment variable.
/// A provider route key (HAI, local, Sarashina) counts only when a profile's
/// default model uses a route that resolves it, which keeps `needed` in line
/// with `defaults[].state`.
fn setup_needed_in(s: &Scan) -> bool {
    let doc = &s.doc;
    if general_connection(doc) {
        return false;
    }
    if route_key_present(doc) {
        // Only a registered default whose route declares a route key that is
        // actually present connects; an unrelated default being `ok` (say via
        // an un-imported external candidate) must not. The route-key branch
        // only reads `api_key_env`, so the scan-based `provider_needs` view is
        // equivalent to `provider_needs_in` here.
        return !provider_needs_in(&s.grants, &s.doc).iter().any(|n| {
            n.state == "ok"
                && n.api_key_env.as_deref().is_some_and(|k| {
                    PROVIDER_ROUTE_KEYS.contains(&k)
                        && (doc.refs.get(k).is_some_and(|v| !v.is_empty()) || env_key_set(k))
                })
        });
    }
    true
}

/// Short first-boot banner printed to stderr before delegation (never fails,
/// never blocks: the boot continues into dsh either way). The decision to show
/// it is made by `pre_boot` from the same scan, so the stores are not crawled
/// twice and `first_boot_banner` itself never re-checks the connection state.
pub fn first_boot_banner(locale: crate::locale::Locale) {
    match locale {
        crate::locale::Locale::Japanese => {
            eprintln!("[rdsh] モデル接続がまだありません（初回セットアップが必要です）");
            eprintln!(
                "[rdsh]   rdsh setup --web … ブラウザの画面で接続します（おすすめ・GPTサブスクならAPIキー不要）"
            );
            eprintln!(
                "[rdsh]   サブスク利用ならAPIキーは不要です。詳しくは rdsh auth / rdsh doctor"
            );
        }
        crate::locale::Locale::Chinese => {
            eprintln!("[rdsh] 尚未连接模型（需要首次设置）");
            eprintln!(
                "[rdsh]   rdsh setup --web … 在浏览器页面中连接（推荐；GPT 订阅无需 API 密钥）"
            );
            eprintln!("[rdsh]   使用订阅无需 API 密钥。另请参阅 rdsh auth / rdsh doctor");
        }
        crate::locale::Locale::English => {
            eprintln!("[rdsh] no model connection yet (first-run setup needed)");
            eprintln!("[rdsh]   rdsh setup --web … connect in your browser (recommended; GPT subscription needs no API key)");
            eprintln!("[rdsh]   subscriptions need no API key. See also rdsh auth / rdsh doctor");
        }
    }
}

fn prompt_line(prompt: &str) -> Option<String> {
    use std::io::IsTerminal as _;
    if !std::io::stdin().is_terminal() {
        return None;
    }
    eprint!("{prompt}");
    use std::io::Write as _;
    let _ = std::io::stderr().flush();
    let mut s = String::new();
    if std::io::stdin().read_line(&mut s).is_err() {
        return None;
    }
    let s = s.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Secret prompt with echo disabled (Unix TTY only). Skip when echo cannot
/// be controlled; non-Unix explicitly labels its echoed input.
/// Always restores the terminal mode before returning.
#[cfg(unix)]
fn prompt_secret(locale: crate::locale::Locale) -> Option<String> {
    use std::io::IsTerminal as _;
    use std::os::fd::AsRawFd;
    if !std::io::stdin().is_terminal() {
        return None;
    }
    let fd = std::io::stdin().as_raw_fd();
    // SAFETY: tcgetattr/tcsetattr on our own stdin fd; restored below.
    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(fd, &mut old) } != 0 {
        eprintln!("[rdsh setup] cannot hide input; skipping key paste");
        return None;
    }
    let mut new = old;
    new.c_lflag &= !libc::ECHO;
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &new) } != 0 {
        eprintln!("[rdsh setup] cannot hide input; skipping key paste");
        return None;
    }
    eprint!(
        "{}",
        crate::locale::pick(
            locale,
            "[rdsh setup] paste DEEPSEEK_API_KEY here (Enter to skip, input hidden): ",
            "[rdsh setup] 在此粘贴 DEEPSEEK_API_KEY（Enter 跳过，输入不会显示）：",
            "[rdsh setup] DEEPSEEK_API_KEY を貼り付けてください（Enter でスキップ、入力は表示されません）：",
        )
    );
    use std::io::Write as _;
    let _ = std::io::stderr().flush();
    let mut s = String::new();
    let res = std::io::stdin().read_line(&mut s);
    unsafe { libc::tcsetattr(fd, libc::TCSANOW, &old) };
    eprintln!();
    if res.is_err() {
        return None;
    }
    let s = s.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(not(unix))]
fn prompt_secret(locale: crate::locale::Locale) -> Option<String> {
    prompt_line(crate::locale::pick(locale, "[rdsh setup] paste DEEPSEEK_API_KEY here (Enter to skip, input echoed): ", "[rdsh setup] 在此粘贴 DEEPSEEK_API_KEY（Enter 跳过，输入会显示）：", "[rdsh setup] DEEPSEEK_API_KEY を貼り付けてください（Enter でスキップ、入力内容は表示されます）："))
}

fn prompt_yes(prompt: &str) -> bool {
    match prompt_line(prompt) {
        Some(s) => matches!(s.trim().to_lowercase().as_str(), "y" | "yes"),
        None => false,
    }
}

/// Names of the non-empty refs stored in `.credentials.yaml`, with their
/// values. Used by `rdsh provider` to report key presence and to authenticate
/// a model listing; callers must never print the values.
/// Whether DSH owns an OAuth grant for this provider (not an external candidate).
pub(crate) fn has_owned_provider(provider: &str) -> bool {
    load_doc(&creds_path())
        .grants
        .contains_key(&format!("llm-pi-ai/{provider}"))
}

pub(crate) fn stored_refs() -> HashMap<String, String> {
    let mut doc = load_doc(&creds_path());
    std::mem::take(&mut doc.refs)
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// True when the env var is set to a non-empty value.
pub(crate) fn env_key_present(name: &str) -> bool {
    env_key_set(name)
}

/// Store one `refs:` entry (0600, other entries untouched). Returns true
/// when the file changed.
pub(crate) fn store_ref(
    name: &str,
    value: &str,
    locale: crate::locale::Locale,
) -> anyhow::Result<bool> {
    store_ref_at(&creds_path(), name, value, locale)
}

fn store_ref_at(
    path: &str,
    name: &str,
    value: &str,
    locale: crate::locale::Locale,
) -> anyhow::Result<bool> {
    safe_scalar(value, locale)?;
    // Same bound as the web path (setup_store_key): keep pasted blobs from
    // bloating the credentials file on every entry route.
    if value.trim().len() > 512 {
        anyhow::bail!("oversized value");
    }
    let _sharing_lock = SharingLock::acquire(&crate::inspect::dsh_home())?;
    let _credential_lock =
        crate::file_lock::CredentialFileLock::exclusive_for(std::path::Path::new(path), locale)?;
    match std::fs::read_to_string(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => anyhow::bail!("credential store is unreadable; no credentials were copied"),
    }
    let doc = load_doc(path);
    ensure_writable_doc(&doc, locale)?;
    if !doc.text.is_empty() && !doc.version_ok {
        anyhow::bail!(
            "{}",
            localized_format!(
                locale,
                "refuse: {path} uses the pre-release flat layout",
                "已拒绝：{path} 使用预发布扁平布局",
                "拒否: {path} はプレリリースのフラット形式です"
            )
        );
    }
    if doc.refs.get(name).map(|v| v == value).unwrap_or(false) {
        return Ok(false);
    }
    let mut text = if doc.text.is_empty() {
        "version: 1\n".to_string()
    } else {
        doc.text.clone()
    };
    let block = vec![format!("  {}: {}", name, quote(value))];
    match splice_entry(&text, "refs", name, &block) {
        Some(t) => text = t,
        None => anyhow::bail!(
            "{}",
            localized_format!(
                locale,
                "section error writing ref {name}",
                "写入引用 {name} 时发生区段错误",
                "参照 {name} の書き込みでセクションエラー"
            )
        ),
    }
    write_creds(path, &text)?;
    eprintln!(
        "{}",
        localized_format!(
            locale,
            "[rdsh setup] stored ref {name} -> {path}",
            "[rdsh setup] 已保存引用 {name} -> {path}",
            "[rdsh setup] 参照を保存しました {name} -> {path}"
        )
    );
    Ok(true)
}

/// Provenance note for credential commands: when DSH_HOME comes from the
/// environment, the credentials path follows it — say so explicitly so a
/// redirected home is visible instead of silent.
fn note_env_dsh_home() {
    if let Ok(home) = std::env::var("DSH_HOME") {
        if !home.trim().is_empty() {
            eprintln!("[rdsh auth] DSH_HOME is set in the environment: {home}");
        }
    }
}

/// Deliberately NOT swapped for `executable::is_executable` (AT_EACCESS): this
/// asks whether installing the provider CLI would put a usable command on PATH.
/// The 0o111 test is a property of the file, so a binary that only its owner
/// may run (a setuid-root or ACL-gated helper) still counts for a login attempt,
/// while an effective-access check would reject it. Switching policies here
/// would change which login helper the wizard offers, so the mode-bit rule and
/// its own PATH split stay local.
fn which_bin(bin: &str) -> bool {
    if bin.contains('/') || bin.contains('\\') {
        return false;
    }
    std::env::var("PATH")
        .map(|p| {
            #[cfg(target_os = "windows")]
            let sep = ';';
            #[cfg(not(target_os = "windows"))]
            let sep = ':';
            p.split(sep).any(|d| {
                let d = d.trim();
                if d.is_empty() {
                    return false;
                }
                #[cfg(target_os = "windows")]
                {
                    [".exe", ".cmd", ".bat", ""]
                        .iter()
                        .any(|e| is_executable_file(&format!("{d}/{bin}{e}")))
                }
                #[cfg(not(target_os = "windows"))]
                {
                    is_executable_file(&format!("{d}/{bin}"))
                }
            })
        })
        .unwrap_or(false)
}

/// Regular file (executable bit required on Unix): metadata presence alone
/// also matches directories and planted non-executables on PATH.
fn is_executable_file(path: &str) -> bool {
    let Ok(md) = std::fs::metadata(path) else {
        return false;
    };
    if !md.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if md.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    true
}

/// Launch the provider's own login flow (`opencode auth login` prefers the
/// subscription OAuth the complaint is about; `codex login` is the fallback).
/// Returns true when a flow was started (it may still have been aborted).
fn launch_login(locale: crate::locale::Locale) -> bool {
    let tool: Option<(&str, &[&str])> = [
        ("opencode", &["auth", "login"] as &[&str]),
        ("codex", &["login"] as &[&str]),
    ]
    .into_iter()
    .find(|(bin, _)| which_bin(bin));
    let (bin, args) = match tool {
        Some(t) => t,
        None => {
            eprintln!(
                "[rdsh setup] {}",
                crate::locale::pick(
                    locale,
                    "neither codex nor opencode found on PATH; install one first",
                    "在 PATH 中找不到 codex 或 opencode；请先安装其中一个",
                    "PATH にcodexもopencodeも見つかりません。先にどちらかを導入してください"
                )
            );
            return false;
        }
    };
    eprintln!(
        "[rdsh setup] {} `{bin} {}` … {}",
        crate::locale::pick(locale, "launching", "正在启动", "起動します"),
        args.join(" "),
        crate::locale::pick(
            locale,
            "finish the login there",
            "请在该处完成登录",
            "そこでログインを完了してください"
        )
    );
    match std::process::Command::new(bin).args(args).status() {
        Ok(_) => true,
        Err(e) => {
            eprintln!(
                "[rdsh setup] {} {bin}: {e:#}",
                crate::locale::pick(
                    locale,
                    "could not launch",
                    "无法启动",
                    "起動できませんでした"
                )
            );
            false
        }
    }
}

/// Spawn the platform opener. True means the command started; a desktop opener
/// can still hand off and exit non-zero, so callers that only need to know
/// whether someone tried to open the page must not treat that as a failure.
fn open_path(path: &str, locale: crate::locale::Locale) -> anyhow::Result<bool> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(path);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(path);
        c
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path);
        c
    };
    let st = cmd.status().map_err(|e| {
        anyhow::anyhow!(
            "{}: {e}",
            crate::locale::pick(
                locale,
                "spawning opener",
                "启动打开程序",
                "オープナーの起動"
            )
        )
    })?;
    if !st.success() {
        eprintln!(
            "{} {st}",
            crate::locale::pick(
                locale,
                "opener exited",
                "打开程序已退出",
                "オープナーが終了しました"
            )
        );
    }
    Ok(true)
}

/// `--open`: reveal the settings locations in the OS file manager (the
/// "show me the settings screen" step for GUI-first users).
fn open_settings_dirs(json: bool, locale: crate::locale::Locale) {
    let mut targets = vec![crate::inspect::dsh_home()];
    if let Some(c) = config_dir() {
        targets.push(format!("{c}/opencode"));
    }
    for t in targets {
        match open_path(&t, locale) {
            Ok(_) if !json => println!(
                "[rdsh setup] {} {t}",
                crate::locale::pick(locale, "opened", "已打开", "開きました")
            ),
            Ok(_) => {}
            Err(e) => eprintln!(
                "[rdsh setup] {} {t}: {e:#}",
                crate::locale::pick(locale, "could not open", "无法打开", "開けませんでした")
            ),
        }
    }
}

/// One provider route a dsh profile boots by default, with how it
/// authenticates and whether that credential is currently visible.
#[derive(Debug, Clone)]
pub struct ProviderNeed {
    pub profile: String,
    pub provider: String,
    pub model: String,
    pub via: String,
    pub state: &'static str,
    /// `apiKeyEnv` declared on the provider block, if any.
    pub api_key_env: Option<String>,
}

/// Read every profile's `agent-default-model` entry (what the dsh GUI
/// model picker shows) and resolve whether its credential exists:
/// an OAuth record, a fresher external grant (`importable`), or the
/// provider block's `apiKeyEnv` ref/env. This is the "detect what dsh
/// will use and bring it over" half of first-run setup.
fn provider_needs_in(grants: &[OauthGrant], doc: &CredsDoc) -> Vec<ProviderNeed> {
    provider_needs_at(
        &format!("{}/profiles", crate::inspect::dsh_home()),
        grants,
        doc,
    )
}

/// `provider_needs_in` against an explicit profiles root, so tests can
/// pin the scanned directory instead of the developer's `$DSH_HOME`.
fn provider_needs_at(root: &str, grants: &[OauthGrant], doc: &CredsDoc) -> Vec<ProviderNeed> {
    let mut profiles: Vec<String> = std::fs::read_dir(root)
        .map(|e| {
            e.filter_map(|x| x.ok())
                .filter(|x| x.metadata().map(|m| m.is_dir()).unwrap_or(false))
                .map(|x| x.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    profiles.sort();
    let mut out = Vec::new();
    for p in profiles {
        let text = match std::fs::read_to_string(format!("{root}/{p}/cordis.patch.yml")) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let (provider, model) = match parse_default_model(&text) {
            Some(x) => x,
            None => continue,
        };
        let key = format!("{RECORD_SCOPE}/{provider}");
        let has_record = doc
            .grants
            .get(&key)
            .and_then(|g| g.access.clone())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        let api_key_env = parse_api_key_env(&text, &provider);
        let has_key = match &api_key_env {
            Some(n) => doc.refs.get(n).map(|v| !v.is_empty()).unwrap_or(false) || env_key_set(n),
            None => {
                let name = key_name(&provider);
                doc.refs.get(&name).map(|v| !v.is_empty()).unwrap_or(false) || env_key_set(&name)
            }
        };
        let importable = grants.iter().any(|g| g.provider == provider);
        let (via, state) = if has_record || has_key {
            (via_name(&api_key_env), "ok")
        } else if importable {
            ("oauth".to_string(), "importable")
        } else {
            (via_name(&api_key_env), "missing")
        };
        out.push(ProviderNeed {
            profile: p,
            provider,
            model,
            via,
            state,
            api_key_env,
        });
    }
    out
}

/// Ref/env name for well-known API-key routes (mirrors profile `apiKeyEnv`).
pub(crate) fn key_name(provider: &str) -> String {
    match provider {
        "openai-codex" => "OPENAI_API_KEY".to_string(),
        _ => provider.to_uppercase().replace('-', "_") + "_API_KEY",
    }
}

fn via_name(api_key_env: &Option<String>) -> String {
    match api_key_env {
        Some(n) => format!("key {n}"),
        None => "oauth".to_string(),
    }
}

fn parse_default_model(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        if l.trim() == "- id: agent-default-model" {
            let mut prov: Option<String> = None;
            let mut model = String::new();
            for l2 in lines.by_ref().take(12) {
                let t = l2.trim();
                if t.starts_with("- id:") || t == "- insert:" {
                    break;
                }
                if let Some(v) = t.strip_prefix("provider:") {
                    prov = Some(v.trim().to_string());
                }
                if let Some(v) = t.strip_prefix("model:") {
                    model = v.trim().to_string();
                }
                if prov.is_some() && !model.is_empty() {
                    break;
                }
            }
            if let Some(p) = prov {
                return Some((p, model));
            }
        }
    }
    None
}

/// `apiKeyEnv:` declared on a provider block (`<provider>:` mapping).
fn parse_api_key_env(text: &str, provider: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        if t == format!("{provider}:") {
            let base = indent_of(lines[i]);
            i += 1;
            while i < lines.len() {
                let l = lines[i];
                let ind = indent_of(l);
                let tt = l.trim();
                if !tt.is_empty() && ind <= base && (tt.ends_with(':') || tt.starts_with("- ")) {
                    break;
                }
                if ind > base {
                    if let Some(v) = tt.strip_prefix("apiKeyEnv:") {
                        let v = v.trim().to_string();
                        if !v.is_empty() {
                            return Some(v);
                        }
                    }
                }
                i += 1;
            }
            return None;
        }
        i += 1;
    }
    None
}

fn print_guide(locale: crate::locale::Locale) {
    let creds = creds_path();
    let cfg =
        opencode_config_path().unwrap_or_else(|| "<config dir>/opencode/opencode.json".to_string());
    if locale == crate::locale::Locale::Japanese {
        println!("[rdsh setup] まだ使えるモデルがありません。楽な順に3択です:");
        println!("[rdsh setup]   1) サブスクで使う（APIキー不要・おすすめ）");
        println!("[rdsh setup]      opencode auth login  … OpenAI(GPT)等を選んでOAuth接続");
        println!("[rdsh setup]      codex login          … ChatGPTプランでGPTを使う場合");
        println!("[rdsh setup]      ログイン後、rdsh auth で共有元を確認し --select SOURCE:CREDENTIAL --import で選択します");
        println!("[rdsh setup]   2) DeepSeekキーを使う（dshが最初に求める接続がこれです）");
        println!("[rdsh setup]      platform.deepseek.com で発行 → 上の入力欄に貼り付け");
        println!("[rdsh setup]      環境変数のまま使うなら保存不要。保存する場合は rdsh auth --select env:DEEPSEEK_API_KEY --import");
        println!("[rdsh setup]   3) あとで：このまま起動するとdshがDeepSeek接続を求めます");
        println!("[rdsh setup] 認証ファイル: {creds}");
        println!("[rdsh setup] opencode設定: {cfg}");
    } else if locale == crate::locale::Locale::Chinese {
        println!("[rdsh setup] 尚无可用模型。按最方便的顺序：");
        println!("[rdsh setup]   1) 使用订阅（无需 API 密钥，推荐）");
        println!("[rdsh setup]      opencode auth login  … 选择 OpenAI (GPT) 并通过 OAuth 连接");
        println!("[rdsh setup]      codex login          … 使用 ChatGPT 套餐访问 GPT");
        println!("[rdsh setup]      登录后先用 rdsh auth 预览，再通过 --select SOURCE:CREDENTIAL --import 选择共享来源");
        println!("[rdsh setup]   2) 使用 DeepSeek 密钥（dsh 的默认连接）");
        println!("[rdsh setup]      在 platform.deepseek.com 签发后粘贴到上方");
        println!("[rdsh setup]      环境变量引用无需写入文件；要保存请运行 rdsh auth --select env:DEEPSEEK_API_KEY --import");
        println!("[rdsh setup]   3) 稍后：直接启动会显示 DeepSeek 连接提示");
        println!("[rdsh setup] 凭据文件：{creds}");
        println!("[rdsh setup] opencode 设置：{cfg}");
    } else {
        println!("[rdsh setup] no usable model yet. Easiest first:");
        println!("[rdsh setup]   1) Use a subscription (no API key needed, recommended)");
        println!(
            "[rdsh setup]      opencode auth login  … pick OpenAI (GPT) and connect via OAuth"
        );
        println!("[rdsh setup]      codex login          … for ChatGPT-plan GPT access");
        println!(
            "[rdsh setup]      after login, preview rdsh auth and select the required SOURCE:CREDENTIAL with --select and --import"
        );
        println!("[rdsh setup]   2) Use a DeepSeek key (what dsh asks for by default)");
        println!("[rdsh setup]      issue one at platform.deepseek.com, then paste it above");
        println!("[rdsh setup]      environment references need no file write; to persist, use rdsh auth --select env:DEEPSEEK_API_KEY --import");
        println!("[rdsh setup]   3) Later: booting as-is leads to the DeepSeek prompt");
        println!("[rdsh setup] credentials file: {creds}");
        println!("[rdsh setup] opencode settings: {cfg}");
    }
    // Name the key a profile's default route still needs, so a Command Code or
    // HAI user sees which variable belongs in the input above. The setup UI's
    // key field accepts a profile-declared apiKeyEnv name, and
    // "rdsh provider add <preset>" stores the same name.
    for need in provider_needs_in(&[], &load_doc(&creds_path())) {
        if need.state != "missing" {
            continue;
        }
        let Some(key_env_name) = need.api_key_env.as_deref() else {
            continue;
        };
        // The environment variable *name* is printed, never its value; the name
        // is what the user has to set, so it is not sensitive.
        println!(
            "{}",
            localized_format!(
                locale,
                "[rdsh setup] profile {}: {}/{} needs the environment variable {}",
                "[rdsh setup] 配置文件 {}：{}/{} 需要设置环境变量 {}",
                "[rdsh setup] プロファイル {}: {}/{} には環境変数 {} の設定が必要です",
                need.profile,
                need.provider,
                need.model,
                key_env_name
            )
        );
    }
}

/// First-run wizard: sync selected credentials, offer individual key saves, optionally run
/// the provider login flow or reveal settings dirs, otherwise print the
/// exact next step. Safe non-interactive: prompts only fire on a TTY.
/// 既定プロファイル名（settings の general.default_profile）。読めなければ web。
fn default_profile_name() -> String {
    let configured = crate::rdsh_config::load().general.default_profile;
    match configured.trim().is_empty() {
        true => "web".to_string(),
        false => configured.trim().to_string(),
    }
}

#[allow(clippy::too_many_arguments)] // setup の入力は CLI フラグをそのまま並べる
pub fn cmd_setup(
    open: bool,
    login: bool,
    json: bool,
    yes: bool,
    dry: bool,
    profile: &str,
    auto_import: bool,
    locale: crate::locale::Locale,
) -> anyhow::Result<()> {
    if !dry {
        auto_sync(locale);
    }
    note_env_dsh_home();
    let mut persisted: Vec<String> = Vec::new();
    let mut known_refs: std::collections::HashSet<String> =
        load_doc(&creds_path()).refs.keys().cloned().collect();
    // The well-known keys plus every key a profile declares through apiKeyEnv,
    // so a route key from a declaration (commandcode, HAI, a home server) can
    // be persisted here after "rdsh provider add" (still one y/N prompt per
    // key; --yes saves nothing).
    let setup_env_keys = setup_env_key_names();
    for k in &setup_env_keys {
        let v = match std::env::var(k.as_str()) {
            Ok(v) if !v.trim().is_empty() => v,
            _ => continue,
        };
        if known_refs.contains(k.as_str()) {
            continue;
        }
        // --yes no longer implies consent to persist every environment key.
        let take = !dry && !yes && !json
            && prompt_yes(&localized_format!(locale, "[rdsh setup] persist {k} from environment to {} (all DSH profiles; stop DSH/remove ref to undo)? [y/N] ", "[rdsh setup] 将环境变量 {k} 保存到 {}（所有 DSH 配置文件；停止 DSH 并删除 ref 可撤销）？[y/N] ", "[rdsh setup] 環境変数 {k} を {} に保存しますか（全DSHプロファイルで利用。取消にはDSH停止とref削除が必要）？ [y/N] ",
                creds_path()
            ));
        if take && store_ref(k, v.trim(), locale)? {
            known_refs.insert(k.clone());
            persisted.push(k.clone());
        }
    }
    {
        use std::io::IsTerminal as _;
        if !dry && !json && !yes && std::io::stdin().is_terminal() && setup_needed() {
            if let Some(pasted) = prompt_secret(locale) {
                match store_ref("DEEPSEEK_API_KEY", &pasted, locale) {
                    Ok(true) => persisted.push("DEEPSEEK_API_KEY".to_string()),
                    Ok(false) => {}
                    Err(e) => eprintln!(
                        "{}",
                        localized_format!(
                            locale,
                            "[rdsh setup] could not store key: {e:#}",
                            "[rdsh setup] 无法保存密钥：{e:#}",
                            "[rdsh setup] キーを保存できませんでした: {e:#}"
                        )
                    ),
                }
            }
        }
    }
    let mut login_run = false;
    if login && !dry {
        login_run = launch_login(locale);
        auto_sync(locale);
    }
    if open && !dry {
        open_settings_dirs(json, locale);
    }
    // 検出した経路は、鍵が揃っているものだけを黙って登録する（既にある経路は触らない）。
    let mut registered: Vec<String> = crate::provider_detect::registered_routes(profile, locale);
    // --json は状態の読み取りなので何も書かない（自動登録もしない）。
    if !dry && !json && auto_import {
        let auto_added = crate::provider_detect::auto_import(profile, profile, locale);
        registered = crate::provider_detect::registered_routes(profile, locale);
        if !auto_added.is_empty() {
            let joined = auto_added.join(", ");
            println!(
                "{}",
                localized_format!(
                    locale,
                    "[rdsh setup] added detected routes: {joined}",
                    "[rdsh setup] 已添加检测到的路由：{joined}",
                    "[rdsh setup] 検出した経路を追加しました: {joined}",
                )
            );
        }
    }
    let needed = setup_needed();
    if json {
        let mut status: serde_json::Value = serde_json::from_str(&setup_status_json())?;
        status["persisted_env_keys"] = serde_json::json!(persisted);
        status["login_run"] = serde_json::json!(login_run);
        status["dry_run"] = serde_json::json!(dry);
        println!("{status}");
        return Ok(());
    }
    if !needed {
        println!("{}", localized_format!(locale, "[rdsh setup] credentials present; authentication not verified (see rdsh auth / rdsh doctor)", "[rdsh setup] 凭据已存在；身份验证尚未确认（参见 rdsh auth / rdsh doctor）", "[rdsh setup] 認証情報は存在します。認証の成功は未確認です（rdsh auth / rdsh doctorを参照）"));
        crate::provider_detect::print_setup_block(locale, &registered);
        return Ok(());
    }
    print_guide(locale);
    crate::provider_detect::print_setup_block(locale, &registered);
    Ok(())
}

/// Status document for the floating setup UI (`rdsh setup --web`).
/// Read-only and secret-free: refs appear by name only, never by value.
pub fn setup_status_json() -> String {
    let Scan {
        grants,
        keys,
        notes,
        doc,
        decisions: _decisions,
        path,
    } = scan();
    let policy_result = SharingPolicy::load(&crate::inspect::dsh_home());
    let policy_error = policy_result.as_ref().err().map(|e| e.to_string());
    let policy = policy_result.unwrap_or_default();
    let mut sharing = sharing_document(&policy, &grants, &keys, &doc, &path);
    sharing["policy_error"] = serde_json::json!(policy_error);
    let h = home().unwrap_or_default();
    let mut sources = Vec::new();
    if grants.iter().any(|g| g.from == "codex") {
        sources.push(serde_json::json!({"name":"codex","path": format!("{h}/.codex/auth.json")}));
    }
    if grants.iter().any(|g| g.from == "opencode") {
        let d = data_dir().unwrap_or_default();
        sources
            .push(serde_json::json!({"name":"opencode","path": format!("{d}/opencode/auth.json")}));
    }
    let recs: Vec<serde_json::Value> = sharing["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "oauth")
        .cloned()
        .collect();
    let defaults: Vec<serde_json::Value> = provider_needs_in(&grants, &doc)
        .iter()
        .map(|n| {
            serde_json::json!({"profile": n.profile, "provider": n.provider, "model": n.model, "via": n.via, "state": n.state, "api_key_env": n.api_key_env})
        })
        .collect();
    serde_json::json!({
        "credentials": path,
        "sources": sources,
        "records": recs,
        "refs_known": keys.iter().map(|k| &k.name).collect::<Vec<_>>(),
        "refs_stored": doc.refs.keys().cloned().collect::<Vec<_>>(),
        "notes": notes,
        "needed": setup_needed(),
        "authentication": "not_verified",
        "sharing": sharing,
        "opencode_config": opencode_config_path(),
        "defaults": defaults,
        "declared_key_envs": declared_api_key_envs(),
        "detected": crate::provider_detect::detected_json(&default_profile_name()),
    })
    .to_string()
}

/// Ref names the setup UI is always allowed to store (allowlist: never
/// arbitrary keys). Besides these, a profile may declare its own route key with
/// `apiKeyEnv:`; see [`declared_api_key_envs`].
const SETUP_KEY_ALLOWLIST: &[&str] = &[
    "DEEPSEEK_API_KEY",
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "HAI_API_KEY",
    "LOCAL_OPENAI_API_KEY",
    "SARASHINA_API_KEY",
    "COMMANDCODE_API_KEY",
];

/// `^[A-Z][A-Z0-9_]+$`: the shape of an environment variable name this tool is
/// willing to write into `.credentials.yaml` (the same shape the harness reads
/// from a route's `apiKeyEnv`).
fn is_api_key_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    if !matches!(chars.next(), Some(c) if c.is_ascii_uppercase()) {
        return false;
    }
    name.len() >= 2 && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// `apiKeyEnv:` names declared by the profiles under `profiles_root`, sorted
/// and de-duplicated. Only names that match [`is_api_key_env_name`] are
/// collected, so a malformed declaration cannot widen what the setup UI may
/// store.
fn declared_api_key_envs_in(profiles_root: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Ok(entries) = std::fs::read_dir(profiles_root) else {
        return out;
    };
    let mut profiles: Vec<String> = entries
        .filter_map(|x| x.ok())
        .filter(|x| x.metadata().map(|m| m.is_dir()).unwrap_or(false))
        .map(|x| x.file_name().to_string_lossy().into_owned())
        .collect();
    profiles.sort();
    for p in profiles {
        let Ok(text) = std::fs::read_to_string(format!("{profiles_root}/{p}/cordis.patch.yml"))
        else {
            continue;
        };
        for line in text.lines() {
            if let Some(v) = line.trim().strip_prefix("apiKeyEnv:") {
                let v = v.trim();
                if is_api_key_env_name(v) && !out.iter().any(|n| n == v) {
                    out.push(v.to_string());
                }
            }
        }
    }
    out
}

/// `apiKeyEnv:` names declared by every profile under `$DSH_HOME`.
fn declared_api_key_envs() -> Vec<String> {
    declared_api_key_envs_in(&format!("{}/profiles", crate::inspect::dsh_home()))
}

/// Env var names `rdsh setup` may offer to persist: the well-known keys plus
/// every name a profile declares through `apiKeyEnv`.
fn setup_env_key_names() -> Vec<String> {
    let mut names: Vec<String> = KNOWN_ENV_KEYS.iter().map(|k| k.to_string()).collect();
    for name in declared_api_key_envs() {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// True when the setup UI may store `name`: a built-in name, or one a profile
/// under `profiles_root` declares, always in the env-var grammar above.
fn setup_key_allowed_in(profiles_root: &str, name: &str) -> bool {
    is_api_key_env_name(name)
        && (SETUP_KEY_ALLOWLIST.contains(&name)
            || declared_api_key_envs_in(profiles_root)
                .iter()
                .any(|n| n == name))
}

/// Store a pasted API key submitted from the floating setup UI.
/// Same 0600 line-surgery path as the terminal wizard.
pub(crate) fn setup_store_key(name: &str, value: &str) -> anyhow::Result<bool> {
    let profiles_root = format!("{}/profiles", crate::inspect::dsh_home());
    if !setup_key_allowed_in(&profiles_root, name) {
        anyhow::bail!("refusing to store unknown credential; use a supported API-key name");
    }
    safe_scalar(value, crate::locale::Locale::English)?;
    let v = value.trim();
    if v.is_empty() || v.len() > 512 {
        anyhow::bail!("empty or oversized value");
    }
    store_ref(name, v, crate::locale::Locale::English)
}

/// Share one external credential the person picked in the setup wizard:
/// the same persistent `--select SOURCE:CREDENTIAL --import` path as the CLI,
/// limited to a selector that the current scan actually offers.
pub(crate) fn setup_share(selector: &str) -> anyhow::Result<Vec<String>> {
    setup_share_in(selector, &scan(), &crate::inspect::dsh_home())
}

fn setup_share_in(selector: &str, scan: &Scan, root: &str) -> anyhow::Result<Vec<String>> {
    let offered = scan
        .grants
        .iter()
        .map(|g| format!("{}:{}", g.from, g.provider))
        .chain(scan.keys.iter().map(|k| format!("{}:{}", k.from, k.name)))
        .any(|s| s == selector);
    anyhow::ensure!(offered, "credential is not available to share");
    let select = vec![selector.to_string()];
    let _lock = SharingLock::acquire(root)?;
    let mut policy = SharingPolicy::load(root)?;
    policy.change(&select, &[])?;
    policy.save(root)?;
    apply_imports_from_scan(&policy, scan, true, crate::locale::Locale::English)
}

/// Login helpers the setup wizard may start (fixed argv, never user input).
pub(crate) fn login_command(tool: &str) -> Option<(&'static str, &'static [&'static str])> {
    let command: (&'static str, &'static [&'static str]) = match tool {
        "codex" => ("codex", &["login"]),
        "opencode" => ("opencode", &["auth", "login"]),
        _ => return None,
    };
    (which_bin(command.0) || (tool == "codex" && crate::setup_models::managed_login().is_some()))
        .then_some(command)
}

/// True when `bin` resolves on PATH (setup wizard environment check).
pub(crate) fn command_on_path(bin: &str) -> bool {
    which_bin(bin) || (bin == "codex" && crate::setup_models::managed_login().is_some())
}

/// Open a URL in the OS browser (best effort, used by `setup --web`).
pub(crate) fn open_browser(url: &str, locale: crate::locale::Locale) -> anyhow::Result<bool> {
    open_path(url, locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_id_grammar() {
        assert!(is_record_id("openai-codex"));
        assert!(is_record_id("a1"));
        assert!(!is_record_id("OpenAI"));
        assert!(!is_record_id("a.b"));
        assert!(!is_record_id("1a"));
        assert_eq!(provider_id("openai").as_deref(), Some("openai-codex"));
        assert_eq!(provider_id("anthropic").as_deref(), Some("anthropic"));
        assert!(provider_id("OpenAI").is_none());
    }

    #[test]
    fn api_key_names_follow_provider_routes() {
        assert_eq!(key_name("openai-codex"), "OPENAI_API_KEY");
        assert_eq!(key_name("anthropic"), "ANTHROPIC_API_KEY");
    }

    #[test]
    fn jwt_exp_decode() {
        let tok = "eyJhbGciOiJIUzI1NiJ9.eyJleHAiOjE3OTE3MDg4MDJ9.sig";
        assert_eq!(jwt_exp_ms(tok), Some(1791708802000));
        assert!(jwt_exp_ms("not-a-jwt").is_none());
    }

    fn test_grant(provider: &str, from: &str) -> OauthGrant {
        OauthGrant {
            provider: provider.to_string(),
            access: "fixture-access".to_string(),
            refresh: "fixture-refresh".to_string(),
            expires: None,
            account_id: None,
            from: from.to_string(),
            source_path: format!("fixture/{from}/auth.json"),
            src_mtime_ms: 0,
        }
    }

    fn test_key(name: &str, from: &str) -> ApiKey {
        ApiKey {
            name: name.to_string(),
            value: "fixture-key".to_string(),
            from: from.to_string(),
            source_path: format!("fixture/{from}/auth.json"),
        }
    }

    #[test]
    fn source_only_filter_includes_matching_grants_and_keys() {
        let mut grants = vec![
            test_grant("openai-codex", "codex"),
            test_grant("anthropic", "opencode"),
        ];
        let mut keys = vec![
            test_key("OPENAI_API_KEY", "codex"),
            test_key("ANTHROPIC_API_KEY", "opencode"),
        ];

        filter_external_credentials(&mut grants, &mut keys, None, Some("codex"), None);

        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].provider, "openai-codex");
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].name, "OPENAI_API_KEY");
    }

    #[test]
    fn provider_and_ref_selectors_keep_credentials_typed() {
        let mut grants = vec![
            test_grant("openai-codex", "codex"),
            test_grant("anthropic", "opencode"),
        ];
        let mut keys = vec![
            test_key("OPENAI_API_KEY", "codex"),
            test_key("ANTHROPIC_API_KEY", "opencode"),
        ];

        filter_external_credentials(&mut grants, &mut keys, None, None, Some("OPENAI_API_KEY"));
        assert!(grants.is_empty(), "--ref must not include OAuth grants");
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].name, "OPENAI_API_KEY");

        let mut grants = vec![
            test_grant("openai-codex", "codex"),
            test_grant("anthropic", "opencode"),
        ];
        let mut keys = vec![
            test_key("OPENAI_API_KEY", "codex"),
            test_key("ANTHROPIC_API_KEY", "opencode"),
        ];
        filter_external_credentials(&mut grants, &mut keys, Some("openai-codex"), None, None);
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].provider, "openai-codex");
        assert!(keys.is_empty(), "--provider must not include API keys");
    }

    #[test]
    fn jwt_exp_overflow_is_rejected() {
        let too_far_future = "header.eyJleHAiOjkyMjMzNzIwMzY4NTQ3NzZ9.sig";
        let too_far_past = "header.eyJleHAiOi05MjIzMzcyMDM2ODU0Nzc2fQ.sig";
        let largest_millisecond_value = "header.eyJleHAiOjkyMjMzNzIwMzY4NTQ3NzV9.sig";

        assert_eq!(jwt_exp_ms(too_far_future), None);
        assert_eq!(jwt_exp_ms(too_far_past), None);
        let expected = 9_223_372_036_854_775_000;
        assert_eq!(jwt_exp_ms(largest_millisecond_value), Some(expected));
    }

    #[test]
    fn splice_insert_and_replace() {
        let base = "version: 1\nrecords:\n  llm-pi-ai/other:\n    kind: grant\n    payload:\n      access: x\nrefs:\n  A_B: '1'\n";
        let g = OauthGrant {
            provider: "openai-codex".to_string(),
            access: "acc".to_string(),
            refresh: "ref".to_string(),
            expires: Some(5),
            account_id: Some("id-1".to_string()),
            from: "opencode".to_string(),
            source_path: "fixture/opencode/auth.json".to_string(),
            src_mtime_ms: 1,
        };
        let key = "llm-pi-ai/openai-codex";
        let t1 = splice_entry(base, "records", key, &grant_block(key, &g)).unwrap();
        assert!(t1.contains("  llm-pi-ai/openai-codex:\n"));
        assert!(t1.contains("  llm-pi-ai/other:\n"));
        assert!(t1.contains("refs:\n"));
        let mut g2 = g.clone();
        g2.access = "acc2".to_string();
        let t2 = splice_entry(&t1, "records", key, &grant_block(key, &g2)).unwrap();
        assert!(t2.contains("acc2"));
        assert!(!t2.contains("      access: acc\n"));
        assert!(t2.contains("  llm-pi-ai/other:\n"));
    }

    #[test]
    fn splice_creates_sections() {
        let g = OauthGrant {
            provider: "openai-codex".to_string(),
            access: "a".to_string(),
            refresh: "r".to_string(),
            expires: None,
            account_id: None,
            from: "codex".to_string(),
            source_path: "fixture/codex/auth.json".to_string(),
            src_mtime_ms: 0,
        };
        let key = "llm-pi-ai/openai-codex";
        let t = splice_entry("version: 1\n", "records", key, &grant_block(key, &g)).unwrap();
        assert!(t.contains("records:\n"));
        assert!(t.contains("type: oauth"));
    }

    #[test]
    fn freshness_rules() {
        let src = OauthGrant {
            provider: "openai-codex".to_string(),
            access: "new".to_string(),
            refresh: "r".to_string(),
            expires: Some(200),
            account_id: None,
            from: "opencode".to_string(),
            source_path: "fixture/opencode/auth.json".to_string(),
            src_mtime_ms: 10,
        };
        let same = StoredGrant {
            kind: "grant".into(),
            access: Some("new".into()),
            expires: Some(100),
        };
        assert!(!fresher_than(&src, &same, 20));
        let older = StoredGrant {
            kind: "grant".into(),
            access: Some("old".into()),
            expires: Some(100),
        };
        assert!(fresher_than(&src, &older, 20));
        let newer = StoredGrant {
            kind: "grant".into(),
            access: Some("dsh-refreshed".into()),
            expires: Some(300),
        };
        assert!(!fresher_than(&src, &newer, 20));
    }

    #[test]
    fn credential_scalars_cannot_create_new_yaml_lines() {
        assert!(safe_scalar("valid-key-123", crate::locale::Locale::English).is_ok());
        assert!(safe_scalar(
            "key\nrefs:\n  OTHER: injected",
            crate::locale::Locale::English
        )
        .is_err());
        assert!(safe_scalar("key\rrecords:", crate::locale::Locale::English).is_err());
        assert!(safe_scalar("key\u{2028}records:", crate::locale::Locale::English).is_err());
    }

    #[test]
    fn setup_errors_do_not_echo_untrusted_credential_names() {
        let error =
            setup_store_key("fixture-secret-in-name", "fixture-secret-in-value").unwrap_err();
        assert!(!error.to_string().contains("fixture-secret"));
    }

    #[test]
    fn credential_values_are_always_single_quoted_yaml_strings() {
        for value in [
            "null",
            "true",
            "false",
            "123",
            "1.5",
            "0x1f",
            ".inf",
            "~",
            "ordinary-value",
            "value with spaces",
            "O'Connor",
        ] {
            let encoded = quote(value);
            assert!(encoded.starts_with('\'') && encoded.ends_with('\''));
            assert_eq!(unquote(&encoded), value);
        }
    }

    #[test]
    fn quoted_ref_write_preserves_existing_refs_and_records() {
        let dir = std::env::temp_dir().join(format!(
            "rdsh-auth-yaml-test-{}",
            crate::local_http::random_token().unwrap()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join(".credentials.yaml");
        let original = "version: 1\nrefs:\n  EXISTING_KEY: 'existing-value'\nrecords:\n  llm-pi-ai/existing:\n    kind: grant\n    payload:\n      access: 'saved-token'\n";
        let updated = splice_entry(
            original,
            "refs",
            "DEEPSEEK_API_KEY",
            &[format!("  DEEPSEEK_API_KEY: {}", quote("true"))],
        )
        .unwrap();
        std::fs::write(&path, updated).unwrap();

        let doc = load_doc(path.to_str().unwrap());
        assert!(doc.version_ok);
        assert_eq!(
            doc.refs.get("EXISTING_KEY").map(String::as_str),
            Some("existing-value")
        );
        assert_eq!(
            doc.refs.get("DEEPSEEK_API_KEY").map(String::as_str),
            Some("true")
        );
        let record = doc.grants.get("llm-pi-ai/existing").unwrap();
        assert_eq!(record.kind, "grant");
        assert_eq!(record.access.as_deref(), Some("saved-token"));

        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn refs_update_replaces_inline_value_without_duplicates() {
        let original = format!(
            "version: 1\nrefs:\n  DEEPSEEK_API_KEY: {}\n  OTHER_KEY: {}\n",
            quote("DUMMY_FIRST"),
            quote("keep")
        );
        let updated = splice_entry(
            original.as_str(),
            "refs",
            "DEEPSEEK_API_KEY",
            &[format!("  DEEPSEEK_API_KEY: {}", quote("DUMMY_ROTATED"))],
        )
        .unwrap();
        assert_eq!(updated.matches("  DEEPSEEK_API_KEY:").count(), 1);
        assert!(updated.contains(quote("DUMMY_ROTATED").as_str()));
        assert!(!updated.contains(quote("keep").as_str()) || updated.contains("  OTHER_KEY:"));
        assert!(!updated.contains("DUMMY_FIRST"));
        let updated2 = splice_entry(
            updated.as_str(),
            "refs",
            "DEEPSEEK_API_KEY",
            &[format!("  DEEPSEEK_API_KEY: {}", quote("DUMMY_THIRD"))],
        )
        .unwrap();
        assert_eq!(updated2.matches("  DEEPSEEK_API_KEY:").count(), 1);
        assert!(updated2.contains(quote("DUMMY_THIRD").as_str()));
        let with_prefix = format!(
            "version: 1\nrefs:\n  MY_KEY: {}\n  MY_KEY2: {}\n",
            quote("a"),
            quote("b")
        );
        let updated3 = splice_entry(
            with_prefix.as_str(),
            "refs",
            "MY_KEY",
            &[format!("  MY_KEY: {}", quote("c"))],
        )
        .unwrap();
        assert!(updated3.contains(quote("c").as_str()));
        assert!(updated3.contains("  MY_KEY2:"));
        assert_eq!(updated3.matches("  MY_KEY:").count(), 1);
        let duplicated = format!(
            "version: 1\nrefs:\n  DEEPSEEK_API_KEY: {}\n  DEEPSEEK_API_KEY: {}\n",
            quote("DUMMY_FIRST"),
            quote("DUMMY_ROTATED")
        );
        let healed = splice_entry(
            duplicated.as_str(),
            "refs",
            "DEEPSEEK_API_KEY",
            &[format!("  DEEPSEEK_API_KEY: {}", quote("DUMMY_NEW"))],
        )
        .unwrap();
        assert_eq!(healed.matches("  DEEPSEEK_API_KEY:").count(), 1);
        assert!(healed.contains(quote("DUMMY_NEW").as_str()));
    }

    #[cfg(unix)]
    #[test]
    fn credential_file_is_private_when_created() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "rdsh-auth-test-{}",
            crate::local_http::random_token().unwrap()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join(".credentials.yaml");
        write_creds(path.to_str().unwrap(), "version: 1\n").unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn setup_share_persists_the_selection_and_imports_only_that_credential() {
        let root = std::env::temp_dir().join(format!(
            "rdsh-setup-share-{}-{}",
            std::process::id(),
            crate::local_http::random_token().unwrap()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let root_text = root.to_string_lossy().into_owned();
        let path = root
            .join(".credentials.yaml")
            .to_string_lossy()
            .into_owned();
        let scan = Scan {
            grants: vec![test_grant("openai-codex", "codex")],
            keys: vec![test_key("OPENAI_API_KEY", "codex")],
            notes: Vec::new(),
            doc: CredsDoc::default(),
            decisions: Vec::new(),
            path: path.clone(),
        };
        assert_eq!(
            setup_share_in("opencode:anthropic", &scan, &root_text)
                .unwrap_err()
                .to_string(),
            "credential is not available to share"
        );
        assert!(!std::path::Path::new(&path).exists());

        let wrote = setup_share_in("codex:openai-codex", &scan, &root_text).unwrap();
        assert!(!wrote.is_empty());
        let policy = SharingPolicy::load(&root_text).unwrap();
        assert!(policy.allows("codex", "openai-codex"));
        assert!(!policy.allows("codex", "OPENAI_API_KEY"));
        let doc = load_doc(&path);
        assert!(doc
            .grants
            .contains_key(&format!("{RECORD_SCOPE}/openai-codex")));
        assert!(!doc.refs.contains_key("OPENAI_API_KEY"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn login_helpers_are_a_fixed_allowlist() {
        assert!(login_command("bash").is_none());
        assert!(login_command("").is_none());
        for tool in ["codex", "opencode"] {
            if let Some((bin, _)) = login_command(tool) {
                assert_eq!(bin, tool);
                assert!(command_on_path(bin));
            }
        }
    }

    #[test]
    fn concurrent_imports_keep_both_credential_updates() {
        let dir = std::env::temp_dir().join(format!(
            "rdsh-auth-rmw-{}-{}",
            std::process::id(),
            crate::local_http::random_token().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".credentials.yaml").to_string_lossy().into_owned();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let mut joins = Vec::new();
        for (name, value) in [("FIRST_KEY", "one"), ("SECOND_KEY", "two")] {
            let path = path.clone();
            let barrier = std::sync::Arc::clone(&barrier);
            joins.push(std::thread::spawn(move || {
                let scan = Scan {
                    grants: Vec::new(),
                    keys: vec![ApiKey {
                        name: name.to_string(),
                        value: value.to_string(),
                        from: "test".to_string(),
                        source_path: "fixture/test-auth.json".to_string(),
                    }],
                    notes: Vec::new(),
                    doc: CredsDoc::default(),
                    decisions: Vec::new(),
                    path,
                };
                barrier.wait();
                let policy = SharingPolicy {
                    selected: [format!("test:{name}")].into_iter().collect(),
                };
                apply_imports_from_scan(&policy, &scan, true, crate::locale::Locale::English)
                    .unwrap();
            }));
        }
        barrier.wait();
        for join in joins {
            join.join().unwrap();
        }
        let doc = load_doc(&path);
        assert_eq!(doc.refs.get("FIRST_KEY").map(String::as_str), Some("one"));
        assert_eq!(doc.refs.get("SECOND_KEY").map(String::as_str), Some("two"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn provider_routes_are_connected_by_their_declared_key_name() {
        for (route, key) in [
            ("hai", "HAI_API_KEY"),
            ("local-openai", "LOCAL_OPENAI_API_KEY"),
            ("sarashina", "SARASHINA_API_KEY"),
            ("commandcode", "COMMANDCODE_API_KEY"),
            ("home-gpu", "HOME_GPU_API_KEY"),
        ] {
            let text = crate::providers::sample_patch_for_tests(route, "m1");
            assert_eq!(
                parse_default_model(&text),
                Some((route.to_string(), "m1".to_string()))
            );
            assert_eq!(parse_api_key_env(&text, route).as_deref(), Some(key));
            assert_eq!(
                via_name(&parse_api_key_env(&text, route)),
                format!("key {key}")
            );
        }
    }

    #[test]
    fn provider_keys_can_be_saved_from_setup() {
        for name in [
            "HAI_API_KEY",
            "LOCAL_OPENAI_API_KEY",
            "SARASHINA_API_KEY",
            "COMMANDCODE_API_KEY",
        ] {
            assert!(SETUP_KEY_ALLOWLIST.contains(&name), "{name}");
        }
        // A built-in name needs no profile; anything else does.
        assert!(setup_key_allowed_in(
            "/nonexistent-profiles-root",
            "DEEPSEEK_API_KEY"
        ));
        assert!(!setup_key_allowed_in(
            "/nonexistent-profiles-root",
            "NOT_ALLOWED_API_KEY"
        ));
        // A malformed name is refused even when a profile declares it.
        assert!(!is_api_key_env_name("lower_case"));
        assert!(!is_api_key_env_name("1LEADING_DIGIT"));
        assert!(!is_api_key_env_name("HAS-DASH"));
        assert!(!is_api_key_env_name("HAS SPACE"));
        assert!(!is_api_key_env_name("TRAILING$"));
        assert!(!is_api_key_env_name("A"));
        assert!(is_api_key_env_name("A1"));
        assert!(is_api_key_env_name("COMMANDCODE_API_KEY"));
    }

    #[test]
    fn declared_api_key_envs_widen_the_setup_allowlist() {
        let root = std::env::temp_dir().join(format!(
            "rdsh-auth-declared-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let profile = root.join("profiles/command");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(
            profile.join("cordis.patch.yml"),
            "- id: llm-pi-ai\n  config:\n    providers:\n      commandcode:\n        apiKeyEnv: COMMANDCODE_API_KEY\n      custom:\n        apiKeyEnv: CUSTOM_ROUTE_KEY\n      broken:\n        apiKeyEnv: not-a-name\n",
        )
        .unwrap();
        let profiles_root = root.join("profiles");
        let text = profiles_root.to_string_lossy().into_owned();
        assert_eq!(
            declared_api_key_envs_in(&text),
            vec![
                "COMMANDCODE_API_KEY".to_string(),
                "CUSTOM_ROUTE_KEY".to_string()
            ]
        );
        assert!(setup_key_allowed_in(&text, "CUSTOM_ROUTE_KEY"));
        assert!(!setup_key_allowed_in(&text, "not-a-name"));
        assert!(!setup_key_allowed_in(&text, "UNDECLARED_KEY"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn commandcode_route_reports_ok_or_missing_by_its_declared_key() {
        let root = std::env::temp_dir().join(format!(
            "rdsh-auth-commandcode-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let profile = root.join("profiles/tui");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(
            profile.join("cordis.patch.yml"),
            crate::providers::sample_patch_for_tests("commandcode", "deepseek/deepseek-v4-flash"),
        )
        .unwrap();
        let text = root.join("profiles").to_string_lossy().into_owned();
        let missing = provider_needs_at(&text, &[], &CredsDoc::default());
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].provider, "commandcode");
        assert_eq!(missing[0].state, "missing");
        assert_eq!(
            missing[0].api_key_env.as_deref(),
            Some("COMMANDCODE_API_KEY")
        );
        let mut doc = CredsDoc::default();
        doc.refs
            .insert("COMMANDCODE_API_KEY".to_string(), "sk-not-real".to_string());
        let ok = provider_needs_at(&text, &[], &doc);
        assert_eq!(ok[0].state, "ok");
        assert_eq!(ok[0].via, "key COMMANDCODE_API_KEY");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn parse_patches() {
        let text = "- id: llm-pi-ai\n  config:\n    providers:\n      opencode-go:\n        displayName: OpenCode Go\n        apiKeyEnv: OPENCODE_GO_API_KEY\n- id: agent-default-model\n  config:\n    provider: opencode-go\n    model: muse-spark-1.3-contributor\n";
        assert_eq!(
            parse_default_model(text),
            Some((
                "opencode-go".to_string(),
                "muse-spark-1.3-contributor".to_string()
            ))
        );
        assert_eq!(
            parse_api_key_env(text, "opencode-go"),
            Some("OPENCODE_GO_API_KEY".to_string())
        );
        assert!(parse_api_key_env(text, "openai-codex").is_none());
        assert!(parse_default_model("nothing here").is_none());
    }

    #[test]
    fn setup_status_shape() {
        let v: serde_json::Value = serde_json::from_str(&setup_status_json()).unwrap();
        assert!(v.get("credentials").is_some());
        assert!(v.get("records").unwrap().is_array());
        assert!(v.get("needed").unwrap().is_boolean());
        assert!(v.get("refs_stored").unwrap().is_array());
        assert!(v.get("declared_key_envs").unwrap().is_array());
    }

    #[test]
    fn lang_detect() {
        assert!((crate::locale::parse("ja_JP.UTF-8") == Some(crate::locale::Locale::Japanese)));
        assert!((crate::locale::parse("ja") == Some(crate::locale::Locale::Japanese)));
        assert!(!(crate::locale::parse("en_US.UTF-8") == Some(crate::locale::Locale::Japanese)));
        assert!(!(crate::locale::parse("") == Some(crate::locale::Locale::Japanese)));
        assert!(!(crate::locale::parse("zh_CN.UTF-8") == Some(crate::locale::Locale::Japanese)));
    }
}
