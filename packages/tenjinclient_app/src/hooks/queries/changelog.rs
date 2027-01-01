use freya::query::{Query, QueryCapability, UseQuery, use_query};
use oneclient_core::{ChangelogEntry, LauncherError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChangelogQuery;

impl QueryCapability for ChangelogQuery {
    type Ok = Vec<ChangelogEntry>;
    type Err = LauncherError;
    type Keys = ();

    async fn run(&self, _keys: &Self::Keys) -> Result<Self::Ok, Self::Err> {
        Ok(tenjin_changelogs())
    }
}

fn tenjin_changelogs() -> Vec<ChangelogEntry> {
    vec![
        ChangelogEntry {
            version: "2.16.17".to_owned(),
            body: "### Fixes\n- Fixed `cancelled: 1 file(s) could not be downloaded` caused by corrupted cached asset index hashes (`assets/indexes/*.json` are now validated for valid 40-char SHA-1 hashes and automatically re-downloaded if corrupted)".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.16".to_owned(),
            body: "### Packaging\n- Switched NSIS installer compression from LZMA to `zlib` to reduce false-positive ML detections (`Program:Win32/Wacapew.C!ml`)\n- Added a clean Portable `.zip` release asset alongside the NSIS installer".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.15".to_owned(),
            body: "### Improvements\n- Replaced hidden `cmd.exe` self-destruct script with native Rust cleanup + standard uninstaller to eliminate antivirus false-positive heuristics\n- Updated Windows PE metadata and built with release optimization (`opt-level = 2`, stripped symbols)".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.14".to_owned(),
            body: "### Changes\n- Removed the Developer Mode admin/ban manager and ban overlay".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.13".to_owned(),
            body: "### Features & Fixes\n- Added **Detected Users** auto-discovery list in **Developer Mode** with 1-click **Temp Ban** and **HWID Ban** buttons\n- Fixed ban persistence across app restarts and added live ban relay sync (no `gh` CLI required)".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.12".to_owned(),
            body: "### Fixes\n- Fixed crash / force close when unlocking **Developer Mode** in **Settings → Developer Options** or displaying the ban overlay (moved Freya hooks out of conditional branches)\n- Restored embedded `Poppins` and `JetBrainsMono` font assets".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.11".to_owned(),
            body: "### Features\n- Added password-protected **Developer Mode** in **Settings → Developer options**\n- Added **Temp Ban** (custom duration in hours) and **Hardware ID (HWID) Ban** management with local + GitHub ban list enforcement".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.10".to_owned(),
            body: "### Features\n- Added live **Active Users** and **Total Downloads** counter badge in the launcher footer (tracks GitHub Releases download counts and live active TENJIN CLIENT users)".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.9".to_owned(),
            body: "### Features\n- Added modpack & instance import support for **SKlauncher**, **TLauncher**, and **Dawn Launcher** under **Versions → Create / Import → Import from launcher** (auto-detected and browsable by folder)".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.8".to_owned(),
            body: "### Features\n- Added **Self-Destruct** in **Settings → Launcher settings** with two options:\n  1. **Delete completely (leave nothing behind)** — removes the app, shortcuts, and all worlds, mods, accounts, and settings\n  2. **Delete app only (keep data safe)** — removes only the app and shortcuts while keeping all data intact".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.7".to_owned(),
            body: "### Fixes\n- Fixed translation keys for the **Add Microsoft** button (`oneclient.settings.accounts.add_microsoft`) and offline username placeholder (`oneclient.settings.accounts.offline.username_placeholder`)".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.6".to_owned(),
            body: "### Features & Fixes\n- Restored optional **Add Microsoft Account** alongside **Add Offline Account** in both Settings and Onboarding — Microsoft sign-in remains completely optional\n- Removed unbundled remote language entries (`kk_KZ`, `nl_BE`) so only the 38 fully localized languages appear in **Settings → Language**".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.5".to_owned(),
            body: "### Changes\n- Replaced upstream OneClient changelogs with dedicated **TENJIN CLIENT** changelogs from the very first release\n- All changelog entries are now bundled locally and available offline".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.4".to_owned(),
            body: "### Fixes\n- Fixed game launch failing with `offline mode requires at least one Microsoft account to be signed in` — offline accounts now launch directly without requiring any Microsoft account".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.3".to_owned(),
            body: "### Features\n- Bundled 100% local translations (2,855 keys each) for all **38 languages** in **Settings → Language**, working both online and offline".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.2".to_owned(),
            body: "### Features\n- Added full **Bahasa Indonesia (`id_ID`)** translation support\n- Tested and verified live automatic updates from `v2.16.1`".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.1".to_owned(),
            body: "### Branding & Infrastructure\n- Renamed app package and folder to `tenjinclient_app` (`TENJIN CLIENT`)\n- Configured automatic GitHub Release self-updater targeting `dewabot/Tenjin-bruuh`\n- Updated Discord Rich Presence with TENJIN CLIENT Application ID (`1556283444915609711`)\n- Updated app icons, taskbar/shortcut icons, and `README.md` with TENJIN CLIENT branding".to_owned(),
        },
        ChangelogEntry {
            version: "2.16.0".to_owned(),
            body: "### Initial TENJIN CLIENT Release\n- Rebranded launcher to **TENJIN CLIENT** (*By kato nishio*)\n- Replaced Microsoft account requirement with **Offline Account** support\n- Added custom **Offline Skin** support in Wardrobe\n- Added custom TENJIN CLIENT logo, window branding, and NSIS Windows installer".to_owned(),
        },
    ]
}

pub fn use_changelog() -> UseQuery<ChangelogQuery> {
    use_query(Query::new((), ChangelogQuery))
}

pub fn changelog_entries(query: &UseQuery<ChangelogQuery>) -> Option<Vec<ChangelogEntry>> {
    super::state::settled_or_loading(query)
}

pub fn latest_changelog_version(query: &UseQuery<ChangelogQuery>) -> Option<String> {
    changelog_entries(query).and_then(|entries| entries.first().map(|entry| entry.version.clone()))
}

pub fn changelog_error(query: &UseQuery<ChangelogQuery>) -> Option<String> {
    super::state::query_error(query)
}

pub fn changelog_is_loading(query: &UseQuery<ChangelogQuery>) -> bool {
    super::state::query_is_loading(query)
}
