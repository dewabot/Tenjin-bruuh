use std::sync::atomic::{AtomicU64, Ordering};

use bytes::Bytes;
use freya::prelude::*;
use uuid::Uuid;

use crate::AppAssets;

static OFFLINE_SKIN_REV: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
struct OfflineSkinVersion(State<u64>);

pub fn bump_offline_skin_revision() {
    let next = OFFLINE_SKIN_REV.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(mut ctx) = GlobalContexts::get().try_get_context::<OfflineSkinVersion>() {
        ctx.0.set(next);
    }
}

fn use_offline_skin_revision() -> State<u64> {
    GlobalContexts::get()
        .get_context_or_insert(|| {
            OfflineSkinVersion(State::create_global(
                OFFLINE_SKIN_REV.load(Ordering::Relaxed),
            ))
        })
        .0
}

pub fn use_player_skin(uuid: String) -> (Bytes, bool) {
    let rev = use_offline_skin_revision();
    let uuid_state = use_reactive(&uuid);
    let offline_skin = use_memo(move || {
        let _ = *rev.read();
        Uuid::parse_str(&uuid_state.read())
            .ok()
            .and_then(oneclient_core::game::offline_skin::load_active_skin)
            .map(|(png, meta)| (Bytes::from(png), meta.is_slim))
    });

    let has_offline = offline_skin.read().is_some();
    let profile = super::use_player_profile(uuid.clone(), None::<String>);

    let (skin_url, is_slim) = crate::hooks::settled_or_loading(&profile)
        .map_or((None, false), |profile| (profile.skin_url, profile.is_slim));

    let skin_query = super::use_cached_image(
        if has_offline { None } else { skin_url.clone() },
        256,
    );

    let steve = use_memo(|| AppAssets::get_bytes("steve.png").unwrap_or_default());
    let alex = use_memo(|| AppAssets::get_bytes("alex.png").unwrap_or_default());

    if let Some((bytes, is_slim)) = offline_skin.read().clone() {
        return (bytes, is_slim);
    }

    let default_slim = (java_string_hash(&uuid) & 1) == 1;

    match crate::hooks::loaded_image(skin_url.as_deref(), &skin_query) {
        Some((_, bytes)) => (bytes, is_slim),
        None if default_slim => (alex.read().clone(), true),
        None => (steve.read().clone(), false),
    }
}

fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for c in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    h
}
