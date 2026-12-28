use cargo_packager_updater::semver::Version;
use futures_util::StreamExt;
use oneclient_events::{Choice, EventBus, Prompt};
use uuid::Uuid;

use crate::constants::RELEASES_URL;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/dewabot/Tenjin-bruuh/releases/latest";
const PROGRESS_STEP: u64 = 256 * 1024;

pub const UPDATE_CHOICE_INSTALL: &str = "update.install";

enum UpdateAnswer {
    Install,
}

fn update_prompt(version: &str) -> Prompt<UpdateAnswer> {
    Prompt::new(
        "Update Tersedia",
        format!("Ada rilis baru (v{version}) di GitHub! Mau update Tenjin Client sekarang?"),
    )
    .option(
        Choice::primary(UPDATE_CHOICE_INSTALL, "Ayo update tenjin client"),
        UpdateAnswer::Install,
    )
    .dismiss("nanti aja lah")
}

pub fn spawn_update_check(auto_install: bool, events: EventBus) {
    tokio::spawn(async move {
        if let Err(err) = run_check(auto_install, events).await {
            tracing::warn!("update check failed: {err:#}");
        }
    });
}

/// Debug-only drives the full update prompt UX
pub fn spawn_simulated_update() {
    tokio::spawn(async move {
        if let Err(err) = run_simulated_update().await {
            tracing::warn!("simulated update failed: {err:#}");
        }
    });
}

async fn run_simulated_update() -> anyhow::Result<()> {
    let events = crate::launcher::state()?.services.events.clone();
    if events.ask(update_prompt("9999.9999.9999")).await?.is_some() {
        crate::platform::open_url(RELEASES_URL);
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(serde::Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

struct PendingRelease {
    version: Version,
    release_url: String,
    setup_url: Option<String>,
}

async fn check_github_release() -> anyhow::Result<Option<PendingRelease>> {
    let current: Version = env!("CARGO_PKG_VERSION").parse()?;
    let http = crate::launcher::state()?.services.requester.http().clone();
    let resp = http
        .get(GITHUB_LATEST_RELEASE_API)
        .header("User-Agent", "TENJIN-CLIENT-Updater")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let release: GitHubRelease = resp.json().await?;
    let cleaned = release.tag_name.trim().trim_start_matches(['v', 'V']);
    let Ok(latest) = cleaned.parse::<Version>() else {
        return Ok(None);
    };
    if latest <= current {
        return Ok(None);
    }

    let release_url = release
        .html_url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| RELEASES_URL.to_string());

    let setup_url = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .map(|a| a.browser_download_url.clone());

    Ok(Some(PendingRelease {
        version: latest,
        release_url,
        setup_url,
    }))
}

async fn run_check(auto_install: bool, events: EventBus) -> anyhow::Result<()> {
    let Some(release) = check_github_release().await? else {
        tracing::info!("no update available");
        return Ok(());
    };

    let version = release.version.to_string();
    tracing::info!("update available: {version}");

    let Some(setup_url) = release.setup_url else {
        if events.ask(update_prompt(&version)).await?.is_some() {
            crate::platform::open_url(&release.release_url);
        }
        return Ok(());
    };

    if !auto_install && events.ask(update_prompt(&version)).await?.is_none() {
        tracing::info!("user declined update {version}");
        return Ok(());
    }

    download_and_install(&version, &setup_url, &release.release_url, &events).await
}

async fn download_and_install(
    version: &str,
    setup_url: &str,
    release_url: &str,
    events: &EventBus,
) -> anyhow::Result<()> {
    let progress_id = Uuid::new_v4();
    let label = format!("Downloading TENJIN CLIENT v{version}");
    events.progress(progress_id, &label, 0, 0);

    let http = crate::launcher::state()?.services.requester.http().clone();
    let resp = http
        .get(setup_url)
        .header("User-Agent", "TENJIN-CLIENT-Updater")
        .send()
        .await?
        .error_for_status()?;

    let total = resp.content_length().unwrap_or(0);
    let temp_path = std::env::temp_dir().join(format!("tenjinclient-update-{version}.exe"));
    let mut file = tokio::fs::File::create(&temp_path).await?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_sent: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        tokio::io::AsyncWriteExt::write_all(&mut file, &bytes).await?;
        downloaded += bytes.len() as u64;
        if downloaded == bytes.len() as u64
            || (total > 0 && downloaded >= total)
            || downloaded - last_sent >= PROGRESS_STEP
        {
            last_sent = downloaded;
            events.progress(progress_id, &label, downloaded, total);
        }
    }
    tokio::io::AsyncWriteExt::flush(&mut file).await?;
    drop(file);

    events.progress(progress_id, &label, downloaded.max(1), downloaded.max(1));

    match std::process::Command::new(&temp_path)
        .args(["/P", "/NS"])
        .spawn()
    {
        Ok(_) => {
            events.finish_progress(
                progress_id,
                "Update Ready",
                format!("Installing TENJIN CLIENT v{version}..."),
            );
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            std::process::exit(0);
        }
        Err(err) => {
            events.fail_progress(
                progress_id,
                "Update Failed",
                format!("Could not run installer automatically. Download manually at {release_url}"),
            );
            return Err(err.into());
        }
    }
}

/// Debug-only shows the notify-only toast
pub fn simulate_manual_update_toast() {
    if let Ok(state) = crate::launcher::state() {
        state
            .services
            .events
            .notify("Update Tersedia")
            .body("Rilis baru tersedia di GitHub.")
            .link(RELEASES_URL)
            .send();
    }
}
