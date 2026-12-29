//! El estado de todas las conversaciones: los avisos y el ícono de la barra de arriba. Mientras la app esté abierta,
//! mantiene prendido al agente.

use std::sync::Arc;
use std::time::Duration;

use kravn_core::agent::{self, Hello, Status};
use kravn_say::say;
use serde_json::{json, Value};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_notification::NotificationExt;

use crate::panes::tell;
use crate::system::Kravn;

const TRAY: &str = "kravn";

pub fn tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id(TRAY).icon_templated(icon).tooltip("Kravn").menu(&menu(app, &[])?).build(app)?;
    Ok(())
}

fn menu(app: &AppHandle, all: &[Status]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::with_items(app, &[&MenuItem::with_id(app, "show", say("Abrir Kravn"), true, None::<&str>)?, &PredefinedMenuItem::separator(app)?])?;
    if app.state::<crate::update::Updates>().ready().is_some() {
        menu.append(&MenuItem::with_id(app, "update", say("Reiniciar para actualizar"), true, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let working: Vec<&Status> = all.iter().filter(|c| c.busy).collect();
    if working.is_empty() {
        menu.append(&MenuItem::new(app, say("Nada en curso"), false, None::<&str>)?)?;
    }
    for c in working.iter().take(8) {
        let what = if c.waiting { say("Te espera: {}") } else { say("Trabajando: {}") };
        // Un `&` en el menú marca la letra de un atajo.
        let place = app.state::<Arc<Kravn>>().project(&c.cwd).map(|p| format!(" ({p})")).unwrap_or_default();
        let text = what.replace("{}", &format!("{}{place}", short(&c.title))).replace('&', "&&");
        menu.append(&MenuItem::with_id(app, format!("chat|{}|{}", c.chat, c.cwd), text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "off", say("Apagar Kravn"), true, None::<&str>)?)?;
    Ok(menu)
}

/// El menú de arriba, con lo último que se sabe.
pub fn redraw(app: &AppHandle) {
    let all = app.state::<Arc<Kravn>>().status.lock().unwrap().clone();
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), menu(app, &all)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn short(title: &str) -> String {
    let line = title.lines().next().unwrap_or_default();
    if line.chars().count() > 40 { format!("{}…", line.chars().take(39).collect::<String>()) } else { line.into() }
}

/// Conectada mientras la app esté abierta. Si el agente se cae, conectarse lo vuelve a prender.
pub async fn run(app: AppHandle) {
    let k = app.state::<Arc<Kravn>>().inner().clone();
    loop {
        let hello = Hello { watch: true, ..k.hello().await };
        match agent::connect(&k.data, &hello).await {
            Ok(mut link) => {
                *k.link.lock().unwrap() = Some(link.tx.clone());
                while let Some(line) = link.rx.recv().await {
                    let v = serde_json::from_str::<Value>(&line).unwrap_or_default();
                    if v["type"] == "bye" {
                        return;
                    }
                    if let Ok(all) = serde_json::from_value::<Vec<Status>>(v["chats"].clone()) {
                        news(&app, &k, all);
                    }
                }
            }
            Err(e) => eprintln!("{e:#}"),
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn news(app: &AppHandle, k: &Kravn, all: Vec<Status>) {
    let before = std::mem::replace(&mut *k.status.lock().unwrap(), all.clone());
    tell(app, json!({"kind": "status", "chats": all}));
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), menu(app, &all)) {
        let _ = tray.set_menu(Some(menu));
        let waiting = all.iter().filter(|c| c.waiting).count();
        let _ = tray.set_title((waiting > 0).then(|| waiting.to_string()));
    }
    if !k.prefs.lock().unwrap().notifications {
        return;
    }
    let focused = app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
    let here: Vec<String> = k.panes.lock().unwrap().values().map(|p| p.chat.clone()).collect();
    for (what, c) in changes(&before, &all) {
        // Lo que muestra otra pantalla lo avisa esa. Lo de esta ventana, solo si no se está usando.
        if if here.contains(&c.chat) { !focused } else { !c.seen } {
            let _ = app.notification().builder().title(say(what)).body(format!("{}{}", short(&c.title), k.project(&c.cwd).map(|p| format!(" · {p}")).unwrap_or_default())).show();
        }
    }
}

fn changes<'a>(before: &[Status], now: &'a [Status]) -> Vec<(&'static str, &'a Status)> {
    now.iter().filter_map(|c| {
        let old = before.iter().find(|o| o.chat == c.chat);
        if c.waiting && !old.is_some_and(|o| o.waiting) {
            return Some(("Kravn te espera", c));
        }
        (!c.busy && old.is_some_and(|o| o.busy)).then_some(("Kravn terminó", c))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_only_what_changed() {
        let c = |chat: &str, busy: bool, waiting: bool| Status { chat: chat.into(), cwd: "/a".into(), title: "t".into(), busy, waiting, seen: false };
        let before = [c("1", true, false), c("2", true, true), c("3", false, false)];
        let now = [c("1", true, true), c("2", true, true), c("3", false, false), c("4", true, false)];
        assert_eq!(changes(&before, &now).iter().map(|x| (x.0, x.1.chat.as_str())).collect::<Vec<_>>(), [("Kravn te espera", "1")]);
        assert_eq!(changes(&now, &before[..0]), []);
        assert_eq!(changes(&now, &[c("1", false, false)])[0].0, "Kravn terminó");
    }
}
