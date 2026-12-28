//! Instance & modpack detection for SKlauncher, TLauncher, and Dawn Launcher.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::LauncherResult;
use oneclient_common::domain::GameLoader;

use super::{ExternalDetection, ExternalInstance, ExternalLauncher, ExternalSettings};

pub fn default_roots() -> Vec<(ExternalLauncher, PathBuf)> {
    let mut roots = Vec::new();
    let Some(dirs) = directories::BaseDirs::new() else {
        return roots;
    };

    let roaming = dirs.data_dir();
    let local = dirs.data_local_dir();
    let home = dirs.home_dir();

    #[cfg(windows)]
    {
        let mc = roaming.join(".minecraft");
        if mc.join("sklauncher_profiles.json").is_file() || mc.join("sklauncher").is_dir() {
            roots.push((ExternalLauncher::SkLauncher, mc.clone()));
        }
        roots.push((ExternalLauncher::SkLauncher, roaming.join(".sklauncher")));
        roots.push((ExternalLauncher::SkLauncher, local.join("SKlauncher")));

        roots.push((ExternalLauncher::TLauncher, roaming.join(".tlauncher")));
        if mc.join("TlauncherProfiles.json").is_file()
            || mc.join("tlauncher-2.0.properties").is_file()
        {
            roots.push((ExternalLauncher::TLauncher, mc));
        }

        roots.push((ExternalLauncher::DawnLauncher, roaming.join("DawnLauncher")));
        roots.push((ExternalLauncher::DawnLauncher, roaming.join(".dawnlauncher")));
        roots.push((ExternalLauncher::DawnLauncher, local.join("DawnLauncher")));
        roots.push((ExternalLauncher::DawnLauncher, home.join("DawnLauncher")));
    }

    #[cfg(not(windows))]
    {
        let _ = (local, home);
        let mc = roaming.join("minecraft");
        if mc.join("sklauncher_profiles.json").is_file() || mc.join("sklauncher").is_dir() {
            roots.push((ExternalLauncher::SkLauncher, mc.clone()));
        }
        roots.push((ExternalLauncher::SkLauncher, roaming.join(".sklauncher")));
        roots.push((ExternalLauncher::TLauncher, roaming.join(".tlauncher")));
        if mc.join("TlauncherProfiles.json").is_file() {
            roots.push((ExternalLauncher::TLauncher, mc));
        }
        roots.push((ExternalLauncher::DawnLauncher, roaming.join("DawnLauncher")));
        roots.push((ExternalLauncher::DawnLauncher, roaming.join(".dawnlauncher")));
    }

    roots
}

pub fn looks_like_root(root: &Path) -> Option<ExternalLauncher> {
    if root.join("sklauncher_profiles.json").is_file() || root.join("sklauncher").is_dir() {
        return Some(ExternalLauncher::SkLauncher);
    }
    if root.join("TlauncherProfiles.json").is_file()
        || root.join("tlauncher-2.0.properties").is_file()
        || root
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(".tlauncher"))
    {
        return Some(ExternalLauncher::TLauncher);
    }
    if root
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().contains("dawn"))
        && (root.join("instances").is_dir()
            || root.join("modpacks").is_dir()
            || root.join("profiles").is_dir()
            || root.join(".minecraft").is_dir())
    {
        return Some(ExternalLauncher::DawnLauncher);
    }
    if root
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().contains("sklauncher"))
        && (root.join("instances").is_dir()
            || root.join("modpacks").is_dir()
            || root.join("profiles").is_dir())
    {
        return Some(ExternalLauncher::SkLauncher);
    }
    None
}

#[tracing::instrument]
pub async fn detect_at(
    launcher: ExternalLauncher,
    root: &Path,
) -> LauncherResult<Option<ExternalDetection>> {
    if !root.is_dir() {
        return Ok(None);
    }

    let mut instances = Vec::new();
    let mut seen_dirs: HashSet<PathBuf> = HashSet::new();

    // 1. Scan dedicated modpack / instance directories
    let candidate_parents = [
        root.join("modpacks"),
        root.join("instances"),
        root.join("profiles"),
        root.join("sklauncher").join("modpacks"),
        root.join("sklauncher").join("instances"),
    ];

    for parent in candidate_parents {
        if !parent.is_dir() {
            continue;
        }
        let Ok(mut entries) = tokio::fs::read_dir(&parent).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if let Some(inst) = inspect_instance_dir(launcher, &path, None).await {
                if seen_dirs.insert(canonical_or_clone(&inst.game_dir)) {
                    instances.push(inst);
                }
            }
        }
    }

    // 2. Scan profile JSON files (SKlauncher / TLauncher / Dawn Launcher)
    for profile_file in [
        "sklauncher_profiles.json",
        "TlauncherProfiles.json",
        "launcher_profiles.json",
        "profiles.json",
    ] {
        let p = root.join(profile_file);
        if p.is_file()
            && let Ok(text) = tokio::fs::read_to_string(&p).await
            && let Ok(json) = serde_json::from_str::<Value>(&text)
        {
            collect_profiles(launcher, root, &json, &mut instances, &mut seen_dirs).await;
        }
    }

    // 3. Scan `versions/` entries that contain their own `mods/` folder (common in TLauncher modpacks)
    let versions_dir = root.join("versions");
    if versions_dir.is_dir()
        && let Ok(mut entries) = tokio::fs::read_dir(&versions_dir).await
    {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            if !path.is_dir() || !path.join("mods").is_dir() {
                continue;
            }
            if let Some(inst) = inspect_instance_dir(launcher, &path, None).await {
                if seen_dirs.insert(canonical_or_clone(&inst.game_dir)) {
                    instances.push(inst);
                }
            }
        }
    }

    if instances.is_empty() {
        return Ok(None);
    }

    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(Some(ExternalDetection {
        launcher,
        root: root.to_path_buf(),
        instances,
        problem: None,
    }))
}

async fn collect_profiles(
    launcher: ExternalLauncher,
    root: &Path,
    json: &Value,
    out: &mut Vec<ExternalInstance>,
    seen: &mut HashSet<PathBuf>,
) {
    let Some(profiles) = json.get("profiles").and_then(Value::as_object) else {
        return;
    };

    for (key, profile) in profiles {
        let name = profile
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(key)
            .to_owned();

        let game_dir = profile
            .get("gameDir")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_else(|| root.to_path_buf());

        if !game_dir.is_dir() {
            continue;
        }

        // Only include profiles that actually have mods or a dedicated gameDir
        let has_dedicated_dir = profile.get("gameDir").is_some();
        if !has_dedicated_dir && !game_dir.join("mods").is_dir() {
            continue;
        }

        let version_hint = profile
            .get("lastVersionId")
            .and_then(Value::as_str)
            .map(str::to_owned);

        let Some(mut inst) = inspect_instance_dir(launcher, &game_dir, version_hint.as_deref()).await
        else {
            continue;
        };
        inst.name = name;
        if seen.insert(canonical_or_clone(&inst.game_dir)) {
            out.push(inst);
        }
    }
}

async fn inspect_instance_dir(
    launcher: ExternalLauncher,
    dir: &Path,
    version_hint: Option<&str>,
) -> Option<ExternalInstance> {
    let game_dir = if dir.join(".minecraft").is_dir()
        && !dir.join("mods").is_dir()
        && !dir.join("saves").is_dir()
    {
        dir.join(".minecraft")
    } else {
        dir.to_path_buf()
    };

    let has_content = game_dir.join("mods").is_dir()
        || game_dir.join("saves").is_dir()
        || game_dir.join("config").is_dir()
        || game_dir.join("resourcepacks").is_dir()
        || dir.join("instance.json").is_file()
        || dir.join("manifest.json").is_file()
        || dir.join("minecraftinstance.json").is_file()
        || version_hint.is_some();

    if !has_content {
        return None;
    }

    let folder_name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Instance")
        .to_owned();

    let (mc_version, loader, loader_version) =
        detect_version_and_loader(dir, &game_dir, version_hint).await;

    let icon = ["icon.png", "pack.png", "logo.png"]
        .into_iter()
        .map(|f| dir.join(f))
        .find(|p| p.is_file());

    Some(ExternalInstance {
        launcher,
        id: folder_name.clone(),
        name: folder_name,
        game_dir,
        mc_version,
        loader,
        loader_version,
        icon,
        notes: None,
        groups: Vec::new(),
        played_secs: 0,
        settings: ExternalSettings::default(),
        linked_pack: None,
        unsupported_loader: None,
        skipped_parts: Vec::new(),
    })
}

async fn detect_version_and_loader(
    instance_dir: &Path,
    game_dir: &Path,
    version_hint: Option<&str>,
) -> (String, GameLoader, Option<String>) {
    // Try CurseForge / generic manifest.json or minecraftinstance.json or instance.json
    for file in ["minecraftinstance.json", "instance.json", "manifest.json", "pack.json"] {
        let p = instance_dir.join(file);
        if !p.is_file() {
            continue;
        }
        if let Ok(text) = tokio::fs::read_to_string(&p).await
            && let Ok(json) = serde_json::from_str::<Value>(&text)
        {
            if let Some(parsed) = parse_instance_json(&json) {
                return parsed;
            }
        }
    }

    // Try version JSON inside `<dir>/<folder>.json` or `<game_dir>/versions/<ver>/<ver>.json`
    if let Some(hint) = version_hint {
        return parse_version_id(hint);
    }

    if let Some(folder_name) = instance_dir.file_name().and_then(|n| n.to_str()) {
        let ver_json = instance_dir.join(format!("{folder_name}.json"));
        if ver_json.is_file()
            && let Ok(text) = tokio::fs::read_to_string(&ver_json).await
            && let Ok(json) = serde_json::from_str::<Value>(&text)
        {
            if let Some(inherits) = json.get("inheritsFrom").and_then(Value::as_str) {
                let id = json.get("id").and_then(Value::as_str).unwrap_or(folder_name);
                let (_, loader, loader_ver) = parse_version_id(id);
                return (inherits.to_owned(), loader, loader_ver);
            }
        }

        let versions_dir = game_dir.join("versions");
        if versions_dir.is_dir()
            && let Ok(mut entries) = tokio::fs::read_dir(&versions_dir).await
            && let Ok(Some(first)) = entries.next_entry().await
            && let Some(name) = first.file_name().to_str()
        {
            return parse_version_id(name);
        }

        let parsed = parse_version_id(folder_name);
        if parsed.0 != "1.21.1" || folder_name.contains("1.21.1") {
            return parsed;
        }
    }

    ("1.20.1".to_owned(), GameLoader::Vanilla, None)
}

fn parse_instance_json(json: &Value) -> Option<(String, GameLoader, Option<String>)> {
    // minecraftinstance.json (CurseForge / Dawn)
    if let Some(base) = json.get("baseModLoader") {
        let mc = json
            .get("gameVersion")
            .and_then(Value::as_str)
            .unwrap_or("1.20.1")
            .to_owned();
        let name = base.get("name").and_then(Value::as_str).unwrap_or("");
        let (_, loader, loader_ver) = parse_version_id(name);
        return Some((mc, loader, loader_ver));
    }

    // manifest.json (CurseForge modpack)
    if let Some(mc_obj) = json.get("minecraft") {
        let mc = mc_obj
            .get("version")
            .and_then(Value::as_str)?
            .to_owned();
        let mut loader = GameLoader::Vanilla;
        let mut loader_ver = None;
        if let Some(loaders) = mc_obj.get("modLoaders").and_then(Value::as_array) {
            for entry in loaders {
                if let Some(id) = entry.get("id").and_then(Value::as_str) {
                    let (_, l, lv) = parse_version_id(id);
                    if l != GameLoader::Vanilla {
                        loader = l;
                        loader_ver = lv;
                        break;
                    }
                }
            }
        }
        return Some((mc, loader, loader_ver));
    }

    // Generic instance.json / pack.json
    let mc = json
        .get("mcVersion")
        .or_else(|| json.get("minecraftVersion"))
        .or_else(|| json.get("gameVersion"))
        .and_then(Value::as_str)?;
    let loader_str = json
        .get("loader")
        .or_else(|| json.get("modLoader"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let (_, loader, _) = parse_version_id(loader_str);
    let loader_ver = json
        .get("loaderVersion")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some((mc.to_owned(), loader, loader_ver))
}

pub fn parse_version_id(raw: &str) -> (String, GameLoader, Option<String>) {
    let lower = raw.to_ascii_lowercase();
    let loader = if lower.contains("neoforge") {
        GameLoader::NeoForge
    } else if lower.contains("forge") {
        GameLoader::Forge
    } else if lower.contains("fabric") {
        GameLoader::Fabric
    } else if lower.contains("quilt") {
        GameLoader::Quilt
    } else {
        GameLoader::Vanilla
    };

    // Extract Minecraft version token (e.g. 1.21.1, 1.20.4, 1.12.2)
    let mc_version = raw
        .split(['-', '_', ' '])
        .find(|part| {
            let mut segs = part.split('.');
            matches!(segs.next(), Some("1"))
                && segs.next().is_some_and(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty())
        })
        .unwrap_or("1.20.1")
        .to_owned();

    (mc_version, loader, None)
}

fn canonical_or_clone(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_loader_and_mc_version() {
        assert_eq!(
            parse_version_id("fabric-loader-0.16.9-1.21.1"),
            ("1.21.1".to_owned(), GameLoader::Fabric, None)
        );
        assert_eq!(
            parse_version_id("1.20.1-forge-47.3.0"),
            ("1.20.1".to_owned(), GameLoader::Forge, None)
        );
        assert_eq!(
            parse_version_id("neoforge-21.1.77-1.21.1"),
            ("1.21.1".to_owned(), GameLoader::NeoForge, None)
        );
    }

    #[tokio::test]
    async fn detects_sklauncher_modpacks_folder() {
        let dir = polyio::tempdir().await.unwrap();
        let root = dir.dir_path();
        tokio::fs::create_dir_all(root.join("sklauncher").join("modpacks").join("MyPack").join("mods"))
            .await
            .unwrap();
        tokio::fs::write(
            root.join("sklauncher")
                .join("modpacks")
                .join("MyPack")
                .join("instance.json"),
            r#"{"mcVersion":"1.20.1","loader":"fabric"}"#,
        )
        .await
        .unwrap();

        assert_eq!(looks_like_root(root), Some(ExternalLauncher::SkLauncher));
        let det = detect_at(ExternalLauncher::SkLauncher, root)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(det.instances.len(), 1);
        assert_eq!(det.instances[0].mc_version, "1.20.1");
        assert_eq!(det.instances[0].loader, GameLoader::Fabric);
    }
}
