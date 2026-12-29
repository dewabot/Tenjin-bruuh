use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

pub const DEVELOPER_PASSWORD: &str = "asdasdas";
const REMOTE_BANS_URL: &str =
    "https://raw.githubusercontent.com/dewabot/Tenjin-bruuh/main/bans.json";
const GITHUB_CONTENTS_API: &str =
    "https://api.github.com/repos/dewabot/Tenjin-bruuh/contents/bans.json";
const NTFY_USERS_TOPIC: &str = "https://ntfy.sh/tenjin-client-users-dewabot";
const NTFY_BANS_TOPIC: &str = "https://ntfy.sh/tenjin-client-bans-dewabot";
const POLL_INTERVAL: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BanKind {
    Temp { expires_at: u64 },
    Hwid,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BanEntry {
    pub hwid: String,
    #[serde(default)]
    pub label: String,
    pub kind: BanKind,
    #[serde(default)]
    pub reason: String,
    pub banned_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BanList {
    #[serde(default)]
    pub bans: Vec<BanEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedUser {
    pub hwid: String,
    pub username: String,
    pub version: String,
    pub last_seen: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum BanEvent {
    Ban { entry: BanEntry, ts: u64 },
    Unban { hwid: String, ts: u64 },
}

static ACTIVE_BAN: LazyLock<watch::Sender<Option<BanEntry>>> =
    LazyLock::new(|| watch::channel(None).0);
static BAN_LIST: LazyLock<watch::Sender<BanList>> =
    LazyLock::new(|| watch::channel(BanList::default()).0);
static DETECTED_USERS: LazyLock<watch::Sender<Vec<DetectedUser>>> =
    LazyLock::new(|| watch::channel(Vec::new()).0);

pub fn subscribe_active_ban() -> watch::Receiver<Option<BanEntry>> {
    ACTIVE_BAN.subscribe()
}

pub fn current_active_ban() -> Option<BanEntry> {
    ACTIVE_BAN.borrow().clone()
}

pub fn subscribe_ban_list() -> watch::Receiver<BanList> {
    BAN_LIST.subscribe()
}

pub fn current_ban_list() -> BanList {
    BAN_LIST.borrow().clone()
}

pub fn subscribe_detected_users() -> watch::Receiver<Vec<DetectedUser>> {
    DETECTED_USERS.subscribe()
}

pub fn current_detected_users() -> Vec<DetectedUser> {
    let mut users = DETECTED_USERS.borrow().clone();
    let self_user = local_self_user();
    if !users
        .iter()
        .any(|u| u.hwid.eq_ignore_ascii_case(&self_user.hwid))
    {
        users.insert(0, self_user);
    }
    users
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Deterministic Hardware ID (`TJ-<16 hex chars>`) derived from the OS machine GUID.
pub fn hardware_id() -> &'static str {
    static HWID: OnceLock<String> = OnceLock::new();
    HWID.get_or_init(|| {
        let seed = read_machine_seed();
        let hash = fnv1a_64(seed.as_bytes());
        format!("TJ-{hash:016X}")
    })
}

fn read_machine_seed() -> String {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SOFTWARE\Microsoft\Cryptography",
                "/v",
                "MachineGuid",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if line.contains("MachineGuid") {
                    if let Some(guid) = line.split_whitespace().last() {
                        if !guid.is_empty() {
                            return format!("tenjin-win-{guid}");
                        }
                    }
                }
            }
        }
    }

    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown-host".to_owned());
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown-user".to_owned());
    format!("tenjin-fallback-{host}-{user}")
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn local_bans_path() -> Option<PathBuf> {
    oneclient_common::paths::data_dir()
        .ok()
        .map(|d| d.join("bans.json"))
}

fn local_unbans_path() -> Option<PathBuf> {
    oneclient_common::paths::data_dir()
        .ok()
        .map(|d| d.join("unbans.json"))
}

fn load_local_bans() -> BanList {
    local_bans_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<BanList>(&s).ok())
        .unwrap_or_default()
}

fn load_local_unbans() -> HashMap<String, u64> {
    local_unbans_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<HashMap<String, u64>>(&s).ok())
        .unwrap_or_default()
}

fn save_local_unbans(map: &HashMap<String, u64>) {
    if let Some(path) = local_unbans_path()
        && let Ok(json) = serde_json::to_string_pretty(map)
    {
        let _ = std::fs::write(path, json);
    }
}

fn local_self_user() -> DetectedUser {
    let username = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "Player".to_owned());
    DetectedUser {
        hwid: hardware_id().to_owned(),
        username,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        last_seen: now_unix_secs(),
    }
}

fn evaluate_and_publish(list: BanList) {
    let now = now_unix_secs();
    let my_hwid = hardware_id();
    let active = list.bans.iter().find(|entry| {
        if !entry.hwid.eq_ignore_ascii_case(my_hwid) {
            return false;
        }
        match entry.kind {
            BanKind::Hwid => true,
            BanKind::Temp { expires_at } => expires_at > now,
        }
    });
    let _ = ACTIVE_BAN.send(active.cloned());
    let _ = BAN_LIST.send(list);
}

pub fn spawn_ban_checker() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    // Load local bans immediately on startup so bans NEVER disappear when offline or restarted
    evaluate_and_publish(load_local_bans());
    let _ = DETECTED_USERS.send(vec![local_self_user()]);

    tokio::spawn(async move {
        let mut last_checkin = 0u64;
        loop {
            let now = now_unix_secs();
            if now.saturating_sub(last_checkin) >= 120 {
                if send_user_checkin().await.is_ok() {
                    last_checkin = now;
                }
            }

            if let Some(users) = fetch_detected_users().await {
                let _ = DETECTED_USERS.send(users);
            }

            sync_bans_from_sources().await;
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

async fn sync_bans_from_sources() {
    let mut merged: HashMap<String, BanEntry> = HashMap::new();
    for entry in load_local_bans().bans {
        merged.insert(entry.hwid.to_ascii_uppercase(), entry);
    }

    let mut unbans = load_local_unbans();

    if let Some(remote) = fetch_remote_bans().await {
        for entry in remote.bans {
            let key = entry.hwid.to_ascii_uppercase();
            if unbans
                .get(&key)
                .is_some_and(|&unban_ts| unban_ts >= entry.banned_at)
            {
                continue;
            }
            merged
                .entry(key)
                .and_modify(|existing| {
                    if entry.banned_at > existing.banned_at {
                        *existing = entry.clone();
                    }
                })
                .or_insert(entry);
        }
    }

    for ev in fetch_ntfy_ban_events().await {
        match ev {
            BanEvent::Ban { entry, ts } => {
                let key = entry.hwid.to_ascii_uppercase();
                let unbanned_newer = unbans.get(&key).is_some_and(|&u| u >= ts);
                if !unbanned_newer {
                    merged
                        .entry(key)
                        .and_modify(|existing| {
                            if entry.banned_at >= existing.banned_at {
                                *existing = entry.clone();
                            }
                        })
                        .or_insert(entry);
                }
            }
            BanEvent::Unban { hwid, ts } => {
                let key = hwid.to_ascii_uppercase();
                let should_remove = merged
                    .get(&key)
                    .is_none_or(|existing| ts >= existing.banned_at);
                if should_remove {
                    merged.remove(&key);
                    unbans
                        .entry(key)
                        .and_modify(|u| *u = (*u).max(ts))
                        .or_insert(ts);
                }
            }
        }
    }

    save_local_unbans(&unbans);
    let mut list = BanList {
        bans: merged.into_values().collect(),
    };
    list.bans.sort_by(|a, b| b.banned_at.cmp(&a.banned_at));
    save_local_and_apply(&list);
}

async fn fetch_remote_bans() -> Option<BanList> {
    let http = crate::launcher::state().ok()?.services.requester.http().clone();
    let url = format!("{REMOTE_BANS_URL}?t={}", now_unix_secs());
    let resp = http
        .get(url)
        .header("User-Agent", "TENJIN-CLIENT-BanCheck")
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<BanList>().await.ok()
}

#[derive(Deserialize)]
struct NtfyLine {
    #[serde(default)]
    event: String,
    #[serde(default)]
    message: String,
}

async fn fetch_ntfy_ban_events() -> Vec<BanEvent> {
    let Ok(state) = crate::launcher::state() else {
        return Vec::new();
    };
    let http = state.services.requester.http().clone();
    let Ok(resp) = http
        .get(format!("{NTFY_BANS_TOPIC}/json?poll=1&since=all"))
        .header("User-Agent", "TENJIN-CLIENT-BanCheck")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    else {
        return Vec::new();
    };
    let Ok(body) = resp.text().await else {
        return Vec::new();
    };

    let mut events = Vec::new();
    for line in body.lines() {
        if let Ok(msg) = serde_json::from_str::<NtfyLine>(line)
            && msg.event == "message"
            && let Ok(ev) = serde_json::from_str::<BanEvent>(&msg.message)
        {
            events.push(ev);
        }
    }
    events
}

async fn send_user_checkin() -> Result<(), ()> {
    let http = crate::launcher::state()
        .map_err(|_| ())?
        .services
        .requester
        .http()
        .clone();
    let payload = serde_json::to_string(&local_self_user()).map_err(|_| ())?;
    let resp = http
        .post(NTFY_USERS_TOPIC)
        .header("User-Agent", "TENJIN-CLIENT-Presence")
        .body(payload)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(|_| ())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(())
    }
}

pub async fn refresh_detected_users_now() -> Vec<DetectedUser> {
    let _ = send_user_checkin().await;
    if let Some(users) = fetch_detected_users().await {
        let _ = DETECTED_USERS.send(users.clone());
        return users;
    }
    current_detected_users()
}

async fn fetch_detected_users() -> Option<Vec<DetectedUser>> {
    let http = crate::launcher::state().ok()?.services.requester.http().clone();
    let resp = http
        .get(format!("{NTFY_USERS_TOPIC}/json?poll=1&since=all"))
        .header("User-Agent", "TENJIN-CLIENT-Users")
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    let mut by_hwid: HashMap<String, DetectedUser> = HashMap::new();
    let self_user = local_self_user();
    by_hwid.insert(self_user.hwid.to_ascii_uppercase(), self_user);

    for line in body.lines() {
        if let Ok(msg) = serde_json::from_str::<NtfyLine>(line)
            && msg.event == "message"
            && let Ok(u) = serde_json::from_str::<DetectedUser>(&msg.message)
        {
            let key = u.hwid.to_ascii_uppercase();
            by_hwid
                .entry(key)
                .and_modify(|existing| {
                    if u.last_seen >= existing.last_seen {
                        *existing = u.clone();
                    }
                })
                .or_insert(u);
        }
    }

    let mut users: Vec<DetectedUser> = by_hwid.into_values().collect();
    users.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    Some(users)
}

pub fn add_or_update_ban(entry: BanEntry) -> BanList {
    let mut unbans = load_local_unbans();
    unbans.remove(&entry.hwid.to_ascii_uppercase());
    save_local_unbans(&unbans);

    let mut list = load_local_bans();
    list.bans
        .retain(|existing| !existing.hwid.eq_ignore_ascii_case(&entry.hwid));
    list.bans.insert(0, entry);
    save_local_and_apply(&list);
    list
}

pub fn remove_ban(hwid: &str) -> BanList {
    let mut unbans = load_local_unbans();
    unbans.insert(hwid.to_ascii_uppercase(), now_unix_secs());
    save_local_unbans(&unbans);

    let mut list = load_local_bans();
    list.bans
        .retain(|existing| !existing.hwid.eq_ignore_ascii_case(hwid));
    save_local_and_apply(&list);
    list
}

fn save_local_and_apply(list: &BanList) {
    if let Some(path) = local_bans_path()
        && let Ok(json) = serde_json::to_string_pretty(list)
    {
        let _ = std::fs::write(path, json);
    }
    evaluate_and_publish(list.clone());
}

pub async fn broadcast_ban_event(entry: BanEntry) -> Result<String, String> {
    let ev = BanEvent::Ban {
        entry,
        ts: now_unix_secs(),
    };
    let res = post_ntfy_ban_event(&ev).await;
    let gh_res = publish_bans_to_github(current_ban_list()).await;
    match (res, gh_res) {
        (Ok(()), Ok(_)) => Ok("Ban synced live & pushed to GitHub.".to_owned()),
        (Ok(()), Err(_)) => Ok("Ban saved & synced live to all active clients.".to_owned()),
        (Err(e), Ok(msg)) => Ok(format!("{msg} (live relay skipped: {e})")),
        (Err(e), Err(_)) => Err(format!("Saved locally only ({e})")),
    }
}

pub async fn broadcast_unban_event(hwid: String) -> Result<String, String> {
    let ev = BanEvent::Unban {
        hwid,
        ts: now_unix_secs(),
    };
    let res = post_ntfy_ban_event(&ev).await;
    let gh_res = publish_bans_to_github(current_ban_list()).await;
    match (res, gh_res) {
        (Ok(()), Ok(_)) => Ok("Unban synced live & pushed to GitHub.".to_owned()),
        (Ok(()), Err(_)) => Ok("Unban saved & synced live to all active clients.".to_owned()),
        (Err(e), Ok(msg)) => Ok(format!("{msg} (live relay skipped: {e})")),
        (Err(e), Err(_)) => Err(format!("Unbanned locally only ({e})")),
    }
}

async fn post_ntfy_ban_event(ev: &BanEvent) -> Result<(), String> {
    let http = crate::launcher::state()
        .map_err(|e| e.to_string())?
        .services
        .requester
        .http()
        .clone();
    let payload = serde_json::to_string(ev).map_err(|e| e.to_string())?;
    let resp = http
        .post(NTFY_BANS_TOPIC)
        .header("User-Agent", "TENJIN-CLIENT-BanRelay")
        .body(payload)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

fn find_gh_executable() -> PathBuf {
    let candidates = [
        PathBuf::from(r"C:\Users\Wifies\tools\gh\bin\gh.exe"),
        PathBuf::from(r"C:\Program Files\GitHub CLI\gh.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            return c;
        }
    }
    PathBuf::from("gh")
}

/// Publishes `bans.json` to `dewabot/Tenjin-bruuh` using the local `gh` CLI if authenticated.
pub async fn publish_bans_to_github(list: BanList) -> Result<String, String> {
    let json = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(json.as_bytes());

    let http = crate::launcher::state()
        .map_err(|e| e.to_string())?
        .services
        .requester
        .http()
        .clone();

    #[derive(Deserialize)]
    struct GhFile {
        sha: String,
    }

    let current_sha = http
        .get(GITHUB_CONTENTS_API)
        .header("User-Agent", "TENJIN-CLIENT-Admin")
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()
        .and_then(|r| if r.status().is_success() { Some(r) } else { None });

    let sha = match current_sha {
        Some(resp) => resp.json::<GhFile>().await.ok().map(|f| f.sha),
        None => None,
    };

    let mut args = vec![
        "api".to_owned(),
        "--method".to_owned(),
        "PUT".to_owned(),
        "repos/dewabot/Tenjin-bruuh/contents/bans.json".to_owned(),
        "-f".to_owned(),
        "message=chore(bans): update TENJIN CLIENT ban list".to_owned(),
        "-f".to_owned(),
        format!("content={encoded}"),
        "-f".to_owned(),
        "branch=main".to_owned(),
    ];
    if let Some(sha) = sha {
        args.push("-f".to_owned());
        args.push(format!("sha={sha}"));
    }

    let gh_bin = find_gh_executable();
    let output = tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::process::Command::new(&gh_bin)
                .args(&args)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::process::Command::new(&gh_bin).args(&args).output()
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("gh CLI not found: {e}"))?;

    if output.status.success() {
        Ok("Ban list published to GitHub (live for all users).".to_owned())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(if err.is_empty() {
            "Failed to publish via gh CLI.".to_owned()
        } else {
            err
        })
    }
}
