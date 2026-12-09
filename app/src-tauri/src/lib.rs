mod actions;
mod capture;
mod clipboard;
mod clipboard_history;
mod commands;
mod devmode;
mod drop;
mod eventlog;
mod eyes_fx;
mod fullscreen;
mod gaze;
mod hermes;
mod hint;
mod hotkeys;
mod menu;
mod platform;
mod settings;
mod update;
mod window;

use tauri::{Manager, WindowEvent};

pub fn run() {
    #[cfg(target_os = "linux")]
    platform::force_x11_backend();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkeys::handle)
                .build(),
        )
        .setup(|app| {
            let data_dir = devmode::data_dir(&app.path().data_dir()?);
            eventlog::init(&data_dir);
            let store = settings::Store::open(data_dir.clone());
            app.manage(store);
            app.manage(window::WindowState::default());
            app.manage(hotkeys::HotkeyState::default());
            app.manage(hermes::Hermes::default());
            app.manage(actions::Actions::default());
            app.manage(capture::NowState::default());
            app.manage(update::Updates::default());

            #[cfg(target_os = "macos")]
            {
                // No Dock icon or app menu (the bundle's Info.plist says so too; this covers
                // `tauri dev`), and the eyes follow the user to every Space.
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                if let Some(main) = app.get_webview_window(window::MAIN) {
                    let _ = main.set_visible_on_all_workspaces(true);
                    platform::join_fullscreen_spaces(&main);
                }
                platform::request_accessibility();
            }
            let handle = app.handle();
            let current = app.state::<settings::Store>().get();
            hotkeys::register_all(handle, &current);
            #[cfg(windows)]
            if let Some(main) = app.get_webview_window(window::MAIN) {
                if let Ok(hwnd) = main.hwnd() {
                    platform::plain_frame(platform::WindowHandle(hwnd.0 as isize));
                }
            }
            window::place_pill(handle)?;
            window::set_mode(handle, window::Mode::Pill)?;
            hermes::start(handle);
            commands::apply_launch_at_login(handle, current.launch_at_login);
            fullscreen::start(handle);
            hint::start(handle);
            eyes_fx::start(handle);
            platform::watch_clipboard();
            update::start(handle);
            Ok(())
        })
        .on_menu_event(menu::on_menu_event)
        .on_window_event(|window, event| {
            if window.label() == window::MAIN {
                match event {
                    WindowEvent::Moved(_) => window::on_moved(window.app_handle()),
                    WindowEvent::DragDrop(drag) => drop::on_drag_drop(window.app_handle(), drag),
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_set,
            commands::eyes_awake,
            commands::settings_reset,
            commands::pill_reset_position,
            commands::now_line,
            commands::screenshot,
            commands::window_mode,
            commands::window_shape,
            commands::window_layout,
            commands::window_drag,
            commands::open_window,
            commands::context_menu,
            commands::hotkeys_status,
            commands::hotkeys_altgr,
            commands::open_external,
            hermes::hermes_send,
            hermes::hermes_call,
            hermes::hermes_answer,
            hermes::hermes_status,
            hermes::hermes_home,
            hermes::hermes_open_home,
            commands::update_status,
            commands::update_check,
            commands::update_restart,
            commands::gaze_follow,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Odysseus")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                hermes::shutdown(app);
            }
        });
}
