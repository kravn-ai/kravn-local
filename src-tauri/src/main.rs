//! Kravn para el escritorio: la ventana, el ícono de la barra de arriba y el agente siempre prendido.
//!
//! El agente es un programa aparte (`kravn-core agent`). La app lo prende, lo vuelve a prender si se cae y sigue en la
//! barra al cerrar la ventana. Con `--hidden` arranca sin ventana, como al iniciar la Mac.

mod chats;
mod computer;
mod diff;
mod panes;
mod prefs;
#[cfg(debug_assertions)]
mod probe;
mod system;
mod topics;
mod update;
mod watch;
mod window;

use std::sync::Arc;

use tauri::{Manager, RunEvent};

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default())
        .invoke_handler(tauri::generate_handler![
            window::start, window::chats, window::add_project, window::hide_project, window::set, window::arrange, window::open_url, window::turn_off,
            chats::pin, chats::chat_edit, chats::chat_delete, chats::chat_move, chats::search,
            topics::topic_save, topics::topic_add, topics::topic_remove, topics::topic_delete,
            panes::pane_open, panes::pane_say, panes::pane_close,
            computer::computer_stop, computer::computer_doing,
            update::update_stage, update::update_look, update::update_fetch, update::update_seen, update::update_page, update::update_restart,
        ])
        .menu(window::menu)
        .on_menu_event(|app, e| window::chosen(app, e.id().as_ref()))
        .setup(|app| {
            let kravn = Arc::new(system::Kravn::new(app.path().resource_dir()?)?);
            kravn.choose_language();
            if let Err(e) = kravn.prepare_chats() {
                eprintln!("No se pudieron preparar los chats: {e}");
            }
            app.manage(kravn.clone());
            // Con el idioma ya elegido.
            app.set_menu(window::menu(app.handle())?)?;
            watch::tray(app.handle())?;
            system::keep_at_login(&kravn);
            computer::start(app.handle(), &kravn.data);
            tauri::async_runtime::spawn(watch::run(app.handle().clone()));
            let at = kravn.clone();
            tauri::async_runtime::spawn_blocking(move || system::connect_browsers(&at));
            tauri::async_runtime::spawn(update::run(app.handle().clone()));
            #[cfg(debug_assertions)]
            probe::listen(app.handle());
            // Después de actualizarse vuelve a la vista, aunque hubiera arrancado con la Mac.
            let back = std::mem::take(&mut kravn.prefs.lock().unwrap().show);
            if back {
                kravn.change(|_| {});
            }
            if !back && std::env::args().any(|a| a == "--hidden") {
                window::in_dock(app.handle(), false);
            } else {
                window::show(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Kravn");
    app.run(|app, event| match event {
        // Se cerró la ventana: sigue en la barra. Con un código, es que se pidió apagar.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Reopen { .. } => window::show(app),
        _ => {}
    });
}
