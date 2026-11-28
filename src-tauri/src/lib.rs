//! **Tapete** — arranque de la aplicación.
//!
//! Este fichero solo monta Tauri y registra los comandos de cada área
//! (`commands/`). La lógica vive en su módulo o, si es determinista, en el
//! crate `proxy-core`. 🛑 Que no crezca: en judlex el `lib.rs` llegó a las
//! 11.865 líneas.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod abrir;
pub mod actualizar;
pub mod amigos;
pub mod android;
pub mod archidekt;
pub mod biblioteca;
pub mod ciclo;
pub mod commands;
pub mod diseno;
pub mod enlace;
pub mod error;
pub mod fichero;
pub mod fuentes;
pub mod icono;
pub mod iconos;
pub mod jobs;
pub mod mesa;
pub mod ocr;
pub mod optimizar;
pub mod originales;
pub mod package;
pub mod pasar;
pub mod protocol;
pub mod reconocer;
pub mod red;
pub mod registro;
pub mod render;
pub mod scryfall;
pub mod state;
pub mod store;
pub mod temas;
pub mod tls;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `PB_PERFIL` (solo en debug): varias instancias con sus propios datos.
    let perfil = red::perfil::actual();
    // Una sola instancia: un enlace `proxybuilder://` abre la primera y se
    // lo pasa. Va la primera (lo pide el plugin) y no con `PB_PERFIL`, que
    // existe justo para abrir varias a la vez.
    #[cfg(desktop)]
    let constructor = if perfil.is_none() {
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            enlace::recibir(app, argv);
        }))
    } else {
        tauri::Builder::default()
    };
    #[cfg(not(desktop))]
    let constructor = tauri::Builder::default();
    let constructor = constructor
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // Los avisos de mensajes nuevos de amigos (`amigos/avisar.rs`).
        .plugin(tauri_plugin_notification::init())
        // Solo lo usa Rust (`fichero.rs`, para leer y escribir un `content://`
        // de Android): sin permisos `fs:` en las capacidades.
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(actualizar::Actualizador::default());

    // Lo que solo hace Android (compartir, instalar un APK, pantalla encendida y
    // completa, MulticastLock, abrir ficheros): el plugin propio, solo en móvil.
    #[cfg(mobile)]
    let constructor = constructor.plugin(tauri_plugin_android_extra::init());

    // Leer el QR de «Recibir un deck» con la cámara (`src/lib/escaner.ts`),
    // solo en móvil.
    #[cfg(mobile)]
    let constructor = constructor.plugin(tauri_plugin_barcode_scanner::init());

    // Los enlaces `proxybuilder://unirse/<código>` (`enlace.rs`).
    let constructor = constructor.plugin(tauri_plugin_deep_link::init());

    // La ventana arranca oculta (sin el destello blanco del primer
    // fotograma) y la enseña la pantalla cuando ya está pintada: el estado
    // guardado no debe enseñarla antes. Con perfil, sin estado guardado (las
    // instancias se pisarían la posición).
    #[cfg(desktop)]
    let constructor = if perfil.is_none() {
        constructor.plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        & !tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .build(),
        )
    } else {
        constructor
    };

    // En cuanto la página ha cargado, la ventana se enseña (con su fondo
    // oscuro, sin destello blanco). No se espera a que pinte la pantalla:
    // WebKitGTK no da fotogramas (`requestAnimationFrame`) a una ventana
    // oculta, y entonces solo salía a los 3 segundos.
    #[cfg(desktop)]
    let constructor = constructor.on_page_load(|webview, payload| {
        if payload.event() == tauri::webview::PageLoadEvent::Finished {
            let _ = webview.window().show();
        }
    });

    // El protocolo de imágenes: la vista previa pide aquí cada miniatura.
    let constructor =
        constructor.register_asynchronous_uri_scheme_protocol(protocol::SCHEME, protocol::handler);

    let resultado = constructor
        .on_window_event(ciclo::evento)
        .setup(move |app| {
            use tauri::Manager;
            let rutas = app.path();
            let p = perfil.as_deref();
            let paths = state::Paths {
                data: red::perfil::carpeta(&rutas.app_data_dir()?, p),
                cache: red::perfil::carpeta(&rutas.app_cache_dir()?, p),
            };
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let h = app.handle().clone();
                app.deep_link().on_open_url(move |e| {
                    enlace::recibir(&h, e.urls().iter().map(|u| u.as_str().to_owned()));
                });
                // El que abrió la app, si la abrió un enlace.
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    enlace::recibir(app.handle(), urls.iter().map(|u| u.as_str().to_owned()));
                }
                // AppImage y las pruebas (`pnpm tauri dev`) no pasan por un
                // instalador que registre el esquema: se registra aquí. En
                // Android lo declara el `AndroidManifest.xml`.
                #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
                if let Err(e) = app.deep_link().register_all() {
                    tracing::warn!("no se pudo registrar proxybuilder://: {e}");
                }
            }
            registro::iniciar(&red::perfil::carpeta(&rutas.app_log_dir()?, p));
            // Los `.pbdeck` que otras apps abren con esta (solo Android).
            #[cfg(target_os = "android")]
            abrir::escuchar(app.handle());
            crear_ventana(app, p, &paths.cache)?;
            let cofre = android::cofre(app.handle());
            let estado =
                state::AppState::open_con(paths, cofre.as_deref()).map_err(|e| e.to_string())?;
            // El icono de la ventana con el color del tema que había al cerrar.
            icono::apply_at_startup(app.handle(), &estado);
            app.manage(estado);
            // Amigos y mensajes: solo si la persona aceptó usar el servidor (D0).
            amigos::sincronizar::arrancar(app.handle().clone());
            // Las partidas que terminan se guardan en el historial (Fase H).
            let h = app.handle().clone();
            mesa::historial::instalar(move |p| {
                let estado = h.state::<state::AppState>();
                if let Err(e) = store::partidas::guardar(&estado.db, &p) {
                    tracing::warn!(codigo = ?e.code, "no se pudo guardar la partida en el historial");
                    return;
                }
                // Las imágenes de su repetición, aparte de la caché (sin parar la mesa).
                let h2 = h.clone();
                std::thread::spawn(move || {
                    mesa::imagenes::guardar_para_historial(
                        &h2.state::<state::AppState>(),
                        &p.imagenes,
                    );
                });
            });
            // Los marcos «Original» que pida esta versión y aún no estén.
            let app1 = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                diseno::original::complete(&app1.state::<state::AppState>()).await;
                // Y los packs descargables ya bajados, a la versión de esta app.
                diseno::downloadable_packs::complete(&app1.state::<state::AppState>()).await;
            });
            // Por si la página no llega a cargar: a los 3 segundos, se enseña
            // igual.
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
            commands::sistema::ping,
            commands::sistema::app_icono,
            commands::amigos::amigos_estado,
            commands::amigos::amigos_qr,
            commands::amigos::amigos_activar,
            commands::amigos::amigos_desactivar,
            commands::amigos::amigos_sincronizar,
            commands::amigos::amigos_pedir,
            commands::amigos::amigos_responder,
            commands::amigos::amigos_quitar,
            commands::amigos::amigos_bloquear,
            commands::amigos::amigos_denunciar,
            commands::amigos::amigos_nuevo_codigo,
            commands::amigos::amigos_mandar,
            commands::amigos::amigos_invitar,
            commands::amigos::amigos_reintentar,
            commands::amigos::amigos_conversacion,
            commands::amigos::amigos_leido,
            commands::amigos::amigos_verificar,
            commands::amigos::amigos_ritmo,
            commands::amigos::amigos_personal,
            commands::amigos::amigos_escribiendo,
            commands::amigos::amigos_textos,
            commands::amigos::amigos_privacidad,
            commands::carpetas::carpeta_recordar,
            commands::carpetas::carpeta_inicial,
            commands::sistema::ping_error,
            commands::sistema::app_plataforma,
            commands::sistema::app_salir,
            commands::sistema::app_pantalla_completa,
            commands::sistema::app_compartir_texto,
            commands::actualizar::update_status,
            commands::actualizar::update_check,
            commands::actualizar::update_download,
            commands::actualizar::update_install,
            commands::actualizar::update_open_release,
            commands::decklist::parse_decklist,
            commands::decklist::deck_list_text,
            commands::decklist::deck_list_save,
            commands::layout::compute_page_plan,
            commands::library::deck_list,
            commands::library::deck_create,
            commands::library::deck_open,
            commands::library::deck_details,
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
            commands::library::deck_kind_set,
            commands::library::deck_kind_get,
            commands::library::deck_save,
            commands::library::deck_rename,
            commands::library::deck_duplicate,
            commands::library::deck_delete,
            commands::library::blob_import_files,
            commands::library::blob_generic_back,
            commands::library::blob_gc,
            commands::library::optimizar_decks,
            commands::library::optimizar_estimar,
            commands::library::optimizar_lanzar,
            commands::library::app_setting_get,
            commands::library::app_setting_set,
            commands::cards::resolve_decklist,
            commands::cards::job_cancel,
            commands::cards::card_autocomplete,
            commands::cards::card_search,
            commands::cards::card_prints,
            commands::cards::card_fetch,
            commands::cards::card_fetch_externa,
            commands::cards::deck_tokens_detect,
            commands::cards::sets_list,
            commands::cards::set_cards,
            commands::cards::import_archidekt,
            commands::buscar::cartas_buscar,
            commands::buscar::carta_ficha,
            commands::buscar::carta_aclaraciones,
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
            commands::pasar::pasar_recibir_abrir,
            commands::pasar::pasar_recibir_estado,
            commands::pasar::pasar_recibir_cerrar,
            commands::pasar::pasar_compartir_codigo,
            commands::pasar::pasar_peticion,
            commands::pasar::pasar_responder,
            commands::pasar::pasar_recibir_cancelar,
            commands::pasar::pasar_nombre,
            commands::pasar::pasar_nombre_set,
            commands::pasar::pasar_cerca_buscar,
            commands::pasar::pasar_cerca_parar,
            commands::pasar::pasar_codigo_comprobar,
            commands::pasar::pasar_enviar,
            commands::pasar::pasar_enviar_cancelar,
            commands::pasar::pasar_emisor_estado,
            commands::pasar::pasar_emisor_olvidar,
            commands::pasar::pasar_completar,
            commands::pasar::deck_paquete_info,
            commands::pasar::deck_paquete_guardar,
            commands::pasar::deck_paquete_compartir,
            commands::pasar::paquete_leer,
            commands::pasar::paquete_importar,
            commands::library::preset_list,
            commands::library::preset_save,
            commands::library::preset_delete,
            commands::layout::arrange_cards,
            commands::stats::deck_stats,
            commands::identify::ocr_ready,
            commands::identify::card_identify,
            commands::identify::card_link,
            commands::identify::card_link_externa,
            commands::fuentes::names_index_info,
            commands::fuentes::names_index_download,
            commands::fuentes::names_index_remove,
            commands::iconos::iconos_colecciones,
            commands::iconos::iconos_nombres,
            commands::iconos::iconos_buscar,
            commands::iconos::iconos_datos,
            commands::iconos::iconos_elegir,
            commands::temas::themes_catalog,
            commands::temas::theme_fetch,
            commands::temas::theme_install,
            commands::temas::themes_installed,
            commands::temas::theme_remove,
            commands::temas::themes_open_community,
            commands::identify::identify_batch,
            commands::reconocer::reconocer_foto,
            commands::reconocer::reconocer_vivo_abrir,
            commands::reconocer::reconocer_vivo_cerrar,
            commands::reconocer::reconocer_vivo_linterna,
            commands::diseno::design_draft,
            commands::diseno::collection_list,
            commands::diseno::collection_save,
            commands::diseno::collection_delete,
            commands::diseno::fonts_list,
            commands::diseno::font_import,
            commands::diseno::font_remove,
            commands::diseno::packs_list,
            commands::diseno::pack_import,
            commands::diseno::pack_remove,
            commands::diseno::fonts_free_list,
            commands::diseno::font_free_download,
            commands::diseno::original_info,
            commands::diseno::original_download,
            commands::diseno::packs_downloadable_list,
            commands::diseno::packs_missing,
            commands::diseno::pack_downloadable_download,
            commands::diseno::pack_extra_use,
            commands::diseno::symbols_status,
            commands::diseno::design_register,
            commands::diseno::design_overlay,
            commands::diseno::design_fit_report,
            commands::diseno::design_structure,
            commands::diseno::design_suggest_translation,
            commands::diseno::design_drafts_for_deck,
            commands::diseno::design_complete_lang,
            commands::diseno::design_export_png,
            commands::diseno::design_save,
            commands::diseno::design_remove,
            commands::diseno::design_rerender,
            commands::imagen::card_export_image,
            commands::diseno::design_renumber,
            commands::diseno::art_from_clipboard,
            commands::diseno::art_from_blob,
            commands::diseno::art_from_scryfall,
            commands::diseno::art_from_card,
            commands::mesa::mesa_empezar,
            commands::mesa::mesa_retomar,
            commands::mesa::mesa_estado,
            commands::mesa::mesa_suscribir,
            commands::mesa::mesa_vista,
            commands::mesa::mesa_accion,
            commands::mesa::mesa_mirar_como,
            commands::mesa::mesa_encuentro,
            commands::mesa::mesa_resumen,
            commands::mesa::partidas_de_deck,
            commands::mesa::partidas_todas,
            commands::mesa::partida_borrar,
            commands::mesa::repeticion_abrir,
            commands::mesa::repeticion_actual,
            commands::mesa::repeticion_sin_imagen,
            commands::mesa::repeticion_ir,
            commands::mesa::repeticion_salir,
            commands::mesa::mesa_banquillo,
            commands::mesa::mesa_banquillo_cambiar,
            commands::mesa::mesa_siguiente_partida,
            commands::mesa::mesa_guardar,
            commands::mesa::mesa_salir,
            commands::mesa::mesa_info_carta,
            commands::mesa::mesa_origen_scryfall,
            commands::mesa::mesa_originales,
            enlace::enlace_pendiente,
            abrir::pbdeck_pendiente,
            commands::fichero::compartir_fichero,
            commands::fichero::fichero_temporal,
            enlace::enlace_invitacion,
            enlace::enlace_amigo,
            commands::mesa::mesa_sparring_carta,
            commands::mesa::mesa_tapete_get,
            commands::mesa::mesa_tapete_set,
            commands::mesa::mesa_tapete_ajustes,
            commands::mesa::mesa_tapete_partida,
            commands::mesa::mesa_dados_get,
            commands::mesa::mesa_dados_set,
            commands::mesa::mesa_dados_imagen,
            commands::mesa::mesa_listas,
            commands::mesa::mesa_lista_cartas,
            commands::mesa::mesa_lista_comprobar,
            commands::mesa::mesa_lista_guardar,
            commands::mesa::mesa_lista_borrar,
            commands::red::red_identidad,
            commands::red::red_identidad_set,
            commands::red::red_identidad_exportar,
            commands::red::red_identidad_importar,
            commands::red::red_estado,
            commands::red::red_expulsar,
            commands::red::red_crear,
            commands::red::red_unirse,
            commands::red::red_apodo,
            commands::red::red_anfitrion_deck,
            commands::red::red_deck,
            commands::red::red_vuelta,
            commands::red::red_vuelta_olvidar,
            commands::red::red_volver,
            commands::red::red_empezar,
            commands::red::red_salir,
            commands::red::mesa_fantasma,
            commands::red::mesa_senal,
        ])
        .run(tauri::generate_context!());

    if let Err(e) = resultado {
        // Sin ventana no hay dónde enseñarlo: a la salida de error y fuera.
        eprintln!("Tapete no ha podido arrancar: {e}");
        std::process::exit(1);
    }
}

/// La ventana principal, desde su configuración (`tauri.conf.json`, que la
/// tiene con `create: false`). Con perfil, con su propio directorio de la
/// vista web (otro `localStorage`) y el perfil en el título.
fn crear_ventana(
    app: &tauri::App,
    perfil: Option<&str>,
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
    if let Some(p) = perfil {
        b = b
            .data_directory(cache.join("webview"))
            .title(format!("{} · {p}", cfg.title));
    }
    b.build()?;
    Ok(())
}
