use cargo_packager_updater::semver::Version;
use oneclient_events::{Choice, EventBus, Prompt};

use crate::constants::RELEASES_URL;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/dewabot/Huh-/releases/latest";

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

pub fn spawn_update_check(_auto_install: bool, events: EventBus) {
    tokio::spawn(async move {
        if let Err(err) = run_check(events).await {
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
struct GitHubRelease {
    tag_name: String,
    html_url: Option<String>,
}

async fn check_github_release() -> anyhow::Result<Option<(Version, String)>> {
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
    if latest > current {
        let url = release
            .html_url
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| RELEASES_URL.to_string());
        Ok(Some((latest, url)))
    } else {
        Ok(None)
    }
}

async fn run_check(events: EventBus) -> anyhow::Result<()> {
    let Some((version, release_url)) = check_github_release().await? else {
        tracing::info!("no update available");
        return Ok(());
    };

    tracing::info!("update available: {version}");

    if events.ask(update_prompt(&version.to_string())).await?.is_some() {
        crate::platform::open_url(&release_url);
    } else {
        tracing::info!("user declined update {version}");
    }

    Ok(())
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
