use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_core::settings::{DEFAULT_LIVE_LOG_LINES, LauncherSettings};

use super::settings_page;
use crate::Route;
use crate::ban_manager::{
    self, BanEntry, BanKind, DEVELOPER_PASSWORD, hardware_id, now_unix_secs,
};
use crate::components::{Button, Icon, IconType, TextInput, link_button, toggle, validate_number};
use crate::hooks::{
    BROWSER_COMPAT_DEFAULT, use_browser_compat, use_dispatch, use_settings_snapshot,
};
use crate::i18n::{t, tf};
use crate::layout::SearchItem;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::app::settings::{resettable, section_header, settings_row};
use crate::view::console::open_log_console;

#[derive(PartialEq)]
pub struct SettingsDeveloper;

impl Component for SettingsDeveloper {
    fn render(&self) -> impl IntoElement {
        let settings = use_settings_snapshot().settings;
        let defaults = LauncherSettings::default();
        let dispatch = use_dispatch();
        let lines_dispatch = dispatch.clone();
        let nightly_dispatch = dispatch.clone();

        let log_debug = use_state({
            let v = settings.log_debug;
            move || v
        });

        let hide_title_bar_buttons = use_state({
            let v = settings.hide_title_bar_buttons;
            move || v
        });

        let mut first = use_state(|| true);
        use_side_effect(move || {
            let debug = *log_debug.read();
            let hide_buttons = *hide_title_bar_buttons.read();
            if *first.peek() {
                first.set(false);
                return;
            }
            dispatch.edit_settings(|settings| {
                settings.log_debug = debug;
                settings.hide_title_bar_buttons = hide_buttons;
            });
        });

        let log_lines = use_state({
            let v = settings.live_log_lines.to_string();
            move || v
        });
        let mut first_lines = use_state(|| true);
        use_side_effect(move || {
            let raw = log_lines.read().clone();
            if *first_lines.peek() {
                first_lines.set(false);
                return;
            }
            let Ok(lines) = raw.trim().parse::<u32>() else {
                return;
            };
            lines_dispatch.edit_settings(|settings| settings.live_log_lines = lines as usize);
        });

        let nightly_bundles = use_state({
            let v = settings.nightly_bundles;
            move || v
        });
        let mut first_nightly = use_state(|| true);
        use_side_effect(move || {
            let enabled = *nightly_bundles.read();
            if *first_nightly.peek() {
                first_nightly.set(false);
                return;
            }
            nightly_dispatch.set_nightly_bundles(enabled);
        });

        let browser_compat = use_browser_compat();

        let dev_unlocked = use_state(|| false);
        let dev_password = use_state(String::new);
        let dev_pw_error = use_state(|| false);

        settings_page()
            .child(section_header(t(
                "oneclient.settings.developer.section.admin",
            )))
            .child(developer_ban_section(dev_unlocked, dev_password, dev_pw_error))
            .child(section_header(t(
                "oneclient.settings.developer.section.browser",
            )))
            .child(settings_row(
                IconType::SearchMd,
                t("oneclient.settings.developer.compat_only.title"),
                t("oneclient.settings.developer.compat_only.description"),
                resettable(
                    toggle(browser_compat),
                    browser_compat,
                    BROWSER_COMPAT_DEFAULT,
                ),
            ))
            .child(section_header(t(
                "oneclient.settings.developer.section.dev_tools",
            )))
            .child(settings_row(
                IconType::Sliders04,
                t("oneclient.settings.developer.log_debug.title"),
                t("oneclient.settings.developer.log_debug.description"),
                resettable(toggle(log_debug), log_debug, defaults.log_debug),
            ))
            .child(settings_row(
                IconType::Terminal,
                t("oneclient.settings.developer.live_log_lines.title"),
                t("oneclient.settings.developer.live_log_lines.description"),
                resettable(
                    TextInput::new(log_lines)
                        .placeholder(DEFAULT_LIVE_LOG_LINES.to_string())
                        .on_validate(validate_number)
                        .text_align(TextAlign::Center)
                        .width(Size::px(110.)),
                    log_lines,
                    defaults.live_log_lines.to_string(),
                ),
            ))
            .child(settings_row(
                IconType::Sliders04,
                t("oneclient.settings.developer.nightly_bundles.title"),
                t("oneclient.settings.developer.nightly_bundles.description"),
                resettable(
                    toggle(nightly_bundles),
                    nightly_bundles,
                    defaults.nightly_bundles,
                ),
            ))
            .child(settings_row(
                IconType::X,
                t("oneclient.settings.developer.hide_title_bar_buttons.title"),
                t("oneclient.settings.developer.hide_title_bar_buttons.description"),
                resettable(
                    toggle(hide_title_bar_buttons),
                    hide_title_bar_buttons,
                    defaults.hide_title_bar_buttons,
                ),
            ))
            .child(settings_row(
                IconType::Terminal,
                t("oneclient.settings.developer.log_console.title"),
                t("oneclient.settings.developer.log_console.description"),
                link_button().on_press(move |_| open_log_console()),
            ))
            .child(settings_row(
                IconType::CodeSnippet02,
                t("oneclient.settings.developer.debug_page.title"),
                t("oneclient.settings.developer.debug_page.description"),
                link_button().on_press(move |_| {
                    let _ = RouterContext::get().push(Route::Debug {});
                }),
            ))
            .into_element()
    }
}

fn developer_ban_section(
    mut unlocked: State<bool>,
    mut password: State<String>,
    mut pw_error: State<bool>,
) -> Element {
    let mut target_hwid = use_state(String::new);
    let mut target_label = use_state(String::new);
    let mut ban_reason = use_state(String::new);
    let mut is_temp = use_state(|| true);
    let temp_hours = use_state(|| "24".to_owned());
    let mut status_msg = use_state(|| None::<String>);

    let mut ban_list = use_state(ban_manager::current_ban_list);
    let mut detected_users = use_state(ban_manager::current_detected_users);
    use_hook(move || {
        ban_manager::spawn_ban_checker();
        let mut rx = ban_manager::subscribe_ban_list();
        spawn(async move {
            while rx.changed().await.is_ok() {
                ban_list.set(rx.borrow_and_update().clone());
            }
        });
        let mut users_rx = ban_manager::subscribe_detected_users();
        spawn(async move {
            while users_rx.changed().await.is_ok() {
                detected_users.set(users_rx.borrow_and_update().clone());
            }
        });
        spawn(async move {
            let users = ban_manager::refresh_detected_users_now().await;
            detected_users.set(users);
        });
    });

    if !*unlocked.read() {
        let on_unlock = move |_| {
            if password.peek().trim() == DEVELOPER_PASSWORD {
                unlocked.set(true);
                pw_error.set(false);
                password.set(String::new());
            } else {
                pw_error.set(true);
            }
        };

        return rect()
            .vertical()
            .width(Size::fill())
            .padding(Gaps::new_all(16.))
            .spacing(12.)
            .corner_radius(rounded(10.))
            .background(colors::page_elevated())
            .border(border_all_color(1., colors::component_border()))
            .child(
                rect()
                    .horizontal()
                    .spacing(8.)
                    .cross_align(Alignment::Center)
                    .child(
                        Icon::new(IconType::Sliders04)
                            .size(16.)
                            .color(colors::fg_primary()),
                    )
                    .child(
                        label()
                            .text(t("oneclient.settings.developer.admin.locked_title"))
                            .font_size(text_size(14.))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .color(colors::fg_primary()),
                    ),
            )
            .child(
                label()
                    .text(t("oneclient.settings.developer.admin.locked_desc"))
                    .font_size(text_size(12.))
                    .color(colors::fg_secondary()),
            )
            .child(
                rect()
                    .horizontal()
                    .spacing(8.)
                    .cross_align(Alignment::Center)
                    .child(
                        TextInput::new(password)
                            .placeholder(t("oneclient.settings.developer.admin.password_placeholder"))
                            .width(Size::px(240.)),
                    )
                    .child(
                        Button::new()
                            .primary()
                            .on_press(on_unlock)
                            .text(t("oneclient.settings.developer.admin.unlock")),
                    ),
            )
            .maybe_child(pw_error.read().then(|| {
                label()
                    .text(t("oneclient.settings.developer.admin.wrong_password"))
                    .font_size(text_size(12.))
                    .color(colors::danger())
            }))
            .into_element();
    }

    let my_hwid = hardware_id().to_owned();
    let my_hwid_copy = my_hwid.clone();
    let my_hwid_fill = my_hwid.clone();

    let on_ban = move |_| {
        let hwid = target_hwid.peek().trim().to_owned();
        if hwid.is_empty() {
            status_msg.set(Some("Enter a target Hardware ID (e.g. TJ-...)".to_owned()));
            return;
        }
        let now = now_unix_secs();
        let kind = if *is_temp.peek() {
            let hours = temp_hours.peek().trim().parse::<u64>().unwrap_or(24).max(1);
            BanKind::Temp {
                expires_at: now + hours * 3600,
            }
        } else {
            BanKind::Hwid
        };
        let entry = BanEntry {
            hwid,
            label: target_label.peek().trim().to_owned(),
            kind,
            reason: ban_reason.peek().trim().to_owned(),
            banned_at: now,
        };
        let _updated = ban_manager::add_or_update_ban(entry.clone());
        target_hwid.set(String::new());
        target_label.set(String::new());
        ban_reason.set(String::new());
        status_msg.set(Some("Ban applied. Syncing live...".to_owned()));
        spawn(async move {
            match ban_manager::broadcast_ban_event(entry).await {
                Ok(msg) => status_msg.set(Some(msg)),
                Err(err) => status_msg.set(Some(err)),
            }
        });
    };

    let on_publish = move |_| {
        let current = ban_manager::current_ban_list();
        status_msg.set(Some("Publishing ban list to GitHub...".to_owned()));
        spawn(async move {
            match ban_manager::publish_bans_to_github(current).await {
                Ok(msg) => status_msg.set(Some(msg)),
                Err(err) => status_msg.set(Some(format!("GitHub sync failed: {err}"))),
            }
        });
    };

    let current_bans = ban_list.read().bans.clone();
    let users_list = detected_users.read().clone();
    let temp_selected = *is_temp.read();

    rect()
        .vertical()
        .width(Size::fill())
        .padding(Gaps::new_all(16.))
        .spacing(12.)
        .corner_radius(rounded(10.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(
                    label()
                        .text(t("oneclient.settings.developer.admin.unlocked_title"))
                        .font_size(text_size(15.))
                        .font_weight(FontWeight::SEMI_BOLD)
                        .color(colors::fg_primary()),
                    )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| unlocked.set(false))
                        .text(t("oneclient.settings.developer.admin.lock")),
                ),
        )
        .child(
            rect()
                .horizontal()
                .spacing(8.)
                .cross_align(Alignment::Center)
                .child(
                    label()
                        .text(format!("Your HWID: {my_hwid}"))
                        .font_size(text_size(12.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            let _ = crate::platform::copy_text(&my_hwid_copy);
                        })
                        .text(t("oneclient.common.copy")),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            target_hwid.set(my_hwid_fill.clone());
                        })
                        .text("Use this HWID"),
                ),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .spacing(8.)
                .child(
                    TextInput::new(target_hwid)
                        .placeholder("Target Hardware ID (TJ-...)")
                        .width(Size::flex(1.2)),
                )
                .child(
                    TextInput::new(target_label)
                        .placeholder("Username / Note (optional)")
                        .width(Size::flex(1.0)),
                ),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .spacing(8.)
                .cross_align(Alignment::Center)
                .child(
                    if temp_selected {
                        Button::new().primary()
                    } else {
                        Button::new().secondary()
                    }
                    .on_press(move |_| is_temp.set(true))
                    .text(t("oneclient.settings.developer.admin.temp_ban")),
                )
                .child(
                    if !temp_selected {
                        Button::new().danger()
                    } else {
                        Button::new().secondary()
                    }
                    .on_press(move |_| is_temp.set(false))
                    .text(t("oneclient.settings.developer.admin.hwid_ban")),
                )
                .maybe_child(temp_selected.then(|| {
                    TextInput::new(temp_hours)
                        .placeholder("Hours")
                        .on_validate(validate_number)
                        .width(Size::px(90.))
                }))
                .maybe_child(temp_selected.then(|| {
                    label()
                        .text("hours")
                        .font_size(text_size(12.))
                        .color(colors::fg_secondary())
                })),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .spacing(8.)
                .child(
                    TextInput::new(ban_reason)
                        .placeholder("Ban reason (optional)")
                        .width(Size::flex(1.0)),
                )
                .child(
                    Button::new()
                        .danger()
                        .on_press(on_ban)
                        .child(Icon::new(IconType::AlertTriangle).size(15.))
                        .text(t("oneclient.settings.developer.admin.apply_ban")),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(on_publish)
                        .text("Publish to GitHub"),
                ),
        )
        .maybe_child(status_msg.read().as_ref().map(|msg| {
            label()
                .text(msg.clone())
                .font_size(text_size(12.))
                .color(colors::fg_secondary())
        }))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(
                    label()
                        .text(format!("DETECTED USERS ({})", users_list.len()))
                        .font_size(text_size(12.))
                        .font_weight(FontWeight::SEMI_BOLD)
                        .color(colors::fg_primary()),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            spawn(async move {
                                let users = ban_manager::refresh_detected_users_now().await;
                                detected_users.set(users);
                            });
                        })
                        .text(t("oneclient.common.refresh")),
                ),
        )
        .children(users_list.into_iter().map(|user| {
            let is_self = user.hwid.eq_ignore_ascii_case(&my_hwid);
            let hwid_temp = user.hwid.clone();
            let user_temp = user.username.clone();
            let hwid_perm = user.hwid.clone();
            let user_perm = user.username.clone();
            let tag = if is_self { " (This PC)" } else { "" };
            let already_banned = current_bans
                .iter()
                .any(|b| b.hwid.eq_ignore_ascii_case(&user.hwid));

            rect()
                .horizontal()
                .width(Size::fill())
                .padding(Gaps::new_symmetric(8., 12.))
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .corner_radius(rounded(8.))
                .background(colors::component_bg())
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text(format!("{}{}  •  v{}", user.username, tag, user.version))
                                .font_size(text_size(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(user.hwid.clone())
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(
                    rect()
                        .horizontal()
                        .spacing(6.)
                        .child(
                            Button::new()
                                .secondary()
                                .enabled(!already_banned)
                                .on_press(move |_| {
                                    let now = now_unix_secs();
                                    let hours = temp_hours.peek().trim().parse::<u64>().unwrap_or(24).max(1);
                                    let entry = BanEntry {
                                        hwid: hwid_temp.clone(),
                                        label: user_temp.clone(),
                                        kind: BanKind::Temp {
                                            expires_at: now + hours * 3600,
                                        },
                                        reason: ban_reason.peek().trim().to_owned(),
                                        banned_at: now,
                                    };
                                    let _ = ban_manager::add_or_update_ban(entry.clone());
                                    status_msg.set(Some(format!("Temp banned {}. Syncing live...", user_temp)));
                                    spawn(async move {
                                        match ban_manager::broadcast_ban_event(entry).await {
                                            Ok(msg) => status_msg.set(Some(msg)),
                                            Err(err) => status_msg.set(Some(err)),
                                        }
                                    });
                                })
                                .text("Temp Ban"),
                        )
                        .child(
                            Button::new()
                                .danger()
                                .enabled(!already_banned)
                                .on_press(move |_| {
                                    let now = now_unix_secs();
                                    let entry = BanEntry {
                                        hwid: hwid_perm.clone(),
                                        label: user_perm.clone(),
                                        kind: BanKind::Hwid,
                                        reason: ban_reason.peek().trim().to_owned(),
                                        banned_at: now,
                                    };
                                    let _ = ban_manager::add_or_update_ban(entry.clone());
                                    status_msg.set(Some(format!("HWID banned {}. Syncing live...", user_perm)));
                                    spawn(async move {
                                        match ban_manager::broadcast_ban_event(entry).await {
                                            Ok(msg) => status_msg.set(Some(msg)),
                                            Err(err) => status_msg.set(Some(err)),
                                        }
                                    });
                                })
                                .text(if already_banned { "Banned" } else { "HWID Ban" }),
                        ),
                )
                .into_element()
        }))
        .child(
            label()
                .text(tf(
                    "oneclient.settings.developer.admin.active_bans",
                    &[&current_bans.len().to_string()],
                ))
                .font_size(text_size(12.))
                .font_weight(FontWeight::SEMI_BOLD)
                .color(colors::fg_primary()),
        )
        .children(current_bans.into_iter().map(|entry| {
            let hwid_for_unban = entry.hwid.clone();
            let kind_text = match entry.kind {
                BanKind::Hwid => "HWID Ban (Permanent)".to_owned(),
                BanKind::Temp { expires_at } => {
                    let rem = expires_at.saturating_sub(now_unix_secs());
                    if rem == 0 {
                        "Temp Ban (Expired)".to_owned()
                    } else {
                        let hrs = rem / 3600;
                        let mins = (rem % 3600) / 60;
                        format!("Temp Ban ({hrs}h {mins}m left)")
                    }
                }
            };
            let title = if entry.label.is_empty() {
                format!("{} — {}", entry.hwid, kind_text)
            } else {
                format!("{} ({}) — {}", entry.label, entry.hwid, kind_text)
            };

            rect()
                .horizontal()
                .width(Size::fill())
                .padding(Gaps::new_symmetric(8., 12.))
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .corner_radius(rounded(8.))
                .background(colors::component_bg())
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text(title)
                                .font_size(text_size(12.))
                                .color(colors::fg_primary()),
                        )
                        .maybe_child((!entry.reason.is_empty()).then(|| {
                            label()
                                .text(format!("Reason: {}", entry.reason))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary())
                        })),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            let hwid = hwid_for_unban.clone();
                            let _ = ban_manager::remove_ban(&hwid);
                            status_msg.set(Some("Unbanned. Syncing live...".to_owned()));
                            spawn(async move {
                                match ban_manager::broadcast_unban_event(hwid).await {
                                    Ok(msg) => status_msg.set(Some(msg)),
                                    Err(err) => status_msg.set(Some(err)),
                                }
                            });
                        })
                        .text(t("oneclient.settings.developer.admin.unban")),
                )
                .into_element()
        }))
        .into_element()
}

inventory::submit! {
    SearchItem {
        id: "developer.compat_only",
        icon: IconType::SearchMd,
        title: "oneclient.settings.developer.compat_only.title",
        description: "oneclient.layout.search.developer.compat_only.description",
        keywords: &["browser", "compat", "filter"],
        route: Route::SettingsDeveloper {},
    }
}

inventory::submit! {
    SearchItem {
        id: "developer.log_debug",
        icon: IconType::Terminal,
        title: "oneclient.settings.developer.log_debug.title",
        description: "oneclient.layout.search.developer.log_debug.description",
        keywords: &["debug", "logs", "logging"],
        route: Route::SettingsDeveloper {},
    }
}

inventory::submit! {
    SearchItem {
        id: "developer.live_log_lines",
        icon: IconType::Terminal,
        title: "oneclient.settings.developer.live_log_lines.title",
        description: "oneclient.settings.developer.live_log_lines.description",
        keywords: &["log", "memory", "lines", "ram", "game log"],
        route: Route::SettingsDeveloper {},
    }
}

inventory::submit! {
    SearchItem {
        id: "developer.nightly_bundles",
        icon: IconType::Sliders04,
        title: "oneclient.settings.developer.nightly_bundles.title",
        description: "oneclient.layout.search.developer.nightly_bundles.description",
        keywords: &["nightly", "stable", "bundles", "channel", "datastorage"],
        route: Route::SettingsDeveloper {},
    }
}

inventory::submit! {
    SearchItem {
        id: "developer.hide_title_bar_buttons",
        icon: IconType::X,
        title: "oneclient.settings.developer.hide_title_bar_buttons.title",
        description: "oneclient.settings.developer.hide_title_bar_buttons.description",
        keywords: &["window", "buttons", "titlebar", "minimize", "close", "tiling"],
        route: Route::SettingsDeveloper {},
    }
}

inventory::submit! {
    SearchItem {
        id: "developer.debug_page",
        icon: IconType::CodeSnippet02,
        title: "oneclient.settings.developer.debug_page.title",
        description: "oneclient.layout.search.developer.debug_page.description",
        keywords: &["debug", "page", "devtools", "developer"],
        route: Route::SettingsDeveloper {},
    }
}

inventory::submit! {
    SearchItem {
        id: "developer.log_console",
        icon: IconType::Terminal,
        title: "oneclient.settings.developer.log_console.title",
        description: "oneclient.settings.developer.log_console.description",
        keywords: &["log", "console", "logs", "output"],
        route: Route::SettingsDeveloper {},
    }
}
