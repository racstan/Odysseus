//! Odysseus' own Hermes home (`<data dir>\hermes`) and the offer to copy provider credentials from
//! the user's own Hermes. Nothing here ever logs or returns a credential value.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Env var prefixes of messaging platforms. Hermes's gateway turns a platform on when its token is
/// in `.env`, and `hermes-acp` starts that gateway, so none of these may be copied across.
const MESSAGING_PREFIXES: &[&str] = &[
    "TELEGRAM_",
    "DISCORD_",
    "SLACK_",
    "WHATSAPP_",
    "SIGNAL_",
    "MATRIX_",
    "MATTERMOST_",
    "EMAIL_",
    "SMS_",
    "TWILIO_",
    "HOMEASSISTANT_",
    "HASS_",
    "DINGTALK_",
    "FEISHU_",
    "WECOM_",
    "WEIXIN_",
    "QQ_",
    "LINE_",
    "BLUEBUBBLES_",
    "API_SERVER_",
    "WEBHOOK_",
    "GATEWAY_RELAY_",
    "GOOGLE_CHAT_",
];

/// The Hermes home for Odysseus (ADR 0001): beside the settings, never the user's own Hermes.
pub fn home_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("hermes")
}

/// The user's own Hermes home on this machine: `HERMES_HOME` when the user set it (`env_home`,
/// from Odysseus' own environment, which only Hermes's children get changed), else where the
/// native Windows install keeps it, `%LOCALAPPDATA%\hermes`, or `~/.hermes` on other systems.
pub fn user_home_dir(
    env_home: Option<&std::ffi::OsStr>,
    local_data_dir: Option<&Path>,
    home_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(home) = env_home.filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(home));
    }
    if cfg!(windows) {
        local_data_dir.map(|d| d.join("hermes"))
    } else {
        home_dir.map(|d| d.join(".hermes"))
    }
}

/// A Hermes home with no `installs` folder has never started: its first start builds a Python
/// environment and takes minutes.
pub fn is_first_run(home: &Path) -> bool {
    !home.join("installs").exists()
}

/// The saved id of the current thread (`<data dir>\thread.json`).
pub fn read_thread_id(data_dir: &Path) -> Option<String> {
    let text = fs::read_to_string(data_dir.join("thread.json")).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value
        .get("sessionId")?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn write_thread_id(data_dir: &Path, session_id: &str) {
    let _ = fs::create_dir_all(data_dir);
    let value = serde_json::json!({ "sessionId": session_id });
    let _ = fs::write(data_dir.join("thread.json"), value.to_string());
}

/// Ids of the sessions the shell started for replace/show actions (`action-sessions.json`).
pub fn read_action_sessions(data_dir: &Path) -> Vec<String> {
    fs::read_to_string(data_dir.join("action-sessions.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
}

pub fn add_action_session(data_dir: &Path, session_id: &str) {
    let mut ids = read_action_sessions(data_dir);
    if ids.iter().any(|i| i == session_id) {
        return;
    }
    ids.push(session_id.to_string());
    let _ = fs::create_dir_all(data_dir);
    if let Ok(text) = serde_json::to_string(&ids) {
        let _ = fs::write(data_dir.join("action-sessions.json"), text);
    }
}

fn env_key(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
    let (key, value) = line.split_once('=')?;
    let key = key.trim();
    (!key.is_empty()).then_some((key, value.trim()))
}

pub fn is_messaging_key(key: &str) -> bool {
    let key = key.to_ascii_uppercase();
    MESSAGING_PREFIXES.iter().any(|p| key.starts_with(p))
}

/// `.env` text without the messaging platform lines.
pub fn filter_env(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if matches!(env_key(line), Some((key, _)) if is_messaging_key(key)) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `config.yaml` text without its top-level `platforms:` block.
pub fn strip_platforms(text: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in text.lines() {
        if line.starts_with("platforms:") {
            skipping = true;
            continue;
        }
        if skipping {
            let inside = line.trim().is_empty()
                || line.starts_with([' ', '\t'])
                || line.starts_with("- ")
                || line.starts_with("-\t");
            if inside {
                continue;
            }
            skipping = false;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn has_provider_env(text: &str) -> bool {
    text.lines().any(|line| {
        let Some((key, value)) = env_key(line) else {
            return false;
        };
        let key = key.to_ascii_uppercase();
        let value = value.trim_matches(['"', '\'']).trim();
        !value.is_empty()
            && !is_messaging_key(&key)
            && (key.ends_with("_API_KEY") || key.ends_with("_TOKEN"))
    })
}

fn has_provider_auth(text: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    ["credential_pool", "providers"]
        .iter()
        .any(|key| match value.get(key) {
            Some(Value::Object(map)) => !map.is_empty(),
            Some(Value::Array(list)) => !list.is_empty(),
            _ => false,
        })
}

/// Whether a Hermes home has provider credentials (a key in `.env` or a login in `auth.json`).
pub fn has_credentials(home: &Path) -> bool {
    let env = fs::read_to_string(home.join(".env")).is_ok_and(|t| has_provider_env(&t));
    env || fs::read_to_string(home.join("auth.json")).is_ok_and(|t| has_provider_auth(&t))
}

/// Offer to copy when this home has no credentials and the user's own Hermes has some.
pub fn credentials_offer(home: &Path, user_home: Option<&Path>) -> bool {
    !has_credentials(home) && user_home.is_some_and(has_credentials)
}

/// A free backup name beside `path`: `name.bak`, then `name.bak1`, ...
fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 0;
    loop {
        let suffix = if n == 0 { String::new() } else { n.to_string() };
        let candidate = path.with_file_name(format!("{name}.bak{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

fn write_with_backup(dest: &Path, content: &[u8]) -> io::Result<()> {
    if dest.exists() {
        fs::copy(dest, backup_path(dest))?;
    }
    fs::write(dest, content)
}

/// Copies `config.yaml` (without `platforms:`), `auth.json` and `.env` (without messaging lines)
/// from the user's Hermes home into Odysseus'. An existing file is kept as `.bak`.
pub fn copy_credentials(user_home: &Path, home: &Path) -> io::Result<()> {
    fs::create_dir_all(home)?;
    let mut copied = false;
    if let Ok(text) = fs::read_to_string(user_home.join("config.yaml")) {
        write_with_backup(&home.join("config.yaml"), strip_platforms(&text).as_bytes())?;
        copied = true;
    }
    if let Ok(bytes) = fs::read(user_home.join("auth.json")) {
        write_with_backup(&home.join("auth.json"), &bytes)?;
        copied = true;
    }
    if let Ok(text) = fs::read_to_string(user_home.join(".env")) {
        write_with_backup(&home.join(".env"), filter_env(&text).as_bytes())?;
        copied = true;
    }
    if copied {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "nothing to copy from your Hermes home",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, text: &str) {
        fs::write(dir.join(name), text).unwrap();
    }

    #[test]
    fn env_filter_drops_messaging_lines_only() {
        let env = "OPENAI_API_KEY=sk-x\nTELEGRAM_BOT_TOKEN=1:abc\n# c\nexport SLACK_BOT_TOKEN=x\nEMAIL_PASSWORD=p\nHF_TOKEN=h\n";
        assert_eq!(filter_env(env), "OPENAI_API_KEY=sk-x\n# c\nHF_TOKEN=h\n");
    }

    #[test]
    fn config_filter_drops_the_platforms_block() {
        let yaml =
            "model: x\nplatforms:\n  telegram:\n    enabled: true\n\n  slack: {}\nagent:\n  a: 1\n";
        assert_eq!(strip_platforms(yaml), "model: x\nagent:\n  a: 1\n");
        let list = "platforms:\n- a\n- b\ntop: 1\n";
        assert_eq!(strip_platforms(list), "top: 1\n");
        assert_eq!(strip_platforms("model: platforms\n"), "model: platforms\n");
    }

    #[test]
    fn credentials_are_found_in_env_or_auth() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!has_credentials(dir.path()));
        write(
            dir.path(),
            ".env",
            "OPENAI_API_KEY=\nTELEGRAM_BOT_TOKEN=abc\n",
        );
        assert!(!has_credentials(dir.path()));
        write(dir.path(), ".env", "DEEPSEEK_API_KEY=\"k\"\n");
        assert!(has_credentials(dir.path()));
        let other = tempfile::tempdir().unwrap();
        write(other.path(), "auth.json", r#"{"credential_pool":{}}"#);
        assert!(!has_credentials(other.path()));
        write(
            other.path(),
            "auth.json",
            r#"{"credential_pool":{"x":[1]}}"#,
        );
        assert!(has_credentials(other.path()));
        let third = tempfile::tempdir().unwrap();
        write(third.path(), "auth.json", r#"{"providers":{"nous":{}}}"#);
        assert!(has_credentials(third.path()));
    }

    #[test]
    fn the_offer_needs_credentials_only_on_the_users_side() {
        let mine = tempfile::tempdir().unwrap();
        let theirs = tempfile::tempdir().unwrap();
        assert!(!credentials_offer(mine.path(), Some(theirs.path())));
        write(theirs.path(), ".env", "OPENAI_API_KEY=k\n");
        assert!(credentials_offer(mine.path(), Some(theirs.path())));
        assert!(!credentials_offer(mine.path(), None));
        write(mine.path(), ".env", "OPENAI_API_KEY=k\n");
        assert!(!credentials_offer(mine.path(), Some(theirs.path())));
    }

    #[test]
    fn copying_filters_and_keeps_backups() {
        let theirs = tempfile::tempdir().unwrap();
        let mine = tempfile::tempdir().unwrap();
        write(
            theirs.path(),
            ".env",
            "OPENAI_API_KEY=k\nDISCORD_BOT_TOKEN=d\n",
        );
        write(
            theirs.path(),
            "config.yaml",
            "model: m\nplatforms:\n  discord:\n    enabled: true\n",
        );
        write(theirs.path(), "auth.json", r#"{"providers":{"a":{}}}"#);
        write(mine.path(), "config.yaml", "mine: 1\n");
        copy_credentials(theirs.path(), mine.path()).unwrap();
        assert_eq!(
            fs::read_to_string(mine.path().join(".env")).unwrap(),
            "OPENAI_API_KEY=k\n"
        );
        assert_eq!(
            fs::read_to_string(mine.path().join("config.yaml")).unwrap(),
            "model: m\n"
        );
        assert_eq!(
            fs::read_to_string(mine.path().join("config.yaml.bak")).unwrap(),
            "mine: 1\n"
        );
        // A second copy keeps the first backup and makes another.
        copy_credentials(theirs.path(), mine.path()).unwrap();
        assert!(mine.path().join("config.yaml.bak1").exists());
        assert!(mine.path().join("auth.json.bak").exists());
        let nothing = tempfile::tempdir().unwrap();
        assert!(copy_credentials(nothing.path(), mine.path()).is_err());
    }

    #[test]
    fn first_run_means_no_installs_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(is_first_run(dir.path()));
        fs::create_dir(dir.path().join("installs")).unwrap();
        assert!(!is_first_run(dir.path()));
    }

    #[test]
    fn thread_and_action_ids_are_saved() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_thread_id(dir.path()), None);
        write_thread_id(dir.path(), "s1");
        assert_eq!(read_thread_id(dir.path()).as_deref(), Some("s1"));
        assert!(read_action_sessions(dir.path()).is_empty());
        add_action_session(dir.path(), "a1");
        add_action_session(dir.path(), "a1");
        add_action_session(dir.path(), "a2");
        assert_eq!(read_action_sessions(dir.path()), vec!["a1", "a2"]);
    }

    #[test]
    fn user_home_follows_the_platform() {
        let local = Path::new("L");
        let home = Path::new("H");
        let found = user_home_dir(None, Some(local), Some(home)).unwrap();
        if cfg!(windows) {
            assert_eq!(found, local.join("hermes"));
        } else {
            assert_eq!(found, home.join(".hermes"));
        }
        let empty = std::ffi::OsStr::new("");
        assert_eq!(
            user_home_dir(Some(empty), Some(local), Some(home)),
            Some(found)
        );
    }

    #[test]
    fn user_home_honors_hermes_home() {
        let set = std::ffi::OsStr::new("D:\\hermes-home");
        assert_eq!(
            user_home_dir(Some(set), Some(Path::new("L")), Some(Path::new("H"))),
            Some(PathBuf::from("D:\\hermes-home"))
        );
    }
}
