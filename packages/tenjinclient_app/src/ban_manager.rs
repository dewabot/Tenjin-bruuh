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
const POLL_INTERVAL: Duration = Duration::from_secs(60);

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

static ACTIVE_BAN: LazyLock<watch::Sender<Option<BanEntry>>> =
    LazyLock::new(|| watch::channel(None).0);
static BAN_LIST: LazyLock<watch::Sender<BanList>> =
    LazyLock::new(|| watch::channel(BanList::default()).0);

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

    // Load local cache immediately before network check
    if let Some(path) = local_bans_path()
        && let Ok(text) = std::fs::read_to_string(path)
        && let Ok(list) = serde_json::from_str::<BanList>(&text)
    {
        evaluate_and_publish(list);
    }

    tokio::spawn(async move {
        loop {
            if let Some(remote) = fetch_remote_bans().await {
                if let Some(path) = local_bans_path()
                    && let Ok(json) = serde_json::to_string_pretty(&remote)
                {
                    let _ = std::fs::write(path, json);
                }
                evaluate_and_publish(remote);
            } else if let Some(path) = local_bans_path()
                && let Ok(text) = std::fs::read_to_string(path)
                && let Ok(list) = serde_json::from_str::<BanList>(&text)
            {
                // Re-evaluate local bans so expired temp bans lift automatically
                evaluate_and_publish(list);
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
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

pub fn add_or_update_ban(entry: BanEntry) -> BanList {
    let mut list = current_ban_list();
    list.bans
        .retain(|existing| !existing.hwid.eq_ignore_ascii_case(&entry.hwid));
    list.bans.insert(0, entry);
    save_local_and_apply(&list);
    list
}

pub fn remove_ban(hwid: &str) -> BanList {
    let mut list = current_ban_list();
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

    let output = tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::process::Command::new("gh")
                .args(&args)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::process::Command::new("gh").args(&args).output()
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
