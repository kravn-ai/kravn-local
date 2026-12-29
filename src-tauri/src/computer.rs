//! Usar la computadora: atiende acá a las conversaciones, porque macOS le da el permiso a la app, y muestra un aviso
//! con «Detener» arriba de todo mientras trabajan.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kravn_computer::desk::Desk;
use kravn_computer::mac::Mac;
use kravn_computer::serve;
use kravn_say::say;
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub type Computer = Arc<Desk<Mac>>;

const NOTICE: &str = "notice";
/// Solo mientras se usa: el resto del tiempo el atajo es de los demás programas.
const KEYS: &str = "Cmd+Alt+.";
const WIDTH: f64 = 420.0;

pub fn start(app: &AppHandle, data: &Path) {
    let desk: Computer = Desk::new(Mac::default(), say);
    app.manage(desk.clone());
    let (to, data) = (desk.clone(), data.to_path_buf());
    std::thread::spawn(move || {
        if let Err(e) = serve::run(to, &data, trust()) {
            eprintln!("No se va a poder usar la computadora: {e:#}");
        }
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut before = None;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let now = desk.status();
            if now != before {
                let (to, text) = (app.clone(), now.clone());
                let _ = app.run_on_main_thread(move || show(&to, text));
                before = now;
            }
        }
    });
}

/// Quién puede preguntar por el usuario: un Kravn con la misma firma que esta app.
fn trust() -> serve::Trust {
    #[cfg(debug_assertions)]
    if std::env::var_os("KRAVN_PROBE").is_some() {
        return |_| true;
    }
    kravn_computer::mac::trust::same_team
}

fn show(app: &AppHandle, text: Option<String>) {
    let window = app.get_webview_window(NOTICE);
    let keys = app.global_shortcut();
    let Some(text) = text else {
        let _ = keys.unregister(KEYS);
        window.map(|w| w.hide());
        return;
    };
    if !keys.is_registered(KEYS) {
        let made = keys.on_shortcut(KEYS, |app, _, e| if e.state == ShortcutState::Pressed { app.state::<Computer>().stop() });
        if let Err(e) = made {
            eprintln!("No se pudo usar el atajo para detener: {e}");
        }
    }
    if let Some(w) = window {
        let _ = (w.emit("doing", text), w.show());
        return;
    }
    let screen = app.primary_monitor().ok().flatten();
    let wide = screen.map_or(1440.0, |s| s.size().to_logical::<f64>(s.scale_factor()).width);
    let made = WebviewWindowBuilder::new(app, NOTICE, WebviewUrl::App("notice.html".into()))
        .title("Kravn").inner_size(WIDTH, 44.0).resizable(false).decorations(false)
        .position((wide - WIDTH) / 2.0, 40.0)
        .always_on_top(true).visible_on_all_workspaces(true).skip_taskbar(true)
        // El programa que se está usando sigue siendo el de adelante.
        .focused(false).focusable(false).accept_first_mouse(true)
        .build();
    match made {
        Ok(w) => drop(w.set_position(LogicalPosition::new((wide - WIDTH) / 2.0, 40.0))),
        Err(e) => eprintln!("No se pudo mostrar el aviso: {e}"),
    }
}

/// Qué se está haciendo, y el botón, en el idioma elegido.
#[tauri::command]
pub fn computer_doing(desk: State<Computer>) -> (String, String) {
    (desk.status().unwrap_or_default(), say("Detener"))
}

#[tauri::command]
pub fn computer_stop(desk: State<Computer>) {
    desk.stop();
}
