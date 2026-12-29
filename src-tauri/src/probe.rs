//! Solo en la versión de desarrollo: deja que `test/app.py` maneje la ventana. Lo que se instala no lo tiene.
//! Ejecuta `in.js` de la carpeta `KRAVN_PROBE` y deja la respuesta en `out.json`.

use std::path::PathBuf;
use std::time::Duration;

use tauri::{AppHandle, Listener, Manager};

pub fn listen(app: &AppHandle) {
    let Some(dir) = std::env::var_os("KRAVN_PROBE").map(PathBuf::from) else { return };
    let (app, out) = (app.clone(), dir.clone());
    app.listen("probe", move |e| {
        let _ = std::fs::write(out.join("out.tmp"), e.payload()).and_then(|()| std::fs::rename(out.join("out.tmp"), out.join("out.json")));
    });
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(40));
        // Un menú o la barra: no se pueden tocar desde la página.
        if let Ok(id) = std::fs::read_to_string(dir.join("menu")) {
            let _ = std::fs::remove_file(dir.join("menu"));
            let to = app.clone();
            let _ = app.run_on_main_thread(move || crate::window::chosen(&to, &id));
        }
        let (Some(w), Ok(js)) = (app.get_webview_window("main"), std::fs::read_to_string(dir.join("in.js"))) else { continue };
        let _ = std::fs::remove_file(dir.join("in.js"));
        let _ = w.eval(format!("(async () => {{ let r; try {{ r = {{ ok: await (async () => {{ {js} }})() ?? null }} }} catch (e) {{ r = {{ error: String(e) }} }} window.__TAURI__.event.emit('probe', r) }})()"));
    });
}
