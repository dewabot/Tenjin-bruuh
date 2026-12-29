use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::watch;

const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/dewabot/Tenjin-bruuh/releases?per_page=100";
const ABACUS_BASE: &str = "https://abacus.jasoncameron.dev";
const BUCKET_SECS: u64 = 300; // 5-minute live presence window
const POLL_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommunityStats {
    pub downloads: Option<u64>,
    pub active_users: Option<u64>,
}

static STATS: LazyLock<watch::Sender<CommunityStats>> =
    LazyLock::new(|| watch::channel(CommunityStats::default()).0);

pub fn subscribe() -> watch::Receiver<CommunityStats> {
    STATS.subscribe()
}

pub fn current() -> CommunityStats {
    *STATS.borrow()
}

pub fn spawn_stats_tracker() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    tokio::spawn(async move {
        let mut last_bucket: Option<u64> = None;
        let mut last_downloads_fetch: u64 = 0;
        let mut cached_downloads: Option<u64> = None;

        loop {
            let now_secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            if now_secs.saturating_sub(last_downloads_fetch) >= 180 || cached_downloads.is_none() {
                if let Some(total) = fetch_github_downloads().await {
                    cached_downloads = Some(total);
                    last_downloads_fetch = now_secs;
                }
            }

            let bucket = now_secs / BUCKET_SECS;
            let active = if last_bucket != Some(bucket) {
                let res = fetch_abacus("hit", bucket).await;
                if res.is_some() {
                    last_bucket = Some(bucket);
                }
                res
            } else {
                fetch_abacus("get", bucket).await
            };

            let next = CommunityStats {
                downloads: cached_downloads,
                active_users: active.map(|n| n.max(1)).or_else(|| current().active_users),
            };
            let _ = STATS.send(next);

            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

#[derive(serde::Deserialize)]
struct GitHubAsset {
    #[serde(default)]
    download_count: u64,
}

#[derive(serde::Deserialize)]
struct GitHubRelease {
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

async fn fetch_github_downloads() -> Option<u64> {
    let http = crate::launcher::state().ok()?.services.requester.http().clone();
    let resp = http
        .get(GITHUB_RELEASES_API)
        .header("User-Agent", "TENJIN-CLIENT-Stats")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let releases: Vec<GitHubRelease> = resp.json().await.ok()?;
    let total = releases
        .into_iter()
        .flat_map(|r| r.assets)
        .map(|a| a.download_count)
        .sum();
    Some(total)
}

#[derive(serde::Deserialize)]
struct AbacusResponse {
    value: u64,
}

async fn fetch_abacus(action: &str, bucket: u64) -> Option<u64> {
    let http = crate::launcher::state().ok()?.services.requester.http().clone();
    let url = format!("{ABACUS_BASE}/{action}/tenjin-client-live/online_{bucket}");
    let resp = http
        .get(url)
        .header("User-Agent", "TENJIN-CLIENT-Stats")
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: AbacusResponse = resp.json().await.ok()?;
    Some(body.value)
}
