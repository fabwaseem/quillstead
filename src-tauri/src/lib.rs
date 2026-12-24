// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Quillstead: write a novel, keep it safe, make the book.
pub mod commands;
pub mod core;
pub mod db;
pub mod engine;
pub mod error;
pub mod platform;

use commands::App;
use std::sync::{Arc, Mutex};
use tauri::http::{Response, StatusCode};
use tauri::{Emitter, Manager};

fn answer(status: StatusCode, mime: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut r = Response::new(body);
    *r.status_mut() = status;
    if let Ok(m) = mime.parse() {
        r.headers_mut().insert("Content-Type", m);
    }
    r.headers_mut().insert("Cache-Control", tauri::http::HeaderValue::from_static("no-store"));
    r
}

/// `/page/{key}/{page}/{width}` and `/cover/{anything}`
fn picture(app: &tauri::AppHandle, path: &str) -> Response<Vec<u8>> {
    let Some(state) = app.try_state::<Arc<App>>() else { return answer(StatusCode::NOT_FOUND, "text/plain", vec![]) };
    let p: Vec<&str> = path.trim_matches('/').split('/').collect();
    let png = match p.as_slice() {
        ["page", key, page, width] => match (key.parse(), page.parse(), width.parse()) {
            (Ok(k), Ok(p), Ok(w)) => state.press.picture(k, p, w).map(|b| ("image/png".to_string(), b)),
            _ => None,
        },
        ["cover", ..] => state.with(|p| p.cover()).ok().flatten(),
        _ => None,
    };
    match png {
        Some((mime, b)) => answer(StatusCode::OK, &mime, b),
        None => answer(StatusCode::NOT_FOUND, "text/plain", vec![]),
    }
}

fn book_args<'a>(args: impl Iterator<Item = &'a String>) -> Vec<String> {
    args.skip(1)
        .filter(|a| {
            a.to_lowercase().ends_with(&format!(".{}", db::project::EXT)) && std::path::Path::new(a).is_absolute()
        })
        .cloned()
        .collect()
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Tests keep everything in a folder of their own.
    let (data_dir, books_dir): (std::path::PathBuf, std::path::PathBuf) = match std::env::var_os("QUILLSTEAD_DATA_DIR")
    {
        Some(d) => (d.clone().into(), std::path::Path::new(&d).join("Books")),
        None => (app.path().app_data_dir()?, app.path().document_dir()?.join("Quillstead")),
    };
    std::fs::create_dir_all(&data_dir)?;
    let log = std::fs::File::create(data_dir.join("quillstead.log")).ok();
    let sub = tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).with_ansi(false);
    let _ = match log {
        Some(f) => sub.with_writer(Mutex::new(f)).try_init(),
        None => sub.try_init(),
    };
    let here = app.path().resource_dir()?;
    // While developing, the files lie in the source folder. A release never looks there.
    #[cfg(debug_assertions)]
    let here = if here.join("fonts").is_dir() {
        here
    } else {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources")
    };
    let db = db::app::AppDb::open(&data_dir.join("quillstead.db")).map_err(|e| e.to_string())?;
    let args: Vec<String> = std::env::args().collect();
    app.manage(Arc::new(App {
        db,
        press: engine::press::Press::new(here.join("fonts")),
        data_dir,
        resource_dir: here,
        books_dir,
        open: Mutex::new(None),
        waiting: Mutex::new(book_args(args.iter())),
        stops: Default::default(),
    }));
    if let Some(w) = app.get_webview_window("main") {
        platform::snap_button(&w);
        // The interface shows the window once it has drawn; this is the safety net.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let _ = w.show();
        });
    }
    Ok(())
}

/// The usual Mac menu. It leaves out Close and Undo, whose keys the interface handles itself,
/// and has its own Quit, because the ready-made one ends the program without asking.
#[cfg(target_os = "macos")]
fn mac_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    let quit = MenuItemBuilder::with_id("quit", "Quit Quillstead").accelerator("Cmd+Q").build(app)?;
    let own = SubmenuBuilder::new(app, "Quillstead").hide().hide_others().show_all().separator().item(&quit).build()?;
    let edit = SubmenuBuilder::new(app, "Edit").cut().copy().paste().select_all().build()?;
    let window = SubmenuBuilder::new(app, "Window").minimize().maximize().build()?;
    MenuBuilder::new(app).items(&[&own, &edit, &window]).build()
}

pub fn run() {
    use tauri_plugin_window_state::StateFlags;
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu).on_menu_event(|app, e| {
        // Asks the interface first, so the last words are saved.
        if e.id() == "quit"
            && let Some(w) = app.get_webview_window("main")
        {
            let _ = w.close();
        }
    });
    let built = builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            let _ = app.emit("open-files", book_args(args.iter()));
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol("press", |ctx, req, to| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || to.respond(picture(&app, req.uri().path())));
        })
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::books::book_open,
            commands::books::book_close,
            commands::books::book_create,
            commands::books::book_sample,
            commands::books::recents,
            commands::books::forget_recent,
            commands::books::meta_set,
            commands::books::backups,
            commands::books::backups_of,
            commands::books::backup_now,
            commands::books::backup_peek,
            commands::books::backup_restore,
            commands::books::recovery_write,
            commands::books::recovery_use,
            commands::books::recovery_clear,
            commands::scenes::scene_docs,
            commands::scenes::scene_save,
            commands::scenes::node_add,
            commands::scenes::node_change,
            commands::scenes::node_move,
            commands::scenes::node_trash,
            commands::scenes::node_restore,
            commands::scenes::node_duplicate,
            commands::scenes::trash_empty,
            commands::scenes::scene_split,
            commands::scenes::scenes_join,
            commands::scenes::undo,
            commands::scenes::snapshot_take,
            commands::scenes::snapshot_all,
            commands::scenes::snapshots,
            commands::scenes::snapshot_restore,
            commands::scenes::snapshot_delete,
            commands::scenes::snapshot_compare,
            commands::scenes::find_all,
            commands::scenes::replace_all,
            commands::cast::entity_save,
            commands::cast::entity_delete,
            commands::cast::link_set,
            commands::cast::mentions,
            commands::checks::spell_languages,
            commands::checks::spell_check,
            commands::checks::spell_suggest,
            commands::checks::echoes,
            commands::checks::habits,
            commands::checks::record,
            commands::continuity::continuity,
            commands::continuity::continuity_settle,
            commands::continuity::names_find,
            commands::continuity::cast_add,
            commands::files::import_read,
            commands::files::import_new,
            commands::files::import_here,
            commands::returned::returned_read,
            commands::returned::returned_apply,
            commands::returned::marked,
            commands::making::themes,
            commands::making::book_lay,
            commands::making::export,
            commands::making::stop_job,
            commands::making::cover_set,
            commands::voice::voices,
            commands::voice::speak,
            commands::settings::boot,
            commands::settings::setting_set,
            commands::settings::show_in_folder,
            commands::settings::open_made,
            commands::settings::open_link,
            commands::settings::export_data,
        ])
        .build(tauri::generate_context!());
    match built {
        Ok(app) => app.run(|app, e| {
            // Finder hands files over as an event, not as an argument.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = &e {
                let files = book_args(
                    std::iter::once(String::new())
                        .chain(
                            urls.iter().filter_map(|u| u.to_file_path().ok()).map(|p| p.to_string_lossy().into_owned()),
                        )
                        .collect::<Vec<_>>()
                        .iter(),
                );
                if let Some(s) = app.try_state::<Arc<App>>() {
                    s.waiting.lock().unwrap_or_else(|e| e.into_inner()).extend(files.clone());
                }
                let _ = app.emit("open-files", files);
            }
            // Last chance to put the book away, whatever closed the window.
            if let tauri::RunEvent::Exit = e
                && let Some(s) = app.try_state::<Arc<App>>()
                && let Err(e) = commands::books::put_away(&s)
            {
                tracing::error!(%e, "closing");
            }
        }),
        Err(e) => {
            tracing::error!(%e, "startup");
            eprintln!("Quillstead could not start: {e}");
            std::process::exit(1);
        }
    }
}
