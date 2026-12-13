mod assistant;
mod attachments;
#[cfg(not(target_os = "android"))]
mod autostart;
mod axelor;
mod backup;
mod books;
mod package;
mod package_policy;
mod calendar_api;
mod categories;
mod color;
mod commands;
mod contact_categories;
mod contacts;
mod dashboard;
mod db;
mod error;
mod entity_attachments;
mod entity_links;
mod event_exceptions;
mod events;
mod feedback;
mod focus;
mod focus_timer;
mod ics_parser;
mod layout;
mod models;
#[cfg(not(target_os = "android"))]
mod monitors;
#[cfg(not(target_os = "android"))]
mod native_language;
mod net;
mod notes;
mod oauth;
mod oauth_config;
mod plants;
mod profile;
mod projects;
mod meetings;
#[cfg(not(target_os = "android"))]
mod quick_panel;
#[cfg(not(target_os = "android"))]
mod quick_create;
mod recurrence;
mod reminders;
mod remote_events;
mod reports;
mod finance;
mod lessons;
mod rrule_bridge;
mod rrule_engine;
#[cfg(not(target_os = "android"))]
mod screen_capture;
#[cfg(not(target_os = "android"))]
mod screenshot_shortcuts;
#[cfg(not(target_os = "android"))]
mod screenshot_windows;
#[cfg(not(target_os = "android"))]
mod screenshot_pins;
mod search;
mod settings;
mod shell;
mod sound_settings;
#[cfg(not(target_os = "android"))]
mod sounds;
#[cfg(not(target_os = "android"))]
mod status_island;
#[cfg(target_os = "android")]
#[path = "status_island_mobile.rs"]
mod status_island;
mod stickers;
mod subscription_sync;
mod subscriptions;
mod sync;
mod task_recurrence;
mod task_workspace;
mod timesheet;
mod vault;
mod time;
mod timezone;
mod token_store;
mod update;
#[cfg(not(target_os = "android"))]
mod wallpaper;
#[cfg(not(target_os = "android"))]
mod webview_watchdog;
#[cfg(not(target_os = "android"))]
mod window_lifecycle;
mod write_scope;

use db::{open_database, snapshot_database, AppDb};
use std::sync::Mutex;
#[cfg(not(target_os = "android"))]
use tauri::menu::{MenuBuilder, MenuItem};
#[cfg(not(target_os = "android"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

#[cfg(not(target_os = "android"))]
struct NativeTrayMenu(MenuItem<tauri::Wry>);

#[cfg(not(target_os = "android"))]
#[tauri::command]
fn set_native_language(
    window: tauri::WebviewWindow,
    menu: tauri::State<'_, NativeTrayMenu>,
    language: String,
) -> Result<(), error::CommandError> {
    if window.label() != "main" {
        return Err(error::CommandError::system(
            "Only the main window can change the native menu language",
        ));
    }
    // Tauri dispatches set_text onto the native UI thread. Keep the same item
    // and id so localization never rebuilds the tray or changes its behavior.
    menu.0
        .set_text(native_language::quit_label(&language))
        .map_err(error::CommandError::system)
}

// The AI quick panel, its `Ctrl+Space` global shortcut and the AI mutual
// exclusion logic are intentionally not registered in this version. Only the
// screen-level Home Indicator, status island and category details panel ship.
// `quick-panel-handle` is kept purely as a compatibility window label.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(not(target_os = "android"))]
enum TrayClickKind {
    Single(MouseButtonState),
    Double,
}

#[cfg(not(target_os = "android"))]
fn should_activate_tray(kind: TrayClickKind, button: MouseButton) -> bool {
    button == MouseButton::Left
        && matches!(
            kind,
            TrayClickKind::Single(MouseButtonState::Up) | TrayClickKind::Double
        )
}

#[cfg(not(target_os = "android"))]
fn should_prevent_close(window_label: &str) -> bool {
    window_label == "quick-panel-handle"
}

// Startup breadcrumbs. A GUI build has no console, so if the window never
// appears the only evidence is which step was reached last. The file is
// truncated on every launch and lives beside the database.
fn startup_log_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|base| {
        std::path::PathBuf::from(base)
            .join("com.resa.app")
            .join("startup.log")
    })
}

fn startup_log_reset() {
    if let Some(path) = startup_log_path() {
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn startup_log(message: &str) {
    use std::io::Write;
    let Some(path) = startup_log_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{} {}", chrono::Local::now().format("%H:%M:%S%.3f"), message);
    }
}

#[cfg(not(target_os = "android"))]
fn sync_window_visibility<F>(show: F) -> tauri::Result<()>
where
    F: FnOnce() -> tauri::Result<()>,
{
    show()
}

#[cfg(not(target_os = "android"))]
fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    startup_log("show_main_window: begin");
    let Some(window) = app.get_webview_window("main") else {
        eprintln!("failed to show main window: window not found");
        startup_log("show_main_window: window missing");
        return;
    };

    if let Err(error) = wallpaper::enter_foreground_webview(&window) {
        eprintln!("failed to enter foreground mode from tray: {error}");
        startup_log("show_main_window: enter_foreground failed");
        return;
    }
    startup_log("show_main_window: foreground webview ready");
    // Keep the recorded mode in sync: the desktop double-click hook reaches this
    // path without going through `enter_foreground_mode`, and a stale
    // `Wallpaper` mode makes the frontend keep the wallpaper shell (no topbar).
    if let Ok(mut lifecycle) = app
        .state::<Mutex<window_lifecycle::WindowLifecycle>>()
        .lock()
    {
        lifecycle.enter_foreground();
    }
    if let Err(error) = sync_window_visibility(|| window.show()) {
        eprintln!("failed to synchronize foreground window visibility: {error}");
        return;
    }
    if let Err(error) = window.set_focus() {
        eprintln!("failed to focus foreground window: {error}");
    }
    if let Err(error) = window.emit("window-mode-changed", "foreground") {
        eprintln!("failed to notify frontend of foreground mode: {error}");
    }
    startup_log("show_main_window: done");
}

/// Keeps unpackaged taskbar grouping consistent with the app's bundle identity.
#[cfg(target_os = "windows")]
fn set_app_user_model_id() {
    match package::aumid() {
        Ok(Some(_)) => return,
        Ok(None) => {},
        Err(error) => { eprintln!("{error}"); return; }
    }
    use windows::core::w;
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    if let Err(error) = unsafe { SetCurrentProcessExplicitAppUserModelID(w!("com.resa.app")) } {
        eprintln!("failed to set AppUserModelID: {error}");
    }
}

/// Crate entry point shared by the desktop binary and the Android library.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "android")]
    {
        run_mobile();
    }
    #[cfg(not(target_os = "android"))]
    {
        run_desktop();
    }
}

#[cfg(not(target_os = "android"))]
fn run_desktop() {
    #[cfg(target_os = "windows")]
    set_app_user_model_id();

    // A one-file breadcrumb trail. If the window ever fails to appear, the last
    // line says which startup step stopped responding, which is otherwise
    // invisible for a GUI build with no console.
    startup_log_reset();
    startup_log("main: start");

    tauri::Builder::default()
        .plugin(native_language::plugin())
        .plugin(tauri_plugin_dialog::init())
        .manage(assistant::commands::Requests::default())
        .manage(screen_capture::ActiveCapture::default())
        .manage(screen_capture::FrameStore::default())
        .manage(screen_capture::scroll::ScrollCapture::default())
        .manage(screen_capture::FreezeLayer::default())
        .manage(screen_capture::OverlayStaging::default())
        .manage(screen_capture::PreviewStore::default())
        .manage(screenshot_windows::ScreenshotWindows::default())
        .manage(screenshot_pins::ScreenshotPins::default())
        .manage(quick_create::QuickCreateState::default())
        .manage(vault::VaultSession::default())
        .register_asynchronous_uri_scheme_protocol(
            screen_capture::FRAME_URI_SCHEME,
            |context, request, responder| {
                let app = context.app_handle().clone();
                let caller_label = context.webview_label().to_owned();
                std::thread::spawn(move || {
                    responder.respond(screen_capture::serve_frame(&app, &caller_label, request));
                });
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            "screenshot-history",
            |context, request, responder| {
                screen_capture::history::protocol::respond(
                    context.app_handle().clone(),
                    context.webview_label().to_owned(),
                    request,
                    responder,
                );
            },
        )
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !package_policy::background_launch(args.iter().map(String::as_str)) { show_main_window(app) }
        }))
        .plugin(screenshot_shortcuts::plugin())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--background"])
                .build(),
        )
        .setup(|app| {
            startup_log("setup: begin");
            let app_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            // The app used to be identified as `com.nowly.app`. Bring that
            // workspace across once, before anything reads the new folder, so
            // the rebrand is invisible to the user's data.
            if let Ok(roaming) = app.path().data_dir() {
                db::adopt_legacy_app_data(&app_dir, &roaming.join("com.nowly.app"));
            }
            std::fs::create_dir_all(&app_dir).expect("failed to create app data dir");
            db::adopt_legacy_database(&app_dir);
            let database_path = app_dir.join(db::DATABASE_FILE);
            if let Err(error) = status_island::remove_legacy_reminder_store(&app_dir) {
                eprintln!("failed to delete the legacy status island reminder store: {error}");
            }
            // Ensure the dev-modules draft directory exists so the workbench
            // has a stable, discoverable place to read drafts from.
            std::fs::create_dir_all(app_dir.join("dev-modules"))
                .expect("failed to create dev-modules dir");
            // Daily snapshots: one inside the app data folder for a fast
            // recovery, one in Documents so a wiped profile or a cleanup tool
            // cannot take the only copy with it.
            let mut snapshot_dirs = vec![app_dir.join("backups")];
            if let Ok(documents) = app.path().document_dir() {
                snapshot_dirs.push(documents.join("RESA Backups"));
            }
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            if let Err(error) = snapshot_database(&database_path, &snapshot_dirs, &today) {
                eprintln!("daily database snapshot failed: {error}");
            }
            startup_log("setup: snapshot done");
            let mut connection =
                open_database(database_path.clone()).expect("failed to open database");
            startup_log("setup: database open");
            if let Err(error) = stickers::collect_startup_garbage(
                &mut connection,
                &stickers::stickers_dir(&app_dir),
            ) {
                eprintln!("sticker startup garbage collection failed: {}", error.message);
            }
            // Reclaim attachment files that no rich text content references any
            // more. Startup is the one safe moment: no editor can be open, so an
            // uploaded-but-unsaved attachment cannot be collected out from under
            // the user. A failure here must never block launch.
            if let Err(error) = attachments::collect_garbage(
                &connection,
                &attachments::attachments_dir(&app_dir),
            ) {
                eprintln!("attachment garbage collection failed: {}", error.message);
            }
            app.manage(AppDb(Mutex::new(connection)));
            if let Err(error) = screen_capture::history::setup(app.handle()) {
                eprintln!("screenshot history recovery failed: {}", error.message);
            }
            status_island::initialize(app.handle().clone());
            let quick_settings = settings::read_app_settings(&app.state::<AppDb>().0.lock().unwrap()).unwrap_or_else(|_| crate::models::AppSettings {
                wallpaper_enabled: true, launch_at_login: true, target_monitor_id: None, density: crate::models::default_density(),
                multi_monitor_wallpaper: false,
                week_start: "monday".into(), date_format: "localized".into(), show_weekends: true, icon_style: "duotone".into(),
                hide_topbar_in_wallpaper: true,
            hide_module_background_in_wallpaper: false, notification_mode: crate::models::default_notification_mode(), sound_settings: Default::default(), quick_panel_enabled: true, quick_panel_shortcut: "Ctrl+Space".into(), screenshot_shortcut: crate::models::default_screenshot_shortcut(), screenshot_history_shortcut: crate::models::default_screenshot_history_shortcut(), quick_create_event_shortcut: String::new(), quick_create_task_shortcut: String::new(), quick_create_note_shortcut: String::new(), backup_folder: None, backup_reminder_days: crate::models::default_backup_reminder_days(), auto_backup_on_close: false, last_backup_at: None, bar_menu: crate::models::default_bar_menu(), recent_colors: vec![]
            });
            // Launch-at-login defaults to on, but the setting only lives in the
            // database until the OS entry exists. Bring the OS state up to the
            // stored preference so a fresh install actually starts with Windows.
            // Skipped in debug builds so `tauri dev` never registers itself.
            #[cfg(not(debug_assertions))]
            if quick_settings.launch_at_login
                && !autostart::enabled(&app.handle()).unwrap_or(true)
            {
                if let Err(error) = autostart::enable(&app.handle()) {
                    eprintln!("failed to enable launch at login by default: {error}");
                }
            }
            let quick_panel_controller = quick_panel::PanelController::default();
            quick_panel_controller.set_enabled(true);
            quick_panel_controller.set_target_monitor_id(quick_settings.target_monitor_id.clone());
            // The configured app buttons decide the host width and hit region, so
            // they must be known before the window is first placed.
            // Where the user last dragged the top surface along the top edge.
            // Restored before the window is first placed, so it never appears
            // centred and then jumps.
            quick_panel_controller.set_offset_x(quick_panel::load_offset_x(
                &app.state::<AppDb>().0.lock().unwrap(),
            ));
            app.manage(quick_panel_controller);
            quick_panel::start_outside_click_watch(app.handle().clone());
            quick_panel::start_monitor_watch(app.handle().clone());
            // A top-surface creation or positioning failure must not stop the
            // main app from starting; it is logged and the app continues.
            if let Err(error) =
                quick_panel::initialize(&app.handle(), &quick_settings.notification_mode)
            {
                eprintln!("failed to initialize the status island top surface: {error}");
            }
            // Reminder acknowledgement is wall-clock local time, so a restart,
            // tray restore or sleep/wake recomputes from the current local day.
            // Missing or unreadable database rows degrade to an empty store
            // instead of blocking the top surface.
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            let reminder_lifecycle = app
                .state::<AppDb>()
                .0
                .lock()
                .map(|connection| status_island::load_reminders(&connection, &today))
                .unwrap_or_else(|_| status_island::ReminderLifecycle::new(today, Vec::new()));
            app.manage(Mutex::new(reminder_lifecycle));
            app.manage(Mutex::new(window_lifecycle::WindowLifecycle::default()));
            app.manage(Mutex::new(focus_timer::FocusTimerCoordinator::default()));
            if let Err(error) = sounds::start(app.handle()) {
                eprintln!("Failed to start reminder audio: {error}");
            }
            // A dead WebView2 child leaves every window blank forever; the
            // watchdog relaunches the app instead of waiting for a manual kill.
            webview_watchdog::start(app.handle().clone());
            let timer_handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut previous = None;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    let (completed, current) = timer_handle
                        .state::<focus_timer::ManagedFocusTimer>()
                        .lock()
                        .ok()
                        .map(|mut timer| {
                            let now = std::time::Instant::now();
                            let completed = timer.poll(now);
                            (completed, Some(timer.status_snapshot(now)))
                        }).unwrap_or((None, None));
                    if current != previous {
                        if let Some(snapshot) = current.as_ref() {
                            let _ = timer_handle.emit("focus-timer-updated", snapshot);
                        }
                        previous = current;
                    }
                    if let Some(snapshot) = completed {
                        sounds::dispatch(&timer_handle, sound_settings::SoundScene::Focus, snapshot.id.clone());
                        if let Err(error) = timer_handle.emit("focus-session-completed", snapshot) {
                            eprintln!("failed to emit focus completion: {error}");
                        }
                    }
                }
            });

            // Bar 从日程快照展示提醒；每 20 秒只为首次到期的提醒派发音效。
            let reminder_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(20));
                let now = chrono::Local::now().naive_local();
                let notifications = match reminder_handle.state::<AppDb>().0.lock() {
                    Ok(connection) => match reminders::poll_due(&connection, now) {
                        Ok(notifications) => notifications,
                        Err(error) => {
                            eprintln!("failed to poll calendar reminders: {error:?}");
                            Vec::new()
                        }
                    },
                    Err(error) => {
                        eprintln!("failed to lock calendar database for reminders: {error}");
                        Vec::new()
                    }
                };
                if !notifications.is_empty() {
                    if let Err(error) = status_island::invalidate(&reminder_handle) {
                        eprintln!("failed to refresh Nowly Bar reminders: {error:?}");
                    }
                }
                for notification in notifications {
                    sounds::dispatch(&reminder_handle, sound_settings::SoundScene::Calendar,
                        format!("{}:{}:{}", notification.event_id, notification.occurrence_start_at, notification.offset_minutes));
                }
            });

            // Time alarms surface through Nowly Bar; the native audio worker
            // reads their persisted acknowledgement and snooze state.
            // Optional online sync, same contract as the desktop: off unless the
            // user signed in and switched it on in Settings.
            let sync_handle = app.handle().clone();
            let sync_database = database_path.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(20));
                loop {
                    let enabled = sync_handle
                        .state::<AppDb>()
                        .0
                        .lock()
                        .map(|connection| sync::is_enabled(&connection))
                        .unwrap_or(false);
                    if enabled {
                        // The sync engine talks to the network. It must never run
                        // on the UI's connection: a slow or unreachable server
                        // would hold that lock and freeze every save and delete.
                        let outcome = db::open_side_connection(&sync_database)
                            .ok()
                            .and_then(|mut connection| sync::run_engine(&mut connection).ok());
                        if let Some(outcome) = outcome {
                            if outcome.pulled > 0 {
                                let _ = sync_handle.emit(
                                    "nowly-records-changed",
                                    serde_json::json!({
                                        "kind": "all",
                                        "entities": outcome.entities,
                                    }),
                                );
                            }
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_secs(120));
                }
            });

            let alarm_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let changed = match alarm_handle.state::<AppDb>().0.lock() {
                    Ok(mut connection) => match time::scheduler::poll(&mut connection, chrono::Utc::now()) {
                        Ok(outcome) => outcome.changed,
                        Err(error) => {
                            eprintln!("failed to poll time alarms: {error:?}");
                            false
                        }
                    },
                    Err(error) => {
                        eprintln!("failed to lock database for time alarms: {error}");
                        false
                    }
                };
                if changed {
                    let _ = status_island::invalidate_registered();
                }
            });

            // 订阅刷新：启动即全刷一次，之后每 60 秒检查各源是否到期（按各自间隔）。
            // 网络拉取在数据库锁外执行（见 subscription_sync 阶段锁），不会拖垮其它操作。
            // Optional online sync. Off unless the user turned it on in
            // Settings → Online sync; the local database stays authoritative.
            let sync_handle = app.handle().clone();
            let sync_database = database_path.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(20));
                loop {
                    let enabled = sync_handle
                        .state::<AppDb>()
                        .0
                        .lock()
                        .map(|connection| sync::is_enabled(&connection))
                        .unwrap_or(false);
                    if enabled {
                        // The sync engine talks to the network. It must never run
                        // on the UI's connection: a slow or unreachable server
                        // would hold that lock and freeze every save and delete.
                        let outcome = db::open_side_connection(&sync_database)
                            .ok()
                            .and_then(|mut connection| sync::run_engine(&mut connection).ok());
                        if let Some(outcome) = outcome {
                            if outcome.pulled > 0 {
                                let _ = sync_handle.emit(
                                    "nowly-records-changed",
                                    serde_json::json!({
                                        "kind": "all",
                                        "entities": outcome.entities,
                                    }),
                                );
                            }
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_secs(120));
                }
            });

            let subscription_handle = app.handle().clone();
            std::thread::spawn(move || {
                // 启动即刷一次全部源。
                let _ =
                    subscription_sync::sync_all_db(subscription_handle.state::<AppDb>().inner());
                // 无论是否有源，都发一次使前端加载现有订阅与实例。
                let _ = subscription_handle.emit("calendar-subscriptions-updated", ());
                let _ = status_island::invalidate_registered();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    // 只有实际尝试了至少一个到期源才通知前端，
                    // 没有到期源时不发事件，避免每分钟无谓重拉。
                    let changed = subscription_sync::sync_due_db(
                        subscription_handle.state::<AppDb>().inner(),
                    )
                    .unwrap_or(false);
                    if changed {
                        let _ = subscription_handle.emit("calendar-subscriptions-updated", ());
                        let _ = status_island::invalidate_registered();
                    }
                }
            });

            #[cfg(target_os = "windows")]
            {
                let handle = app.handle().clone();
                wallpaper::set_desktop_activation_handler(move || {
                    let handle = handle.clone();
                    let _ = handle
                        .clone()
                        .run_on_main_thread(move || show_main_window(&handle));
                });
            }

            let quit_item = MenuItem::with_id(
                app, "quit", native_language::quit_label("en"), true, None::<&str>,
            )?;
            let menu = MenuBuilder::new(app).item(&quit_item).build()?;
            app.manage(NativeTrayMenu(quit_item));

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("RESA")
                .show_menu_on_left_click(false);
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder
                .on_tray_icon_event(|tray, event| {
                    let (kind, button) = match event {
                        TrayIconEvent::Click {
                            button,
                            button_state,
                            ..
                        } => (TrayClickKind::Single(button_state), button),
                        TrayIconEvent::DoubleClick { button, .. } => {
                            (TrayClickKind::Double, button)
                        }
                        _ => return,
                    };

                    if should_activate_tray(kind, button) {
                        show_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| {
                    if event.id().as_ref() == "quit" {
                        if let Ok(mut timer) = app.state::<focus_timer::ManagedFocusTimer>().lock()
                        {
                            timer.cancel();
                        }
                        // The only real quit path: closing the window just parks
                        // the app as the wallpaper. Best-effort and non-blocking,
                        // so a busy database can never trap the user in the app.
                        backup::auto_export_on_exit(app);
                        app.exit(0);
                    }
                })
                .build(app)?;

            if package_policy::background_launch(std::env::args().collect::<Vec<_>>().iter().map(String::as_str)) {
                if let Some(window) = app.get_webview_window("main") {
                    let saved_settings = app
                        .state::<AppDb>()
                        .0
                        .lock()
                        .ok()
                        .and_then(|connection| settings::read_app_settings(&connection).ok());
                    let wallpaper_enabled =
                        saved_settings.as_ref().is_some_and(|settings| settings.wallpaper_enabled);
                    #[cfg(target_os = "windows")]
                    if wallpaper_enabled {
                        let span = saved_settings
                            .as_ref()
                            .is_some_and(|settings| settings.multi_monitor_wallpaper)
                            .then(|| window.available_monitors().ok())
                            .flatten()
                            .and_then(|monitors| wallpaper::span_rect(&monitors));
                        match wallpaper::enter_wallpaper_webview(&window, span) {
                            Ok(_) => {
                                startup_log("background: wallpaper entered");
                                if let Ok(mut lifecycle) = app
                                    .state::<Mutex<window_lifecycle::WindowLifecycle>>()
                                    .lock()
                                {
                                    lifecycle.enter_wallpaper();
                                }
                            }
                            Err(error) => {
                                eprintln!("background wallpaper startup failed: {error}");
                                startup_log("background: wallpaper failed, hiding");
                                let _ = window.hide();
                            }
                        }
                    } else {
                        let _ = window.hide();
                        startup_log("background: hidden to tray");
                        if let Ok(mut lifecycle) = app
                            .state::<Mutex<window_lifecycle::WindowLifecycle>>()
                            .lock()
                        {
                            lifecycle.hide_to_tray();
                        }
                    }
                }
            }

            screen_capture::prewarm_after_launch(app.handle());
            screenshot_shortcuts::setup(
                app.handle(),
                [
                    |handle| {
                        if screen_capture::is_active(handle) { return Ok(()); }
                        screen_capture::start_screen_capture(handle.clone())
                    },
                    |handle| {
                        if screen_capture::is_active(handle) { return Ok(()); }
                        screenshot_windows::open_history(handle)
                    },
                    |handle| quick_create::open(handle, quick_create::QuickCreateKind::Event),
                    |handle| quick_create::open(handle, quick_create::QuickCreateKind::Task),
                    |handle| quick_create::open(handle, quick_create::QuickCreateKind::Note),
                ],
            );
            startup_log("setup: complete");
            Ok(())
        })
        .on_window_event(|window, event| {
            // A capture window can also go away by Alt+F4, the taskbar or a
            // front-end crash. Without this the session would stay active and the
            // bar would stay hidden, so Rust ends the session itself.
            if screen_capture::is_capture_window(window.label()) {
                if matches!(event, tauri::WindowEvent::Destroyed) {
                    screen_capture::abandon_session(window.app_handle(), window.label());
                }
                return;
            }
            if window.label().starts_with("screenshot-pin-") {
                return;
            }
            if window.label() == screenshot_windows::HISTORY_LABEL {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
                return;
            }
            // The quick-create window is reused, and closing it may discard a
            // draft, so Alt+F4 goes through the dialog's own close flow.
            if window.label() == quick_create::LABEL {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.emit_to(quick_create::LABEL, quick_create::CLOSE_REQUESTED_EVENT, ());
                }
                return;
            }
            if window.label() == "quick-panel-handle" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if should_prevent_close(window.label()) {
                        api.prevent_close();
                    }
                } else if matches!(
                    event,
                    tauri::WindowEvent::ScaleFactorChanged { .. }
                        | tauri::WindowEvent::Resized(_)
                ) {
                    quick_panel::request_position_reconcile(window.app_handle().clone());
                } else if matches!(event, tauri::WindowEvent::Focused(false)) {
                    // The rail only holds focus while its sheet is open, so a
                    // focus loss means the user went elsewhere and the sheet
                    // has to collapse. Collapsed, there is nothing to close.
                    let app = window.app_handle().clone();
                    std::thread::spawn(move || {
                        if app
                            .state::<quick_panel::PanelController>()
                            .are_details_open()
                        {
                            if let Err(error) = quick_panel::close_details_after_outside_click(&app) {
                                eprintln!("failed to close status island details after focus loss: {error}");
                            }
                        }
                    });
                }
                return;
            }
            #[cfg(target_os = "windows")]
            match event {
                tauri::WindowEvent::Moved(_)
                | tauri::WindowEvent::ScaleFactorChanged { .. }
                | tauri::WindowEvent::Resized(_) => wallpaper::notify_window_changed(window),
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.emit("request-overlay-cleanup", ());
                    let app = window.app_handle();
                    let saved_settings = app
                        .state::<AppDb>()
                        .0
                        .lock()
                        .ok()
                        .and_then(|connection| settings::read_app_settings(&connection).ok());
                    let wallpaper_enabled =
                        saved_settings.as_ref().is_some_and(|settings| settings.wallpaper_enabled);
                    if wallpaper_enabled {
                        if let Some(webview) = app.get_webview_window("main") {
                            let span = saved_settings
                                .as_ref()
                                .is_some_and(|settings| settings.multi_monitor_wallpaper)
                                .then(|| webview.available_monitors().ok())
                                .flatten()
                                .and_then(|monitors| wallpaper::span_rect(&monitors));
                            if wallpaper::enter_wallpaper_webview(&webview, span).is_ok() {
                                if let Ok(mut lifecycle) = app
                                    .state::<Mutex<window_lifecycle::WindowLifecycle>>()
                                    .lock()
                                {
                                    lifecycle.enter_wallpaper();
                                }
                                let _ = window.emit(
                                    "window-mode-changed",
                                    window_lifecycle::WindowMode::Wallpaper,
                                );
                                return;
                            }
                        }
                        eprintln!("failed to restore wallpaper on close; hiding to tray");
                    }
                    if let Ok(mut lifecycle) = app
                        .state::<Mutex<window_lifecycle::WindowLifecycle>>()
                        .lock()
                    {
                        lifecycle.hide_to_tray();
                    }
                    if let Err(error) = window.hide() {
                        eprintln!("failed to hide window to tray: {error}");
                    }
                    let _ = window.emit(
                        "window-mode-changed",
                        window_lifecycle::WindowMode::HiddenToTray,
                    );
                }
                tauri::WindowEvent::Destroyed => wallpaper::notify_window_destroyed(window),
                _ => {}
            }
        })
        .invoke_handler({
            let handler: Box<dyn Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
            set_native_language,
            assistant::commands::assistant_get_config,
            assistant::commands::assistant_save_config,
            assistant::commands::assistant_interpret,
            assistant::commands::assistant_cancel_request,
            assistant::commands::assistant_revise,
            assistant::commands::assistant_cancel_plan,
            assistant::commands::assistant_execute,
            assistant::commands::assistant_undo,
            assistant::commands::assistant_history,
            assistant::commands::assistant_status,
            task_workspace::get_task_workspace_snapshot,
            task_workspace::create_task,
            task_workspace::update_task,
            task_workspace::delete_task,
            task_workspace::set_task_completed,
            task_workspace::set_task_recurrence,
            dashboard::get_dashboard_snapshot,
            entity_attachments::add_entity_attachment,
            entity_attachments::list_entity_attachments,
            entity_attachments::remove_entity_attachment,
            entity_links::list_entity_links,
            entity_links::add_entity_link,
            entity_links::remove_entity_link,
            entity_links::search_entity_links,
            timesheet::start_time_entry,
            timesheet::stop_time_entry,
            timesheet::get_running_time_entry,
            timesheet::list_time_entries,
            timesheet::get_time_summary,
            timesheet::delete_time_entry,
            search::search_all,
            backup::export_backup,
            backup::import_backup,
            backup::quick_export_backup,
            backup::read_backup_manifest,
            backup::backups_folder,
            backup::open_backups_folder,
            sync::sync_get_status,
            sync::sync_configure,
            sync::sync_apply_defaults,
            sync::sync_sign_in,
            sync::sync_sign_up,
            sync::sync_resend_verification,
            sync::sync_sign_out,
            sync::sync_set_enabled,
            sync::sync_now,
            sync::sync_workspace_list,
            sync::sync_workspace_create,
            sync::sync_workspace_switch,
            sync::sync_workspace_members,
            sync::sync_workspace_invite,
            sync::sync_workspace_accept,
            sync::sync_set_display_name,
            vault::vault_status,
            vault::vault_setup,
            vault::vault_unlock,
            vault::vault_lock,
            vault::vault_change_pin,
            vault::vault_list_documents,
            vault::vault_pick_files,
            vault::vault_import_document,
            vault::vault_import_document_bytes,
            vault::vault_update_document,
            vault::vault_delete_documents,
            vault::vault_read_document,
            vault::vault_save_copy,
            vault::vault_export_zip,
            vault::vault_open_document,
            profile::profile_get,
            profile::profile_save,
            profile::profile_export_vcard,
            task_workspace::move_task_to_lane,
            task_workspace::move_task_to_priority,
            task_workspace::move_task_to_date,
            task_workspace::create_task_lane,
            task_workspace::update_task_lane,
            task_workspace::delete_task_lane,
            task_workspace::reorder_task_lanes,
            task_workspace::set_default_task_lane,
            task_workspace::create_task_tag,
            task_workspace::update_task_tag,
            task_workspace::archive_task_tag,
            task_workspace::delete_task_tag,
            task_workspace::set_task_view_preferences,
    task_workspace::set_task_status,
    task_workspace::set_task_project,
    task_workspace::set_task_assignee,
    meetings::list_meetings,
    meetings::save_meeting,
    meetings::delete_meeting,
        meetings::delete_meetings,
    meetings::export_meeting,
    meetings::list_meeting_series,
    meetings::save_meeting_series,
    meetings::delete_meeting_series,
    meetings::generate_meeting_occurrences,
    meetings::seed_meeting_plan,
    meetings::export_meeting_actions,
    meetings::export_meeting_schedule,
    meetings::meeting_agenda_suggestions,
    meetings::meeting_report,
    meetings::export_meeting_report,
    task_workspace::list_task_events,
    task_workspace::set_task_delegate,
    task_workspace::list_tasks_assigned_to,
    task_workspace::list_tasks_delegated_by,
    task_workspace::list_task_archive,
    task_workspace::export_task_archive,
    task_workspace::set_task_archive_reason,
    task_workspace::purge_tasks,
    projects::list_projects,
    projects::create_project,
    projects::update_project,
    projects::archive_project,
    projects::restore_project,
    reports::get_task_report,
    reports::export_task_report,
            notes::list_notes,
            monitors::list_monitors,
            monitors::list_monitor_wallpaper_areas,
            notes::create_note,
            notes::update_note,
            notes::delete_note,
            attachments::save_attachment,
            attachments::read_attachment,
            attachments::list_attachments,
            attachments::open_attachment,
            attachments::collect_attachment_garbage,
            stickers::get_sticker_board,
            stickers::save_sticker_board,
            stickers::upload_sticker_image,
            stickers::read_sticker_image,
            stickers::discard_sticker_images,
            commands::get_app_settings,
            commands::update_app_settings,
            feedback::open_external,
            update::check_for_update,
            update::install_update,
            layout::list_module_layout,
            layout::save_module_layout,
            plants::list_plants,
            plants::create_plant,
            plants::update_plant,
            plants::delete_plant,
            plants::water_plant,
            books::list_books,
            books::create_book,
            books::update_book,
            books::delete_book,
            books::read_book_cover,
            lessons::list_lessons,
            lessons::create_lesson,
            lessons::update_lesson,
            lessons::delete_lesson,
            lessons::log_lesson_recurrence,
            lessons::list_lesson_taxonomy,
            lessons::create_lesson_taxonomy,
            lessons::update_lesson_taxonomy,
            lessons::delete_lesson_taxonomy,
            finance::list_finance_entries,
            finance::create_finance_entry,
            finance::update_finance_entry,
            finance::delete_finance_entry,
            finance::add_finance_payment,
            finance::update_finance_payment,
            finance::delete_finance_payment,
            contacts::list_contacts,
            contacts::create_contact,
            contacts::update_contact,
            contacts::delete_contact,
            contacts::export_contacts,
            contacts::import_contacts,
            contacts::export_contacts_vcard,
            contacts::import_contacts_vcard,
            contact_categories::list_contact_categories,
            contact_categories::create_contact_category,
            contact_categories::update_contact_category,
            contact_categories::delete_contact_category,
            focus::create_focus_session,
            focus::list_focus_sessions,
            focus::get_focus_statistics,
            focus_timer::get_focus_timer_snapshot,
            focus_timer::start_focus_timer,
            focus_timer::pause_focus_timer,
            focus_timer::resume_focus_timer,
            focus_timer::cancel_focus_timer,
            focus_timer::get_pending_focus_completion,
            focus_timer::acknowledge_focus_completion,
            events::list_events_in_range,
            events::create_event,
            events::update_event,
            events::delete_event,
            categories::list_categories,
            categories::create_category,
            categories::update_category,
            categories::delete_category,
            subscriptions::list_calendar_subscriptions,
            subscriptions::create_calendar_subscription,
            subscriptions::update_calendar_subscription,
            subscriptions::delete_calendar_subscription,
            subscriptions::subscribe_remote_calendar,
            subscriptions::update_subscription_display,
            subscriptions::list_remote_calendars,
            axelor::list_axelor_models,
            axelor::list_axelor_servers,
            axelor::create_axelor_subscription,
            oauth::start_oauth_login,
            oauth::list_oauth_accounts,
            oauth::disconnect_oauth_account,
            subscription_sync::refresh_calendar_subscription,
            subscriptions::list_external_events_in_range,
            remote_events::create_remote_event,
            remote_events::update_remote_event,
            remote_events::delete_remote_event,
            wallpaper::enter_wallpaper_mode,
            wallpaper::enter_foreground_mode,
            quick_panel::toggle_status_island_details,
            quick_panel::toggle_nowly_panel,
            quick_panel::hover_status_island_details,
            quick_panel::close_status_island_details,
            quick_panel::begin_status_island_drag,
            quick_panel::drag_status_island,
            quick_panel::end_status_island_drag,
            screenshot_shortcuts::screenshot_shortcut_status,
            screenshot_shortcuts::screenshot_shortcut_recording,
            screen_capture::history::commands::list_screenshot_history,
            screen_capture::history::commands::copy_screenshot_history,
            screen_capture::history::commands::delete_screenshot_history,
            screen_capture::history::commands::open_screenshot_folder,
            quick_panel::toggle_bar_menu,
            screenshot_windows::open_screenshot_history,
            quick_create::open_quick_create,
            quick_create::get_quick_create_request,
            quick_create::quick_create_layout,
            quick_create::close_quick_create,
            screen_capture::start_screen_capture,
            screen_capture::cancel_screen_capture,
            screen_capture::describe_capture_frame,
            screen_capture::capture_window_ready,
            screen_capture::capture_window_failed,
            screen_capture::stage_capture_overlay,
            screen_capture::pin_capture,
            screenshot_pins::capture_pin_image,
            screenshot_pins::zoom_capture_pin,
            screen_capture::copy_capture_to_clipboard,
            screen_capture::save_capture_to_file,
            screen_capture::scroll::scroll_capture,
            screen_capture::scroll::scroll_capture_image,
            screen_capture::render_mosaic_preview,
            screen_capture::copy_capture_color,
            status_island::get_status_island_snapshot,
            status_island::acknowledge_status_island_reminder,
            status_island::set_status_island_visibility,
            status_island::dismiss_status_island_reminder,
            status_island::consume_status_island_reminder,
            status_island::acknowledge_alarm_notice,
            status_island::snooze_alarm_notice,
            status_island::set_status_island_presence,
            quick_panel::get_status_island_presentation,
            quick_panel::finish_status_island_presentation,
            quick_panel::finish_status_island_details,
            status_island::set_status_island_primary,
            status_island::open_status_island_event,
            status_island::open_status_island_task,
            status_island::start_status_island_focus,
            status_island::pause_status_island_focus,
            status_island::resume_status_island_focus,
            window_lifecycle::get_window_mode,
            time::commands::get_time_settings,
            time::commands::save_time_settings,
            time::commands::list_alarms,
            time::commands::create_alarm,
            time::commands::update_alarm,
            time::commands::delete_alarm
            ]);
            move |invoke| {
                if !screenshot_pins::allows_command(invoke.message.webview().label(), invoke.message.command()) {
                    invoke.resolver.reject("This screenshot surface cannot invoke that command.");
                    return true;
                }
                handler(invoke)
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run RESA");
}

/// The phone's reminder alarms.
///
/// A background thread only runs while the process lives, and Android is free
/// to kill it at any moment. Arming an `AlarmManager` alarm per reminder is
/// what makes a calendar reminder ring while the app is closed; the Kotlin
/// side (`ReminderAlarms` / `ReminderReceiver`) posts the notification.
#[cfg(target_os = "android")]
mod android_alarms {
    use jni::objects::{JObject, JValue};
    use tauri::{AppHandle, Manager};

    const CLASS: &str = "com.resa.app.ReminderAlarms";

    /// Runs `call` on the webview thread with this process's `JNIEnv` and the
    /// Android activity, which doubles as the `Context` the alarm helpers need.
    ///
    /// Tauri owns the Java VM. `ndk_context` is never initialised by wry and
    /// panics when consulted from a background thread, so the webview handle is
    /// the supported way in.
    fn with_activity(
        app: &AppHandle,
        call: impl FnOnce(&mut jni::JNIEnv<'_>, &JObject<'_>) + Send + 'static,
    ) {
        let window = app
            .get_webview_window("main")
            .or_else(|| app.webview_windows().into_values().next());
        let Some(window) = window else {
            eprintln!("android_alarms: no webview window");
            return;
        };
        let sent = window.with_webview(move |webview| {
            webview
                .jni_handle()
                .exec(move |env, activity, _| call(env, activity));
        });
        if let Err(error) = sent {
            eprintln!("android_alarms: with_webview failed: {error}");
        }
    }

    /// Resolves a class through the application's own class loader.
    ///
    /// `FindClass` from a thread that Rust attached to the JVM uses the boot
    /// class loader and fails with `NoClassDefFoundError` for app classes, so
    /// the loader is taken from the activity instead.
    fn app_class<'local>(
        env: &mut jni::JNIEnv<'local>,
        activity: &JObject<'_>,
        name: &str,
    ) -> Option<jni::objects::JClass<'local>> {
        let loader = env
            .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
            .ok()?
            .l()
            .ok()?;
        let name = env.new_string(name).ok()?;
        env.call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[(&name).into()],
        )
        .ok()?
        .l()
        .ok()
        .map(jni::objects::JClass::from)
    }

    pub fn schedule(app: &AppHandle, id: &str, title: &str, body: &str, fire_at_millis: i64) {
        let (id, title, body) = (id.to_owned(), title.to_owned(), body.to_owned());
        with_activity(app, move |env, context| {
            let Some(class) = app_class(env, context, CLASS) else {
                eprintln!("android_alarms: class not found");
                return;
            };
            let (Ok(id), Ok(title), Ok(body)) = (
                env.new_string(id),
                env.new_string(title),
                env.new_string(body),
            ) else {
                return;
            };
            let result = env.call_static_method(
                class,
                "schedule",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V",
                &[
                    JValue::Object(context),
                    JValue::Object(&JObject::from(id)),
                    JValue::Object(&JObject::from(title)),
                    JValue::Object(&JObject::from(body)),
                    JValue::Long(fire_at_millis),
                ],
            );
            if result.is_err() {
                let _ = env.exception_describe();
                env.exception_clear();
            }
        });
    }

    pub fn cancel(app: &AppHandle, id: &str) {
        let id = id.to_owned();
        with_activity(app, move |env, context| {
            let Some(class) = app_class(env, context, CLASS) else {
                eprintln!("android_alarms: class not found");
                return;
            };
            let Ok(id) = env.new_string(id) else { return };
            let result = env.call_static_method(
                class,
                "cancel",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(context), JValue::Object(&JObject::from(id))],
            );
            if result.is_err() {
                let _ = env.exception_describe();
                env.exception_clear();
            }
        });
    }
}

/// Android entry point.
///
/// The mobile build keeps the whole data layer (SQLite, calendar, tasks,
/// contacts, books, plants, focus timer, subscriptions) and drops every
/// desktop-only surface: wallpaper, multi-monitor layout, screen capture,
/// status island, tray, global shortcuts, autostart and auto-update. The
/// frontend is the same bundled web app; the mobile shell renders its own
/// layout on top of it.
#[cfg(target_os = "android")]
fn run_mobile() {
    use tauri_plugin_notification::NotificationExt;

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(assistant::commands::Requests::default())
        // The vault key lives in memory, exactly like the desktop build; the
        // phone just has no wallpaper/tray state to register alongside it.
        .manage(vault::VaultSession::default())
        .setup(|app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            if let Ok(roaming) = app.path().data_dir() {
                db::adopt_legacy_app_data(&app_dir, &roaming.join("com.nowly.app"));
            }
            std::fs::create_dir_all(&app_dir).expect("failed to create app data dir");
            db::adopt_legacy_database(&app_dir);
            let database_path = app_dir.join(db::DATABASE_FILE);
            let mut connection =
                open_database(database_path.clone()).expect("failed to open database");
            if let Err(error) = stickers::collect_startup_garbage(
                &mut connection,
                &stickers::stickers_dir(&app_dir),
            ) {
                eprintln!("sticker startup garbage collection failed: {}", error.message);
            }
            if let Err(error) = attachments::collect_garbage(
                &connection,
                &attachments::attachments_dir(&app_dir),
            ) {
                eprintln!("attachment garbage collection failed: {}", error.message);
            }
            app.manage(AppDb(Mutex::new(connection)));
            app.manage(Mutex::new(focus_timer::FocusTimerCoordinator::default()));

            let timer_handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut previous = None;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    let (completed, current) = timer_handle
                        .state::<focus_timer::ManagedFocusTimer>()
                        .lock()
                        .ok()
                        .map(|mut timer| {
                            let now = std::time::Instant::now();
                            let completed = timer.poll(now);
                            (completed, Some(timer.status_snapshot(now)))
                        })
                        .unwrap_or((None, None));
                    if current != previous {
                        if let Some(snapshot) = current.as_ref() {
                            let _ = timer_handle.emit("focus-timer-updated", snapshot);
                        }
                        previous = current;
                    }
                    if let Some(snapshot) = completed {
                        let _ = timer_handle
                            .notification()
                            .builder()
                            .title("RESA")
                            .body("پایان جلسهٔ تمرکز")
                            .show();
                        let _ = timer_handle.emit("focus-session-completed", snapshot);
                    }
                }
            });

            let reminder_handle = app.handle().clone();
            std::thread::spawn(move || {
                // Android 13+ asks once; the answer is remembered by the OS.
                // The plugin call blocks until the activity answers, so it runs
                // on its own thread and never stalls the reminder poller.
                let permission_handle = reminder_handle.clone();
                std::thread::spawn(move || {
                    let _ = permission_handle.notification().request_permission();
                });
                // Reminders handed to AlarmManager, keyed by reminder identity,
                // with the fire time each was armed for and the moment it was
                // last seen among the upcoming ones.
                let mut armed: std::collections::HashMap<String, (i64, std::time::Instant)> =
                    std::collections::HashMap::new();
                let mut first_pass = true;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    // `chrono::Local` cannot be trusted on Android (no TZ in the
                    // environment), so the wall clock is derived from the device
                    // zone, which is the same zone the events are stored in.
                    let now = timezone::utc_to_wall(chrono::Utc::now(), timezone::device_tz());

                    // The very first pass silently consumes anything already
                    // due: it was armed on a previous run and the OS rang it,
                    // so repeating it here would be a second notification.
                    if first_pass {
                        first_pass = false;
                        if let Ok(connection) = reminder_handle.state::<AppDb>().0.lock() {
                            let _ = reminders::poll_due(&connection, now);
                        }
                    }

                    // Arm one OS alarm per upcoming reminder. This is what
                    // keeps a reminder ringing after Android has killed the
                    // app: the poller below only runs while the process lives.
                    // A month ahead covers the usual "set it and forget it"
                    // case; the list is sorted by fire time and capped so a
                    // huge calendar cannot flood AlarmManager.
                    let upcoming = match reminder_handle.state::<AppDb>().0.lock() {
                        Ok(connection) => reminders::upcoming_reminders(
                            &connection,
                            now,
                            chrono::Duration::days(30),
                        )
                        .unwrap_or_default(),
                        Err(error) => {
                            eprintln!("failed to lock calendar database for alarms: {error:?}");
                            Vec::new()
                        }
                    };
                    let mut next_armed = std::collections::HashMap::new();
                    for reminder in upcoming.iter().take(64) {
                        let fire_at = reminder.fire_at.timestamp_millis();
                        // Re-arming the same alarm every 20 seconds is pure
                        // churn; only touch AlarmManager when it is new or the
                        // event moved.
                        let unchanged = armed
                            .get(&reminder.key)
                            .is_some_and(|(armed_at, _)| *armed_at == fire_at);
                        if !unchanged {
                            android_alarms::schedule(
                                &reminder_handle,
                                &reminder.key,
                                &reminder.title,
                                &reminder.body,
                                fire_at,
                            );
                        }
                        next_armed
                            .insert(reminder.key.clone(), (fire_at, std::time::Instant::now()));
                    }
                    for (key, value) in armed.iter() {
                        if next_armed.contains_key(key) {
                            continue;
                        }
                        if value.1.elapsed() < std::time::Duration::from_secs(60) {
                            // It just left the upcoming window, i.e. it fired.
                            // Keep it for one more minute so the poller does
                            // not ring the same reminder a second time.
                            next_armed.insert(key.clone(), *value);
                        } else {
                            android_alarms::cancel(&reminder_handle, key);
                        }
                    }
                    armed = next_armed;

                    let notifications = match reminder_handle.state::<AppDb>().0.lock() {
                        Ok(connection) => match reminders::poll_due(&connection, now) {
                            Ok(notifications) => notifications,
                            Err(error) => {
                                eprintln!("failed to poll calendar reminders: {error:?}");
                                Vec::new()
                            }
                        },
                        Err(error) => {
                            eprintln!("failed to lock calendar database for reminders: {error:?}");
                            Vec::new()
                        }
                    };
                    let mut shown = false;
                    for notification in &notifications {
                        let key = reminders::reminder_key(
                            &notification.event_id,
                            &notification.occurrence_start_at,
                            notification.offset_minutes,
                        );
                        // The alarm already announced this one at its exact
                        // time; the poll is only a catch-up path.
                        if armed.contains_key(&key) {
                            continue;
                        }
                        let _ = reminder_handle
                            .notification()
                            .builder()
                            .title(notification.title.clone())
                            .body(reminders::mobile_body(now, &notification.start_at))
                            .show();
                        shown = true;
                    }
                    if shown {
                        let _ = reminder_handle.emit("calendar-reminders-due", ());
                    }
                }
            });

            let alarm_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let changed = match alarm_handle.state::<AppDb>().0.lock() {
                    Ok(mut connection) => {
                        match time::scheduler::poll(&mut connection, chrono::Utc::now()) {
                            Ok(outcome) => outcome.changed,
                            Err(error) => {
                                eprintln!("failed to poll time alarms: {error:?}");
                                false
                            }
                        }
                    }
                    Err(error) => {
                        eprintln!("failed to lock database for time alarms: {error:?}");
                        false
                    }
                };
                if changed {
                    let _ = alarm_handle.emit("time-alarms-changed", ());
                }
            });

            let subscription_handle = app.handle().clone();
            std::thread::spawn(move || {
                let _ =
                    subscription_sync::sync_all_db(subscription_handle.state::<AppDb>().inner());
                let _ = subscription_handle.emit("calendar-subscriptions-updated", ());
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    let changed = subscription_sync::sync_due_db(
                        subscription_handle.state::<AppDb>().inner(),
                    )
                    .unwrap_or(false);
                    if changed {
                        let _ = subscription_handle.emit("calendar-subscriptions-updated", ());
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            assistant::commands::assistant_get_config,
            assistant::commands::assistant_save_config,
            assistant::commands::assistant_interpret,
            assistant::commands::assistant_cancel_request,
            assistant::commands::assistant_revise,
            assistant::commands::assistant_cancel_plan,
            assistant::commands::assistant_execute,
            assistant::commands::assistant_undo,
            assistant::commands::assistant_history,
            assistant::commands::assistant_status,
            task_workspace::get_task_workspace_snapshot,
            task_workspace::create_task,
            task_workspace::update_task,
            task_workspace::delete_task,
            task_workspace::set_task_completed,
            task_workspace::set_task_recurrence,
            dashboard::get_dashboard_snapshot,
            entity_attachments::add_entity_attachment,
            entity_attachments::list_entity_attachments,
            entity_attachments::remove_entity_attachment,
            entity_links::list_entity_links,
            entity_links::add_entity_link,
            entity_links::remove_entity_link,
            entity_links::search_entity_links,
            timesheet::start_time_entry,
            timesheet::stop_time_entry,
            timesheet::get_running_time_entry,
            timesheet::list_time_entries,
            timesheet::get_time_summary,
            timesheet::delete_time_entry,
            search::search_all,
            backup::export_backup,
            backup::import_backup,
            backup::quick_export_backup,
            backup::read_backup_manifest,
            backup::backups_folder,
            backup::open_backups_folder,
            sync::sync_get_status,
            sync::sync_configure,
            sync::sync_apply_defaults,
            sync::sync_sign_in,
            sync::sync_sign_up,
            sync::sync_resend_verification,
            sync::sync_sign_out,
            sync::sync_set_enabled,
            sync::sync_now,
            sync::sync_workspace_list,
            sync::sync_workspace_create,
            sync::sync_workspace_switch,
            sync::sync_workspace_members,
            sync::sync_workspace_invite,
            sync::sync_workspace_accept,
            sync::sync_set_display_name,
            vault::vault_status,
            vault::vault_setup,
            vault::vault_unlock,
            vault::vault_lock,
            vault::vault_change_pin,
            vault::vault_list_documents,
            vault::vault_pick_files,
            vault::vault_import_document,
            vault::vault_import_document_bytes,
            vault::vault_update_document,
            vault::vault_delete_documents,
            vault::vault_read_document,
            vault::vault_save_copy,
            vault::vault_export_zip,
            vault::vault_open_document,
            profile::profile_get,
            profile::profile_save,
            profile::profile_export_vcard,
            task_workspace::move_task_to_lane,
            task_workspace::move_task_to_priority,
            task_workspace::move_task_to_date,
            task_workspace::create_task_lane,
            task_workspace::update_task_lane,
            task_workspace::delete_task_lane,
            task_workspace::reorder_task_lanes,
            task_workspace::set_default_task_lane,
            task_workspace::create_task_tag,
            task_workspace::update_task_tag,
            task_workspace::archive_task_tag,
            task_workspace::delete_task_tag,
            task_workspace::set_task_view_preferences,
            task_workspace::set_task_status,
            task_workspace::set_task_project,
            task_workspace::set_task_assignee,
            meetings::list_meetings,
            meetings::save_meeting,
            meetings::delete_meeting,
        meetings::delete_meetings,
            meetings::export_meeting,
            meetings::list_meeting_series,
            meetings::save_meeting_series,
            meetings::delete_meeting_series,
            meetings::generate_meeting_occurrences,
            meetings::seed_meeting_plan,
            meetings::export_meeting_actions,
            meetings::export_meeting_schedule,
            meetings::meeting_agenda_suggestions,
            meetings::meeting_report,
            meetings::export_meeting_report,
            task_workspace::list_task_events,
    task_workspace::set_task_delegate,
    task_workspace::list_tasks_assigned_to,
    task_workspace::list_tasks_delegated_by,
            task_workspace::list_task_archive,
            task_workspace::export_task_archive,
            task_workspace::set_task_archive_reason,
            task_workspace::purge_tasks,
            projects::list_projects,
            projects::create_project,
            projects::update_project,
            projects::archive_project,
            projects::restore_project,
            reports::get_task_report,
            reports::export_task_report,
            notes::list_notes,
            notes::create_note,
            notes::update_note,
            notes::delete_note,
            attachments::save_attachment,
            attachments::read_attachment,
            attachments::list_attachments,
            attachments::open_attachment,
            attachments::collect_attachment_garbage,
            stickers::get_sticker_board,
            stickers::save_sticker_board,
            stickers::upload_sticker_image,
            stickers::read_sticker_image,
            stickers::discard_sticker_images,
            commands::get_app_settings,
            commands::update_app_settings,
            layout::list_module_layout,
            layout::save_module_layout,
            plants::list_plants,
            plants::create_plant,
            plants::update_plant,
            plants::delete_plant,
            plants::water_plant,
            books::list_books,
            books::create_book,
            books::update_book,
            books::delete_book,
            books::read_book_cover,
            lessons::list_lessons,
            lessons::create_lesson,
            lessons::update_lesson,
            lessons::delete_lesson,
            lessons::log_lesson_recurrence,
            lessons::list_lesson_taxonomy,
            lessons::create_lesson_taxonomy,
            lessons::update_lesson_taxonomy,
            lessons::delete_lesson_taxonomy,
            finance::list_finance_entries,
            finance::create_finance_entry,
            finance::update_finance_entry,
            finance::delete_finance_entry,
            finance::add_finance_payment,
            finance::update_finance_payment,
            finance::delete_finance_payment,
            contacts::list_contacts,
            contacts::create_contact,
            contacts::update_contact,
            contacts::delete_contact,
            contacts::export_contacts,
            contacts::import_contacts,
            contacts::export_contacts_vcard,
            contacts::import_contacts_vcard,
            contact_categories::list_contact_categories,
            contact_categories::create_contact_category,
            contact_categories::update_contact_category,
            contact_categories::delete_contact_category,
            focus::create_focus_session,
            focus::list_focus_sessions,
            focus::get_focus_statistics,
            focus_timer::get_focus_timer_snapshot,
            focus_timer::start_focus_timer,
            focus_timer::pause_focus_timer,
            focus_timer::resume_focus_timer,
            focus_timer::cancel_focus_timer,
            focus_timer::get_pending_focus_completion,
            focus_timer::acknowledge_focus_completion,
            events::list_events_in_range,
            events::create_event,
            events::update_event,
            events::delete_event,
            categories::list_categories,
            categories::create_category,
            categories::update_category,
            categories::delete_category,
            subscriptions::list_calendar_subscriptions,
            subscriptions::create_calendar_subscription,
            subscriptions::update_calendar_subscription,
            subscriptions::delete_calendar_subscription,
            subscriptions::subscribe_remote_calendar,
            subscriptions::update_subscription_display,
            subscriptions::list_remote_calendars,
            axelor::list_axelor_models,
            axelor::list_axelor_servers,
            axelor::create_axelor_subscription,
            oauth::start_oauth_login,
            oauth::list_oauth_accounts,
            oauth::disconnect_oauth_account,
            subscription_sync::refresh_calendar_subscription,
            subscriptions::list_external_events_in_range,
            remote_events::create_remote_event,
            remote_events::update_remote_event,
            remote_events::delete_remote_event,
            time::commands::get_time_settings,
            time::commands::save_time_settings,
            time::commands::list_alarms,
            time::commands::create_alarm,
            time::commands::update_alarm,
            time::commands::delete_alarm
        ])
        .run(tauri::generate_context!())
        .expect("failed to run RESA");
}

#[cfg(test)]
mod tests {
    use super::{
        should_activate_tray, should_prevent_close, sync_window_visibility, TrayClickKind,
    };
    use tauri::tray::{MouseButton, MouseButtonState};

    #[test]
    fn reminders_use_nowly_bar_without_system_notification_access() {
        // Desktop reminders stay inside the Nowly Bar; only the Android shell
        // posts through the OS notification stack, so the desktop half of the
        // source and every non-Android dependency table must stay clean.
        let source = include_str!("lib.rs").split("#[cfg(test)]").next().unwrap();
        let desktop = source.split("/// Android entry point.").next().unwrap();
        assert!(!desktop.contains("send_native_notification"));
        assert!(!desktop.contains("ToastNotificationManager"));
        assert!(!desktop.contains("tauri_plugin_notification"));

        let manifest = include_str!("../Cargo.toml");
        assert!(!manifest.contains("tauri-winrt-notification"));
        assert!(!manifest.contains("UI_Notifications"));
        let android_header = "[target.'cfg(target_os = \"android\")'.dependencies]";
        let android_start = manifest.find(android_header).expect("android dependency table");
        let android_end = manifest[android_start..]
            .find("\n[")
            .map(|offset| android_start + offset)
            .unwrap_or(manifest.len());
        assert!(manifest[android_start..android_end].contains("tauri-plugin-notification"));
        let outside_android = format!("{}{}", &manifest[..android_start], &manifest[android_end..]);
        assert!(!outside_android.contains("tauri-plugin-notification"));

        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        assert!(capability["permissions"].as_array().unwrap().iter().all(|permission| {
            !permission.as_str().is_some_and(|name| name.starts_with("notification:"))
        }));
    }

    #[test]
    fn nowly_bar_close_requests_are_prevented() {
        assert!(should_prevent_close("quick-panel-handle"));
        assert!(!should_prevent_close("main"));
    }

    #[test]
    fn the_quick_create_window_shares_the_app_ipc_capability() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        assert!(capability["windows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|label| label == super::quick_create::LABEL));
    }

    #[test]
    fn quick_create_close_requests_go_through_the_dialog() {
        let source = include_str!("lib.rs").split("#[cfg(test)]").next().unwrap();
        let start = source.find("if window.label() == quick_create::LABEL").unwrap();
        let branch = &source[start..start + source[start..].find("return;").unwrap()];
        assert!(branch.contains("api.prevent_close()"));
        assert!(branch.contains("CLOSE_REQUESTED_EVENT"));
        // It has to return before the main window's hide-to-tray handling.
        assert!(start < source.find("request-overlay-cleanup").unwrap());
    }

    #[test]
    fn foreground_restore_resynchronizes_tauri_visibility() {
        let mut show_calls = 0;

        sync_window_visibility(|| {
            show_calls += 1;
            Ok(())
        })
        .expect("visibility synchronization should succeed");

        assert_eq!(show_calls, 1);
    }

    #[test]
    fn left_click_release_activates_main_window() {
        assert!(should_activate_tray(
            TrayClickKind::Single(MouseButtonState::Up),
            MouseButton::Left,
        ));
    }

    #[test]
    fn left_double_click_activates_main_window() {
        assert!(should_activate_tray(
            TrayClickKind::Double,
            MouseButton::Left,
        ));
    }

    #[test]
    fn right_click_does_not_activate_main_window() {
        assert!(!should_activate_tray(
            TrayClickKind::Single(MouseButtonState::Up),
            MouseButton::Right,
        ));
        assert!(!should_activate_tray(
            TrayClickKind::Double,
            MouseButton::Right,
        ));
    }

    #[test]
    fn left_mouse_down_does_not_activate_main_window() {
        assert!(!should_activate_tray(
            TrayClickKind::Single(MouseButtonState::Down),
            MouseButton::Left,
        ));
    }
}
