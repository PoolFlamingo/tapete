//! **Tapete**: application startup.
//!
//! This file only assembles Tauri and registers the commands of each area (`commands/`). The logic
//! lives in its module or, if it is deterministic, in the `tapete-core` crate. 🛑 Keep it from
//! growing: in judlex `lib.rs` reached 11,865 lines.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod android;
pub mod app_icon;
pub mod archidekt;
pub mod combos;
pub mod commands;
#[cfg(test)]
mod compat_4_1;
pub mod contact;
pub mod data_folders;
pub mod deep_link;
pub mod design;
pub mod error;
pub mod file_access;
pub mod friends;
pub mod icons;
pub mod jobs;
pub mod library;
pub mod lifecycle;
pub mod logging;
pub mod net;
pub mod ocr;
pub mod open_file;
pub mod optimize;
pub mod originals;
pub mod package;
mod package_layout;
pub mod protocol;
pub mod recognize;
pub mod render;
pub mod scryfall;
pub mod sources;
pub mod state;
pub mod store;
pub mod table;
pub mod themes;
pub mod tls;
pub mod transfer;
pub mod tray;
pub mod updater;
pub mod usage;
pub mod webkit_env;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Before WebKit and before any thread: with the NVIDIA driver, Skia paints on the CPU.
    webkit_env::prepare();
    // `TAPETE_PERFIL` (debug only): several instances with their own data.
    let profile = net::profile::current();
    // Single instance: a `tapete://` link opens the first one and hands it over, and opening the app
    // again brings its window to the front (it may be hidden in the tray). It goes
    // first (the plugin asks for it) and not with `TAPETE_PERFIL`, which exists precisely to open
    // several at once.
    #[cfg(desktop)]
    let builder = if profile.is_none() {
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            deep_link::receive(app, argv);
            tray::show(app);
        }))
    } else {
        tauri::Builder::default()
    };
    #[cfg(not(desktop))]
    let builder = tauri::Builder::default();
    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // The notifications of new messages from friends (`friends/notifications.rs`).
        .plugin(tauri_plugin_notification::init())
        // Only Rust uses it (`file_access.rs`, to read and write an Android `content://`): without
        // `fs:` permissions in the capabilities.
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::AppUpdater::default());

    // What only Android does (sharing, installing an APK, keeping the screen on and fullscreen,
    // MulticastLock, opening files): our own plugin, mobile only.
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_android_extra::init());

    // Reading the QR of "Receive a deck" with the camera (`src/lib/scanner.ts`), mobile only.
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());

    // The `tapete://unirse/<code>` links (`deep_link.rs`).
    let builder = builder.plugin(tauri_plugin_deep_link::init());

    // The window starts hidden (without the white flash of the first frame) and the frontend shows
    // it when it is already painted: the saved state must not show it earlier. With a profile,
    // without saved state (the instances would overwrite each other's position).
    #[cfg(desktop)]
    let builder = if profile.is_none() {
        builder.plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(lifecycle::window_state_flags())
                .build(),
        )
    } else {
        builder
    };

    // As soon as the page has loaded, the window is shown (with its dark background, without a
    // white flash). It does not wait for the frontend to paint: WebKitGTK does not give frames
    // (`requestAnimationFrame`) to a hidden window, and then it only showed up after 3 seconds.
    #[cfg(desktop)]
    let builder = builder.on_page_load(|webview, payload| {
        if payload.event() == tauri::webview::PageLoadEvent::Finished {
            let _ = webview.window().show();
        }
    });

    // The image protocol: the preview requests every thumbnail here.
    let builder =
        builder.register_asynchronous_uri_scheme_protocol(protocol::SCHEME, protocol::handler);

    let outcome = builder
        .on_window_event(lifecycle::on_window_event)
        .setup(move |app| {
            use tauri::Manager;
            let file_paths = app.path();
            let p = profile.as_deref();
            let paths = state::Paths {
                data: net::profile::folder(&file_paths.app_data_dir()?, p),
                cache: net::profile::folder(&file_paths.app_cache_dir()?, p),
            };
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let h = app.handle().clone();
                app.deep_link().on_open_url(move |e| {
                    deep_link::receive(&h, e.urls().iter().map(|u| u.as_str().to_owned()));
                });
                // The one that opened the app, if a link opened it.
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    deep_link::receive(app.handle(), urls.iter().map(|u| u.as_str().to_owned()));
                }
                // AppImage and test runs (`pnpm tauri dev`) do not go through an installer that
                // registers the scheme: it is registered here. On Android the `AndroidManifest.xml`
                // declares it.
                #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
                if let Err(e) = app.deep_link().register_all() {
                    tracing::warn!("could not register the links: {e}");
                }
                // The handler the plugin left under the program's name up to 4.2.
                #[cfg(target_os = "linux")]
                if let Ok(data) = file_paths.data_dir() {
                    let _ = std::fs::remove_file(
                        data.join("applications/proxy-builder-handler.desktop"),
                    );
                }
            }
            logging::initialize(&net::profile::folder(&file_paths.app_log_dir()?, p));
            // The `.tapdeck` files that other apps open with this one (Android only).
            #[cfg(target_os = "android")]
            open_file::listen(app.handle());
            create_window(app, p, &paths.cache)?;
            let vault = android::vault(app.handle());
            let app_state =
                state::AppState::open_with(paths, vault.as_deref()).map_err(|e| e.to_string())?;
            // The window icon in the color of the theme that was set on closing.
            app_icon::apply_at_startup(app.handle(), &app_state);
            app.manage(app_state);
            // Friends and messages: only if the person agreed to use the server (D0).
            friends::sync_now::start(app.handle().clone());
            // The games that end are saved in the history (Phase H).
            let h = app.handle().clone();
            table::history::install(move |p| {
                let app_state = h.state::<state::AppState>();
                if let Err(e) = store::games::save(&app_state.db, &p) {
                    tracing::warn!(code = ?e.code, "could not save the game in the history");
                    return;
                }
                // The images of its replay, outside the cache (without stopping the table).
                let h2 = h.clone();
                std::thread::spawn(move || {
                    table::images::save_for_history(&h2.state::<state::AppState>(), &p.images);
                });
            });
            // The "Original" frames that this version asks for and that are not there yet.
            let app1 = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                design::original::complete(&app1.state::<state::AppState>()).await;
                // And the already downloaded packs, to the version of this app.
                design::downloadable_packs::complete(&app1.state::<state::AppState>()).await;
            });
            // In case the page never loads: after 3 seconds, it is shown anyway.
            let app2 = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if let Some(v) = app2.get_webview_window("main") {
                    if !v.is_visible().unwrap_or(true) {
                        let _ = v.show();
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::ping,
            commands::system::app_icon,
            commands::system::tray_set,
            commands::system::tray_hide,
            commands::system::tray_show,
            commands::system::tray_available,
            commands::friends::friends_state,
            commands::friends::friends_qr,
            commands::friends::friends_enable,
            commands::friends::friends_disable,
            commands::friends::friends_sync,
            commands::friends::friends_request,
            commands::friends::friends_respond,
            commands::friends::friends_remove,
            commands::friends::friends_block,
            commands::friends::friends_report,
            commands::friends::friends_new_code,
            commands::friends::friends_send,
            commands::friends::friends_invite,
            commands::friends::friends_retry,
            commands::friends::friends_conversation,
            commands::friends::friends_mark_read,
            commands::friends::friends_verify,
            commands::friends::friends_pace,
            commands::friends::friends_personal,
            commands::friends::friends_typing,
            commands::friends::friends_status_set,
            commands::friends::friends_activity,
            commands::friends::friends_texts,
            commands::friends::friends_privacy,
            commands::folders::folder_remember,
            commands::folders::folder_initial,
            commands::system::ping_error,
            commands::system::app_platform,
            commands::system::app_exit,
            commands::system::app_close_seen,
            commands::system::support_open,
            commands::system::contact_send,
            commands::system::usage_start,
            commands::system::usage_count,
            commands::system::usage_count_set,
            commands::system::app_fullscreen,
            commands::system::app_share_text,
            commands::updater::update_status,
            commands::updater::update_check,
            commands::updater::update_download,
            commands::updater::update_install,
            commands::updater::update_open_release,
            commands::decklist::parse_decklist,
            commands::decklist::deck_list_text,
            commands::decklist::deck_list_save,
            commands::layout::compute_page_plan,
            commands::library::deck_list,
            commands::library::deck_create,
            commands::library::deck_open,
            commands::library::deck_details,
            commands::library::deck_prices_warm,
            commands::library::deck_peek,
            commands::library::tag_list,
            commands::library::tag_create,
            commands::library::tag_update,
            commands::library::tag_icon_set,
            commands::library::tag_delete,
            commands::library::deck_tags_set,
            commands::library::deck_pin,
            commands::library::deck_notes_set,
            commands::library::deck_cover_set,
            commands::library::deck_lang_set,
            commands::own_cards::own_card_parse,
            commands::own_cards::own_card_read_image,
            commands::own_cards::own_card_sheet,
            commands::own_cards::own_card_summary,
            commands::own_cards::own_card_create,
            commands::own_cards::own_cards_from_list,
            commands::own_cards::own_card_write,
            commands::own_cards::own_cards_released,
            commands::own_cards::own_card_release,
            commands::library::deck_kind_set,
            commands::library::deck_experimental_set,
            commands::library::deck_experimental_get,
            commands::library::deck_kind_get,
            commands::library::deck_save,
            commands::library::deck_rename,
            commands::library::deck_duplicate,
            commands::library::deck_delete,
            commands::library::blob_import_files,
            commands::library::blob_generic_back,
            commands::library::blob_gc,
            commands::library::optimize_decks,
            commands::library::optimize_estimate,
            commands::library::optimize_start,
            commands::library::app_setting_get,
            commands::library::app_setting_set,
            commands::cards::resolve_decklist,
            commands::cards::cards_sharpen,
            commands::cards::job_cancel,
            commands::cards::card_autocomplete,
            commands::cards::card_search,
            commands::cards::card_prints,
            commands::cards::card_fetch,
            commands::cards::card_fetch_external,
            commands::cards::deck_tokens_detect,
            commands::cards::sets_list,
            commands::cards::set_cards,
            commands::cards::import_archidekt,
            commands::search::search_cards_page,
            commands::search::search_card_details,
            commands::search::search_card_rulings,
            commands::export::export_pdf,
            commands::export::export_estimate,
            commands::export::export_calibration,
            commands::export::export_cancel,
            commands::export::export_open,
            commands::export::export_reveal,
            commands::library::cache_stats,
            commands::library::cache_clear,
            commands::library::deck_export_package,
            commands::library::deck_import_package,
            commands::transfer::transfer_receive_open,
            commands::transfer::transfer_receive_state,
            commands::transfer::transfer_receive_close,
            commands::transfer::transfer_share_code,
            commands::transfer::transfer_answer_request,
            commands::transfer::transfer_respond,
            commands::transfer::transfer_receive_cancel,
            commands::transfer::transfer_name,
            commands::transfer::transfer_name_set,
            commands::transfer::transfer_nearby_search,
            commands::transfer::transfer_nearby_stop,
            commands::transfer::transfer_code_check,
            commands::transfer::transfer_send,
            commands::transfer::transfer_send_cancel,
            commands::transfer::transfer_sender_state,
            commands::transfer::transfer_sender_forget,
            commands::transfer::transfer_complete,
            commands::transfer::deck_package_info,
            commands::transfer::deck_package_save,
            commands::transfer::deck_package_share,
            commands::transfer::package_read,
            commands::transfer::package_import,
            commands::library::preset_list,
            commands::library::preset_save,
            commands::library::preset_delete,
            commands::layout::arrange_cards,
            commands::stats::deck_stats,
            commands::stats::deck_bracket_report,
            commands::stats::combo_dismiss,
            commands::stats::combo_open,
            commands::stats::combos_online,
            commands::stats::combos_online_set,
            commands::stats::deck_list_prices,
            commands::identify::ocr_ready,
            commands::identify::card_identify,
            commands::identify::card_link,
            commands::identify::card_link_external,
            commands::sources::names_index_info,
            commands::sources::names_index_download,
            commands::sources::names_index_remove,
            commands::icons::icons_collections,
            commands::icons::icons_names,
            commands::icons::icons_search,
            commands::icons::icons_data,
            commands::icons::icons_choose,
            commands::themes::themes_catalog,
            commands::themes::theme_fetch,
            commands::themes::theme_install,
            commands::themes::themes_installed,
            commands::themes::theme_remove,
            commands::themes::themes_open_community,
            commands::identify::identify_batch,
            commands::recognize::recognize_photo,
            commands::recognize::recognize_live_open,
            commands::recognize::recognize_live_close,
            commands::recognize::recognize_live_torch,
            commands::design::design_draft,
            commands::design::collection_list,
            commands::design::collection_save,
            commands::design::collection_delete,
            commands::design::fonts_list,
            commands::design::font_import,
            commands::design::font_remove,
            commands::design::packs_list,
            commands::design::pack_import,
            commands::design::pack_remove,
            commands::design::fonts_free_list,
            commands::design::font_free_download,
            commands::design::original_info,
            commands::design::original_download,
            commands::design::packs_downloadable_list,
            commands::design::packs_missing,
            commands::design::pack_downloadable_download,
            commands::design::pack_extra_use,
            commands::design::symbols_status,
            commands::design::design_register,
            commands::design::design_overlay,
            commands::design::design_fit_report,
            commands::design::design_structure,
            commands::design::design_suggest_translation,
            commands::design::design_drafts_for_deck,
            commands::design::design_complete_lang,
            commands::design::design_export_png,
            commands::design::design_save,
            commands::design::design_remove,
            commands::design::design_rerender,
            commands::card_image::card_export_image,
            commands::design::design_renumber,
            commands::design::art_from_clipboard,
            commands::design::art_from_blob,
            commands::design::art_from_scryfall,
            commands::design::art_from_card,
            commands::table::table_start,
            commands::table::table_resume,
            commands::table::table_state,
            commands::table::table_subscribe,
            commands::table::table_view,
            commands::table::table_action,
            commands::table::table_effect_reach,
            commands::table::table_subtypes,
            commands::table::table_view_as,
            commands::table::table_match,
            commands::table::table_summary,
            commands::table::deck_games,
            commands::table::all_games,
            commands::table::game_delete,
            commands::table::replay_open,
            commands::table::replay_current,
            commands::table::replay_missing_images,
            commands::table::replay_seek,
            commands::table::replay_leave,
            commands::table::table_change_deck,
            commands::table::table_next_game,
            commands::table::table_save,
            commands::table::table_leave,
            commands::table::table_card_info,
            commands::table::table_scryfall_origin,
            commands::table::table_token_for,
            commands::table::table_jace_for,
            commands::table::table_originals,
            deep_link::deep_link_pending,
            open_file::deck_file_pending,
            commands::file_access::file_share,
            commands::file_access::file_temp,
            deep_link::deep_link_invitation,
            deep_link::deep_link_friend,
            commands::table::table_sparring_card,
            commands::table::table_playmat_get,
            commands::table::table_playmat_set,
            commands::table::table_playmat_settings,
            commands::table::table_playmat_in_game,
            commands::table::table_dice_get,
            commands::table::table_dice_set,
            commands::table::table_dice_image,
            commands::table::table_lists,
            commands::table::table_list_cards,
            commands::table::deck_missing_note,
            commands::table::deck_missing_names,
            commands::table::table_list_check,
            commands::table::table_list_save,
            commands::table::table_list_delete,
            commands::net::net_identity,
            commands::net::net_identity_set,
            commands::net::net_identity_export,
            commands::net::net_identity_import,
            commands::net::net_state,
            commands::net::net_kick,
            commands::net::net_create,
            commands::net::net_join,
            commands::net::net_nickname,
            commands::net::net_host_deck,
            commands::net::net_deck,
            commands::net::net_rejoin_info,
            commands::net::net_rejoin_forget,
            commands::net::net_rejoin,
            commands::net::net_start,
            commands::net::net_leave,
            commands::net::table_ghost,
            commands::net::table_signal,
        ])
        .build(tauri::generate_context!());

    match outcome {
        Ok(app) => app.run(|_app, _event| {
            #[cfg(desktop)]
            if matches!(_event, tauri::RunEvent::Exit) {
                tray::on_exit();
            }
            // The Dock icon, with the window hidden in the tray.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } = _event
            {
                tray::show(_app);
            }
        }),
        Err(e) => {
            // Without a window there is nowhere to show it: to standard error and out.
            eprintln!("Tapete could not start: {e}");
            std::process::exit(1);
        }
    }
}

/// The main window, from its configuration (`tauri.conf.json`, which has it with `create: false`).
/// With a profile, with its own web view directory (another `localStorage`) and the profile in the
/// title.
fn create_window(
    app: &tauri::App,
    profile: Option<&str>,
    cache: &std::path::Path,
) -> tauri::Result<()> {
    let Some(cfg) = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .cloned()
    else {
        return Ok(());
    };
    let mut b = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)?;
    if let Some(p) = profile {
        b = b
            .data_directory(cache.join("webview"))
            .title(format!("{} · {p}", cfg.title));
    }
    b.build()?;
    Ok(())
}
