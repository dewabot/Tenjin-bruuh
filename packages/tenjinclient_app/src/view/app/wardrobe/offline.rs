use bytes::Bytes;
use freya::prelude::*;
use oneclient_core::game::offline_skin::{
    OfflineSkinEntry, clear_active_skin, delete_library_skin, list_library_skins,
    load_active_skin, set_active_skin,
};
use uuid::Uuid;

use crate::components::{
    Button, Icon, IconType, PlayerModel, ScrollArea, TextInput, dropped_skin,
};
use crate::hooks::bump_offline_skin_revision;
use crate::i18n::t;
use crate::launcher::off_ui;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

#[derive(PartialEq)]
pub(super) struct OfflineWardrobeBody {
    pub account: Uuid,
    pub username: String,
}

impl Component for OfflineWardrobeBody {
    fn render(&self) -> impl IntoElement {
        let account = self.account;
        let username = self.username.clone();

        let mut is_slim = use_state(move || {
            load_active_skin(account).is_some_and(|(_, meta)| meta.is_slim)
        });
        let mut url_input = use_state(String::new);
        let mut player_input = use_state(String::new);
        let mut busy = use_state(|| false);
        let mut status = use_state(|| None::<(bool, String)>);
        let mut library = use_state(Vec::<(OfflineSkinEntry, Vec<u8>)>::new);
        let mut refresh_tick = use_state(|| 0u64);

        use_side_effect(move || {
            let _ = *refresh_tick.read();
            spawn(async move {
                let items = off_ui(list_library_skins()).await;
                library.set(items);
            });
        });

        // Support dragging a .png skin file onto the window.
        let dropped = dropped_skin().read().clone();
        use_side_effect(move || {
            let Some(path) = dropped_skin().write().take() else {
                return;
            };
            let slim = *is_slim.peek();
            busy.set(true);
            status.set(None);
            spawn(async move {
                let res = apply_skin_from_file(account, path, slim).await;
                finish_skin_action(res, busy, status, refresh_tick);
            });
        });
        let _ = dropped;

        let on_pick_file = move |_| {
            if *busy.peek() {
                return;
            }
            let slim = *is_slim.peek();
            busy.set(true);
            status.set(None);
            spawn(async move {
                let picked = rfd::AsyncFileDialog::new()
                    .add_filter("Minecraft Skin (PNG)", &["png"])
                    .pick_file()
                    .await;
                let Some(handle) = picked else {
                    busy.set(false);
                    return;
                };
                let path = handle.path().to_path_buf();
                let res = apply_skin_from_file(account, path, slim).await;
                finish_skin_action(res, busy, status, refresh_tick);
            });
        };

        let on_apply_url = move |_| {
            if *busy.peek() {
                return;
            }
            let url = url_input.peek().trim().to_string();
            if url.is_empty() {
                status.set(Some((true, "Please enter a skin image URL.".to_string())));
                return;
            }
            let slim = *is_slim.peek();
            busy.set(true);
            status.set(None);
            spawn(async move {
                let res = apply_skin_from_url(account, url, slim).await;
                if res.is_ok() {
                    url_input.set(String::new());
                }
                finish_skin_action(res, busy, status, refresh_tick);
            });
        };

        let on_apply_player = move |_| {
            if *busy.peek() {
                return;
            }
            let target = player_input.peek().trim().to_string();
            if target.is_empty() {
                status.set(Some((true, "Please enter a Minecraft username.".to_string())));
                return;
            }
            busy.set(true);
            status.set(None);
            spawn(async move {
                let res = apply_skin_from_username(account, target).await;
                if res.is_ok() {
                    player_input.set(String::new());
                }
                finish_skin_action(res, busy, status, refresh_tick);
            });
        };

        let on_reset = move |_| {
            if *busy.peek() {
                return;
            }
            busy.set(true);
            status.set(None);
            spawn(async move {
                let res = off_ui(clear_active_skin(account))
                    .await
                    .map(|()| "Reset to default Steve/Alex skin.".to_string());
                finish_skin_action(res, busy, status, refresh_tick);
            });
        };

        let on_classic = move |_| toggle_slim_model(account, false, is_slim, refresh_tick, status);
        let on_slim = move |_| toggle_slim_model(account, true, is_slim, refresh_tick, status);

        let is_busy = *busy.read();
        let slim_selected = *is_slim.read();
        let has_custom = load_active_skin(account).is_some();
        let saved = library.read().clone();
        let status_msg = status.read().clone();

        let left_panel = ScrollArea::new()
            .width(Size::flex(1.0))
            .height(Size::fill())
            .child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .padding(Gaps::new_all(24.))
                    .spacing(20.)
                    .child(
                        rect()
                            .vertical()
                            .spacing(6.)
                            .child(
                                label()
                                    .text(format!("Offline Skin — {username}"))
                                    .font_size(text_size(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text("Customize your skin for offline accounts. Applied in launcher previews and automatically in-game via resource pack.")
                                    .font_size(text_size(13.))
                                    .color(colors::fg_secondary()),
                            ),
                    )
                    .child(
                        rect()
                            .vertical()
                            .width(Size::fill())
                            .padding(Gaps::new_all(16.))
                            .spacing(14.)
                            .corner_radius(rounded(12.))
                            .background(colors::page_elevated())
                            .border(border_all_color(1., colors::component_border()))
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .cross_align(Alignment::Center)
                                    .main_align(Alignment::SpaceBetween)
                                    .child(
                                        label()
                                            .text("Arm Model")
                                            .font_size(text_size(13.))
                                            .font_weight(FontWeight::SEMI_BOLD)
                                            .color(colors::fg_primary()),
                                    )
                                    .child(
                                        rect()
                                            .horizontal()
                                            .spacing(8.)
                                            .child(
                                                if !slim_selected {
                                                    Button::new().primary()
                                                } else {
                                                    Button::new().secondary()
                                                }
                                                .on_press(on_classic)
                                                .text("Classic (Wide)"),
                                            )
                                            .child(
                                                if slim_selected {
                                                    Button::new().primary()
                                                } else {
                                                    Button::new().secondary()
                                                }
                                                .on_press(on_slim)
                                                .text("Slim (Alex)"),
                                            ),
                                    ),
                            )
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .spacing(8.)
                                    .child(
                                        Button::new()
                                            .primary()
                                            .enabled(!is_busy)
                                            .on_press(on_pick_file)
                                            .child(Icon::new(IconType::Plus).size(16.))
                                            .text("Choose PNG File"),
                                    )
                                    .maybe_child(has_custom.then(|| {
                                        Button::new()
                                            .secondary()
                                            .enabled(!is_busy)
                                            .on_press(on_reset)
                                            .text("Reset to Default")
                                    })),
                            )
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .spacing(8.)
                                    .cross_align(Alignment::Center)
                                    .child(
                                        rect().width(Size::flex(1.0)).child(
                                            TextInput::new(url_input)
                                                .placeholder("https://example.com/skin.png"),
                                        ),
                                    )
                                    .child(
                                        Button::new()
                                            .secondary()
                                            .enabled(!is_busy)
                                            .on_press(on_apply_url)
                                            .text("From URL"),
                                    ),
                            )
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .spacing(8.)
                                    .cross_align(Alignment::Center)
                                    .child(
                                        rect().width(Size::flex(1.0)).child(
                                            TextInput::new(player_input)
                                                .placeholder("Copy skin from Minecraft username"),
                                        ),
                                    )
                                    .child(
                                        Button::new()
                                            .secondary()
                                            .enabled(!is_busy)
                                            .on_press(on_apply_player)
                                            .text("Fetch Player"),
                                    ),
                            )
                            .maybe_child(status_msg.map(|(is_err, msg)| {
                                label()
                                    .text(msg)
                                    .font_size(text_size(12.))
                                    .color(if is_err {
                                        colors::danger()
                                    } else {
                                        colors::fg_secondary()
                                    })
                            })),
                    )
                    .child(
                        rect()
                            .vertical()
                            .width(Size::fill())
                            .spacing(12.)
                            .child(
                                label()
                                    .text("Saved Offline Skins")
                                    .font_size(text_size(14.))
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(if saved.is_empty() {
                                label()
                                    .text("No saved skins yet. Upload a PNG, paste a URL, or fetch a player skin above.")
                                    .font_size(text_size(12.))
                                    .color(colors::fg_secondary())
                                    .into_element()
                            } else {
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(8.)
                                    .children(saved.into_iter().map(|(entry, png)| {
                                        let entry_name = entry.name.clone();
                                        let entry_slim = entry.is_slim;
                                        let png_wear = png.clone();
                                        let name_wear = entry.name.clone();
                                        let id_del = entry.id.clone();

                                        rect()
                                            .horizontal()
                                            .width(Size::fill())
                                            .padding(Gaps::new_all(12.))
                                            .spacing(12.)
                                            .cross_align(Alignment::Center)
                                            .main_align(Alignment::SpaceBetween)
                                            .corner_radius(rounded(10.))
                                            .background(colors::page_elevated())
                                            .border(border_all_color(1., colors::component_border()))
                                            .child(
                                                rect()
                                                    .vertical()
                                                    .spacing(2.)
                                                    .child(
                                                        label()
                                                            .text(entry_name)
                                                            .font_size(text_size(13.))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .color(colors::fg_primary()),
                                                    )
                                                    .child(
                                                        label()
                                                            .text(if entry_slim {
                                                                "Slim (Alex)"
                                                            } else {
                                                                "Classic (Wide)"
                                                            })
                                                            .font_size(text_size(11.))
                                                            .color(colors::fg_secondary()),
                                                    ),
                                            )
                                            .child(
                                                rect()
                                                    .horizontal()
                                                    .spacing(8.)
                                                    .child(
                                                        Button::new()
                                                            .primary()
                                                            .enabled(!is_busy)
                                                            .on_press(move |_| {
                                                                let png = png_wear.clone();
                                                                let name = name_wear.clone();
                                                                is_slim.set(entry_slim);
                                                                busy.set(true);
                                                                spawn(async move {
                                                                    let res = off_ui(async move {
                                                                        set_active_skin(
                                                                            account,
                                                                            &png,
                                                                            entry_slim,
                                                                            Some(&name),
                                                                        )
                                                                        .await
                                                                    })
                                                                    .await
                                                                    .map(|e| format!("Equipped {}.", e.name));
                                                                    finish_skin_action(
                                                                        res,
                                                                        busy,
                                                                        status,
                                                                        refresh_tick,
                                                                    );
                                                                });
                                                            })
                                                            .text("Wear"),
                                                    )
                                                    .child(
                                                        Button::new()
                                                            .ghost()
                                                            .enabled(!is_busy)
                                                            .on_press(move |_| {
                                                                let id = id_del.clone();
                                                                spawn(async move {
                                                                    let _ = off_ui(async move {
                                                                        delete_library_skin(&id).await
                                                                    })
                                                                    .await;
                                                                    refresh_tick.with_mut(|mut v| *v += 1);
                                                                });
                                                            })
                                                            .child(Icon::new(IconType::Trash01).size(14.)),
                                                    ),
                                            )
                                            .into_element()
                                    }))
                                    .into_element()
                            }),
                    ),
            );

        let right_panel = rect()
            .vertical()
            .width(Size::px(320.))
            .height(Size::fill())
            .padding(Gaps::new(24., 24., 24., 0.))
            .spacing(8.)
            .cross_align(Alignment::Center)
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .corner_radius(rounded(14.))
                    .background(colors::page_elevated())
                    .border(border_all_color(1., colors::component_border()))
                    .overflow(Overflow::Clip)
                    .child(
                        PlayerModel::new(account.to_string())
                            .yaw(-0.4)
                            .width(Size::fill())
                            .height(Size::fill()),
                    ),
            )
            .child(
                label()
                    .text(t("oneclient.settings.accounts.drag_to_rotate"))
                    .font_size(text_size(11.))
                    .color(colors::fg_secondary()),
            );

        let _ = Bytes::new();
        rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::fill())
            .child(left_panel)
            .child(right_panel)
    }
}

fn toggle_slim_model(
    account: Uuid,
    slim: bool,
    mut is_slim: State<bool>,
    mut refresh_tick: State<u64>,
    mut status: State<Option<(bool, String)>>,
) {
    is_slim.set(slim);
    if let Some((png, meta)) = load_active_skin(account) {
        let name = meta.name;
        spawn(async move {
            if let Ok(entry) =
                off_ui(async move { set_active_skin(account, &png, slim, name.as_deref()).await })
                    .await
            {
                bump_offline_skin_revision();
                refresh_tick.with_mut(|mut v| *v += 1);
                status.set(Some((
                    false,
                    format!(
                        "Updated {} to {} model.",
                        entry.name,
                        if slim { "Slim" } else { "Classic" }
                    ),
                )));
            }
        });
    }
}

fn finish_skin_action(
    res: Result<String, String>,
    mut busy: State<bool>,
    mut status: State<Option<(bool, String)>>,
    mut refresh_tick: State<u64>,
) {
    busy.set(false);
    match res {
        Ok(msg) => {
            bump_offline_skin_revision();
            refresh_tick.with_mut(|mut v| *v += 1);
            status.set(Some((false, msg)));
        }
        Err(err) => {
            status.set(Some((true, err)));
        }
    }
}

async fn apply_skin_from_file(
    account: Uuid,
    path: std::path::PathBuf,
    slim: bool,
) -> Result<String, String> {
    let png = tokio::fs::read(&path)
        .await
        .map_err(|err| format!("Could not read file: {err}"))?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Custom Skin")
        .to_string();
    let entry = off_ui(async move { set_active_skin(account, &png, slim, Some(&name)).await }).await?;
    Ok(format!("Equipped {}.", entry.name))
}

async fn apply_skin_from_url(account: Uuid, url: String, slim: bool) -> Result<String, String> {
    let state = crate::launcher::state().map_err(|e| e.to_string())?;
    let bytes = off_ui(async move {
        state
            .services
            .requester
            .http()
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Download failed: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Download failed: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Download failed: {e}"))
    })
    .await?;
    let entry = off_ui(async move { set_active_skin(account, &bytes, slim, Some("URL Skin")).await }).await?;
    Ok(format!("Equipped {}.", entry.name))
}

async fn apply_skin_from_username(account: Uuid, username: String) -> Result<String, String> {
    let state = crate::launcher::state().map_err(|e| e.to_string())?;
    let (png, exact, slim) = off_ui(async move {
        let requester = &state.services.requester;
        let (uuid, exact) = oneclient_mc::resolve_username(requester, &username)
            .await
            .map_err(|e| format!("Player not found: {e}"))?;
        let profile = oneclient_mc::fetch_player_profile(requester, &uuid)
            .await
            .map_err(|e| format!("Could not fetch profile: {e}"))?;
        let Some(skin_url) = profile.skin_url else {
            return Err(format!("{exact} is using a default skin."));
        };
        let bytes = requester
            .http()
            .get(&skin_url)
            .send()
            .await
            .map_err(|e| format!("Could not download skin: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Could not download skin: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Could not download skin: {e}"))?;
        Ok::<_, String>((bytes, exact, profile.is_slim))
    })
    .await?;
    let entry = off_ui(async move { set_active_skin(account, &png, slim, Some(&exact)).await }).await?;
    Ok(format!("Equipped {}'s skin.", entry.name))
}
