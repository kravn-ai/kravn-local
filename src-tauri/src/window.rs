//! La ventana y lo que pide: proyectos, conversaciones y ajustes. Se abre y se cierra sin tocar el trabajo en curso.

use std::sync::Arc;

use kravn_protocol::ChatInfo;
use kravn_say::say;
use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{ActivationPolicy, AppHandle, LogicalSize, Manager, State, TitleBarStyle, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_opener::OpenerExt;

use crate::panes;
use crate::system::{self, Kravn};

const SIZE: (f64, f64) = (1180.0, 780.0);

pub fn show(app: &AppHandle) {
    in_dock(app, true);
    if let Some(w) = app.get_webview_window("main") {
        let _ = (w.unminimize(), w.show(), w.set_focus());
        return;
    }
    let k = app.state::<Arc<Kravn>>().inner().clone();
    let (w, h) = k.prefs.lock().unwrap().size.unwrap_or(SIZE);
    let made = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Kravn").inner_size(w, h).min_inner_size(620.0, 420.0)
        .title_bar_style(TitleBarStyle::Overlay).hidden_title(true)
        // Las imágenes que se sueltan las recibe el chat.
        .disable_drag_drop_handler()
        .build();
    let window = match made {
        Ok(w) => w,
        Err(e) => return eprintln!("No se pudo abrir la ventana: {e}"),
    };
    let (app, w) = (app.clone(), window.clone());
    window.on_window_event(move |e| match e {
        WindowEvent::CloseRequested { .. } => {
            if let (Ok(size), Ok(scale)) = (w.inner_size(), w.scale_factor()) {
                let size: LogicalSize<f64> = size.to_logical(scale);
                k.change(|p| p.size = Some((size.width, size.height)));
            }
        }
        WindowEvent::Destroyed => {
            panes::close_all(&app);
            in_dock(&app, false);
        }
        _ => {}
    });
}

/// Sin ventana queda solo en la barra de arriba, sin ocupar lugar en el Dock.
pub fn in_dock(app: &AppHandle, yes: bool) {
    let _ = app.set_activation_policy(if yes { ActivationPolicy::Regular } else { ActivationPolicy::Accessory });
}

pub fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str, keys: Option<&str>| MenuItem::with_id(app, id, say(text), true, keys);
    let line = || PredefinedMenuItem::separator(app);
    Menu::with_items(app, &[
        &Submenu::with_items(app, "Kravn", true, &[
            &item("settings", "Ajustes", Some("Cmd+,"))?, &item("updates", "Buscar actualizaciones", None)?, &line()?,
            &PredefinedMenuItem::hide(app, Some(&say("Ocultar Kravn")))?, &line()?,
            &item("close", "Cerrar la ventana y seguir trabajando", Some("Cmd+Q"))?, &item("off", "Apagar Kravn", None)?,
        ])?,
        &Submenu::with_items(app, say("Conversación"), true, &[&item("new", "Nueva conversación", Some("Cmd+N"))?, &item("folder", "Abrir carpeta…", Some("Cmd+O"))?, &line()?, &item("shut", "Cerrar conversación", Some("Cmd+W"))?])?,
        &Submenu::with_items(app, say("Vista"), true, &[
            &item("talk", "Chat", Some("Cmd+1"))?, &item("work", "Code", Some("Cmd+2"))?, &line()?, &item("search", "Buscar", Some("Cmd+K"))?,
            &item("back", "Atrás", Some("Cmd+["))?, &item("forward", "Adelante", Some("Cmd+]"))?, &line()?, &item("side", "Mostrar u ocultar la lista", Some("Cmd+B"))?,
        ])?,
        &Submenu::with_items(app, say("Edición"), true, &[
            &PredefinedMenuItem::undo(app, Some(&say("Deshacer")))?, &PredefinedMenuItem::redo(app, Some(&say("Rehacer")))?, &line()?,
            &PredefinedMenuItem::cut(app, Some(&say("Cortar")))?, &PredefinedMenuItem::copy(app, Some(&say("Copiar")))?,
            &PredefinedMenuItem::paste(app, Some(&say("Pegar")))?, &PredefinedMenuItem::select_all(app, Some(&say("Seleccionar todo")))?,
        ])?,
    ])
}

/// Lo que se elige en el menú o en la barra de arriba.
pub fn chosen(app: &AppHandle, id: &str) {
    match id {
        "show" => show(app),
        "close" => drop(app.get_webview_window("main").map(|w| w.close())),
        "off" => turn_off(app.clone()),
        "update" => crate::update::update_restart(app.clone()),
        "updates" => {
            chosen(app, "settings");
            tauri::async_runtime::spawn(crate::update::update_look(app.clone()));
        }
        "settings" | "new" | "folder" | "shut" | "talk" | "work" | "search" | "back" | "forward" | "side" => {
            let open = app.get_webview_window("main").is_some();
            show(app);
            // Recién abierta todavía no escucha, y ya muestra lo necesario para empezar.
            if open {
                panes::tell(app, json!({"kind": id}));
            }
        }
        _ => {
            if let Some((cwd, chat)) = id.strip_prefix("chat|").and_then(|c| c.split_once('|')).map(|(chat, cwd)| (cwd, chat)) {
                go(app, cwd, chat);
            }
        }
    }
}

/// Muestra una conversación, con la ventana abierta o no.
pub fn go(app: &AppHandle, cwd: &str, chat: &str) {
    if app.get_webview_window("main").is_none() {
        let k = app.state::<Arc<Kravn>>();
        let open = crate::prefs::Open { cwd: cwd.into(), chat: chat.into(), title: String::new() };
        k.change(|p| {
            if !p.open.iter().any(|o| o.chat == open.chat) {
                p.open.push(open);
            }
            p.front = chat.into();
        });
        return show(app);
    }
    show(app);
    panes::tell(app, json!({"kind": "open", "cwd": cwd, "chat": chat}));
}

/// Todo lo que la ventana necesita al abrirse.
#[tauri::command]
pub async fn start(k: State<'_, Arc<Kravn>>) -> Result<Value, ()> {
    let (data, home) = (k.data.clone(), k.home.clone());
    let used = tauri::async_runtime::spawn_blocking(move || kravn_core::history::projects(&data)).await.unwrap_or_default();
    let language = k.language();
    let texts = language.as_ref().map_or("{}".into(), |l| k.texts(&l.code));
    let languages: Vec<Value> = k.languages().iter().map(|l| json!({"code": l.code, "name": l.name})).collect();
    let p = k.prefs.lock().unwrap().clone();
    Ok(json!({
        "tag": language.map_or("es".into(), |l| l.tag), "texts": texts, "languages": languages, "home": home,
        "projects": p.list(used, &home), "general": k.general, "topics_home": k.topics, "topics": p.topics.iter().map(|t| k.topic(t)).collect::<Vec<_>>(), "pins": p.pins, "open": p.open, "front": p.front, "status": *k.status.lock().unwrap(),
        "settings": {"language": p.language, "theme": p.theme, "notifications": p.notifications, "login": p.login, "ctrl_enter": p.ctrl_enter, "suggestions": p.suggestions, "timestamps": p.timestamps},
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

#[tauri::command]
pub async fn chats(k: State<'_, Arc<Kravn>>, cwd: String) -> Result<Vec<ChatInfo>, ()> {
    let data = k.data.clone();
    Ok(tauri::async_runtime::spawn_blocking(move || kravn_core::history::list(&data, cwd.as_ref(), 14)).await.unwrap_or_default())
}

#[tauri::command]
pub async fn add_project(app: AppHandle, k: State<'_, Arc<Kravn>>) -> Result<Option<String>, ()> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |f| drop(tx.send(f)));
    let Some(path) = rx.await.ok().flatten().and_then(|f| f.into_path().ok()).map(|p| p.display().to_string()) else { return Ok(None) };
    k.change(|p| {
        p.hidden.retain(|h| *h != path);
        p.projects.retain(|o| *o != path);
        p.projects.push(path.clone());
    });
    Ok(Some(path))
}

/// La saca de la lista. No borra nada.
#[tauri::command]
pub fn hide_project(k: State<Arc<Kravn>>, cwd: String) {
    k.change(|p| {
        p.projects.retain(|o| *o != cwd);
        p.hidden.push(cwd);
    });
}

/// Qué chat está adelante.
#[tauri::command]
pub fn arrange(k: State<Arc<Kravn>>, front: String) {
    k.change(|p| p.front = front);
}

#[tauri::command]
pub fn set(app: AppHandle, k: State<Arc<Kravn>>, key: String, value: String) {
    let on = value == "true";
    k.change(|p| match key.as_str() {
        "language" => p.language = value,
        "theme" => p.theme = value,
        "notifications" => p.notifications = on,
        "login" => p.login = on,
        "ctrl_enter" => p.ctrl_enter = on,
        "suggestions" => p.suggestions = on,
        "timestamps" => p.timestamps = on,
        _ => {}
    });
    match key.as_str() {
        "login" => system::keep_at_login(&k),
        // Los menús y los textos se arman al abrir. El agente no se entera: el trabajo sigue.
        "language" => app.restart(),
        _ => {}
    }
}

/// Solo páginas y correo: un enlace del chat no puede abrir programas ni archivos.
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) {
    if ["https://", "http://", "mailto:"].iter().any(|s| url.starts_with(s)) {
        let _ = app.opener().open_url(url, None::<&str>);
    }
}

/// Cierra la app y el agente. Si hay trabajo en curso, primero pregunta.
#[tauri::command]
pub fn turn_off(app: AppHandle) {
    let k = app.state::<Arc<Kravn>>().inner().clone();
    let busy = k.status.lock().unwrap().iter().filter(|c| c.busy).count();
    let off = move |app: &AppHandle| {
        if let Some(link) = k.link.lock().unwrap().as_ref() {
            let _ = link.send(json!({"type": "quit"}).to_string());
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            // Que el pedido llegue antes de cerrar.
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            // Tarda unos segundos: que no quede una ventana que ya no contesta.
            let _ = app.get_webview_window("main").map(|w| w.hide());
            let at = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || crate::update::on_quit(&at)).await;
            app.exit(0);
        });
    };
    if busy == 0 {
        return off(&app);
    }
    let text = if busy == 1 { say("Hay una conversación trabajando y se va a detener.") } else { say(&format!("Hay {busy} conversaciones trabajando y se van a detener.")) };
    let after = app.clone();
    app.dialog().message(text).title(say("Apagar Kravn")).buttons(MessageDialogButtons::OkCancelCustom(say("Apagar"), say("Cancelar"))).show(move |yes| if yes { off(&after) });
}
