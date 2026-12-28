use std::path::{Path, PathBuf};

use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use oneclient_auth::MinecraftAccount;
use oneclient_common::paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{LauncherError, LauncherResult};

const PACK_FILENAME: &str = "tenjin-offline-skin.zip";
const PACK_OPTION_ENTRY: &str = "\"file/tenjin-offline-skin.zip\"";
const DEFAULT_SKIN_NAMES: [&str; 9] = [
    "steve", "alex", "ari", "efe", "kai", "makena", "noor", "sunny", "zuri",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfflineSkinMeta {
    pub is_slim: bool,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfflineSkinEntry {
    pub id: String,
    pub name: String,
    pub is_slim: bool,
}

fn active_png_path(uuid: Uuid) -> LauncherResult<PathBuf> {
    Ok(paths::offline_skins_dir()?.join(format!("{uuid}.png")))
}

fn active_meta_path(uuid: Uuid) -> LauncherResult<PathBuf> {
    Ok(paths::offline_skins_dir()?.join(format!("{uuid}.json")))
}

fn library_dir() -> LauncherResult<PathBuf> {
    Ok(paths::offline_skins_dir()?.join("library"))
}

pub fn validate_skin_png(png: &[u8]) -> Result<(), String> {
    if !png.starts_with(b"\x89PNG") {
        return Err("File must be a valid PNG image.".to_string());
    }
    let img = image::load_from_memory(png)
        .map_err(|err| format!("Could not decode PNG image: {err}"))?;
    let w = img.width();
    let h = img.height();
    let valid_dims = w >= 64 && w.is_power_of_two() && (h == w || h * 2 == w);
    if !valid_dims {
        return Err(format!(
            "Invalid Minecraft skin dimensions ({w}x{h}). Expected 64x64, 64x32, or a power-of-two HD skin."
        ));
    }
    Ok(())
}

/// Synchronously loads the active offline skin for a given account UUID, if one is set.
#[must_use]
pub fn load_active_skin(uuid: Uuid) -> Option<(Vec<u8>, OfflineSkinMeta)> {
    let png_path = active_png_path(uuid).ok()?;
    let png = std::fs::read(png_path).ok()?;
    let meta = active_meta_path(uuid)
        .ok()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|raw| serde_json::from_slice::<OfflineSkinMeta>(&raw).ok())
        .unwrap_or(OfflineSkinMeta {
            is_slim: false,
            name: None,
        });
    Some((png, meta))
}

pub async fn set_active_skin(
    uuid: Uuid,
    png: &[u8],
    is_slim: bool,
    name: Option<&str>,
) -> Result<OfflineSkinEntry, String> {
    validate_skin_png(png)?;

    let dir = paths::offline_skins_dir().map_err(|e| e.to_string())?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| e.to_string())?;

    let display_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Custom Skin")
        .chars()
        .take(64)
        .collect::<String>();

    let meta = OfflineSkinMeta {
        is_slim,
        name: Some(display_name.clone()),
    };
    let meta_bytes = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;

    let png_path = active_png_path(uuid).map_err(|e| e.to_string())?;
    let meta_path = active_meta_path(uuid).map_err(|e| e.to_string())?;
    tokio::fs::write(&png_path, png)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::write(&meta_path, &meta_bytes)
        .await
        .map_err(|e| e.to_string())?;

    // Save into shared offline skin library by content hash.
    let digest = Sha256::digest(png);
    let id: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let lib = library_dir().map_err(|e| e.to_string())?;
    tokio::fs::create_dir_all(&lib)
        .await
        .map_err(|e| e.to_string())?;

    let entry = OfflineSkinEntry {
        id: id.clone(),
        name: display_name,
        is_slim,
    };
    let entry_bytes = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
    tokio::fs::write(lib.join(format!("{id}.png")), png)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::write(lib.join(format!("{id}.json")), &entry_bytes)
        .await
        .map_err(|e| e.to_string())?;

    Ok(entry)
}

pub async fn clear_active_skin(uuid: Uuid) -> Result<(), String> {
    if let Ok(p) = active_png_path(uuid) {
        let _ = tokio::fs::remove_file(p).await;
    }
    if let Ok(p) = active_meta_path(uuid) {
        let _ = tokio::fs::remove_file(p).await;
    }
    Ok(())
}

pub async fn list_library_skins() -> Vec<(OfflineSkinEntry, Vec<u8>)> {
    let Ok(lib) = library_dir() else {
        return Vec::new();
    };
    let Ok(mut dir) = tokio::fs::read_dir(&lib).await else {
        return Vec::new();
    };
    let mut items = Vec::new();
    while let Ok(Some(entry)) = dir.next_entry().await {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = tokio::fs::read(&path).await else {
            continue;
        };
        let Ok(meta) = serde_json::from_slice::<OfflineSkinEntry>(&raw) else {
            continue;
        };
        let png_path = lib.join(format!("{}.png", meta.id));
        let Ok(png) = tokio::fs::read(png_path).await else {
            continue;
        };
        items.push((meta, png));
    }
    items.sort_by(|a, b| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()));
    items
}

pub async fn delete_library_skin(id: &str) -> Result<(), String> {
    let lib = library_dir().map_err(|e| e.to_string())?;
    let _ = tokio::fs::remove_file(lib.join(format!("{id}.png"))).await;
    let _ = tokio::fs::remove_file(lib.join(format!("{id}.json"))).await;
    Ok(())
}

/// Writes or removes `resourcepacks/tenjin-offline-skin.zip` for offline accounts
/// and enables it in `options.txt` so the custom skin renders in-game.
pub async fn sync_launch_resource_pack(
    game_dir: &Path,
    account: &MinecraftAccount,
) -> LauncherResult<()> {
    let packs_dir = game_dir.join("resourcepacks");
    let pack_path = packs_dir.join(PACK_FILENAME);

    let Some((png, _meta)) = (!account.is_microsoft())
        .then(|| load_active_skin(account.id))
        .flatten()
    else {
        let _ = tokio::fs::remove_file(&pack_path).await;
        return Ok(());
    };

    tokio::fs::create_dir_all(&packs_dir).await?;
    write_skin_pack(&pack_path, &png)
        .await
        .map_err(|e| LauncherError::from(std::io::Error::other(e)))?;
    ensure_pack_enabled_in_options(game_dir).await;
    Ok(())
}

async fn write_skin_pack(pack_path: &Path, png: &[u8]) -> Result<(), String> {
    let file = tokio::fs::File::create(pack_path)
        .await
        .map_err(|e| e.to_string())?;
    let mut writer = ZipFileWriter::with_tokio(file);

    let mcmeta = br#"{"pack":{"pack_format":15,"supported_formats":{"min_inclusive":1,"max_inclusive":99},"description":"TENJIN CLIENT Offline Skin"}}"#;
    write_zip_entry(&mut writer, "pack.mcmeta", mcmeta).await?;
    write_zip_entry(&mut writer, "assets/minecraft/textures/entity/steve.png", png).await?;
    write_zip_entry(&mut writer, "assets/minecraft/textures/entity/alex.png", png).await?;

    for variant in ["wide", "slim"] {
        for name in DEFAULT_SKIN_NAMES {
            let entry_name = format!("assets/minecraft/textures/entity/player/{variant}/{name}.png");
            write_zip_entry(&mut writer, &entry_name, png).await?;
        }
    }

    writer.close().await.map_err(|e| e.to_string())?;
    Ok(())
}

async fn write_zip_entry(
    writer: &mut ZipFileWriter<tokio::fs::File>,
    name: &str,
    data: &[u8],
) -> Result<(), String> {
    let builder = ZipEntryBuilder::new(name.to_string().into(), Compression::Stored);
    writer
        .write_entry_whole(builder, data)
        .await
        .map_err(|e| e.to_string())
}

async fn ensure_pack_enabled_in_options(game_dir: &Path) {
    let options_path = game_dir.join("options.txt");
    let content = tokio::fs::read_to_string(&options_path)
        .await
        .unwrap_or_default();

    let mut found = false;
    let mut changed = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            if let Some(rest) = line.strip_prefix("resourcePacks:") {
                found = true;
                let trimmed = rest.trim();
                if trimmed.contains(PACK_OPTION_ENTRY) {
                    return line.to_string();
                }
                changed = true;
                if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    let inner = inner.trim();
                    if inner.is_empty() {
                        return format!("resourcePacks:[{PACK_OPTION_ENTRY}]");
                    }
                    return format!("resourcePacks:[{inner},{PACK_OPTION_ENTRY}]");
                }
                return format!("resourcePacks:[\"vanilla\",{PACK_OPTION_ENTRY}]");
            }
            line.to_string()
        })
        .collect();

    if !found {
        lines.push(format!("resourcePacks:[\"vanilla\",{PACK_OPTION_ENTRY}]"));
        changed = true;
    }

    if changed {
        let mut out = lines.join("\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        if let Err(err) = tokio::fs::write(&options_path, out).await {
            tracing::warn!(error = %err, "failed to enable offline skin pack in options.txt");
        }
    }
}
