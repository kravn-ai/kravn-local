//! Los chats de la ventana. Cada uno es una pantalla del agente, con el mismo panel que el editor y el navegador.
//! Hace de editor para ese panel, como `extension/main.js` en Kravn Code.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use kravn_core::agent;
use kravn_protocol::ASIDE;
use kravn_say::say;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::diff;
use crate::prefs::Open;
use crate::system::Kravn;

#[derive(Default)]
pub struct Pane {
    pub cwd: String,
    /// La conversación que muestra. Vacía: una nueva sin mensajes.
    pub chat: String,
    pub title: String,
    to: Option<UnboundedSender<String>>,
    /// Cambia con cada conexión: lo que llega tarde de la anterior se descarta.
    turn: u64,
    chats: HashSet<String>,
    busy: HashSet<String>,
    /// Comparaciones pedidas al núcleo.
    comparing: HashSet<String>,
    asked: u64,
}

const NEED_PLACE: &[&str] = &["list_models", "find_files", "list_chats", "open_chat", "delete_chat", "edit_chat", "fork_chat", "aside", "list_outside", "import", "search_chats", "merge", "restore", "send", "ready", "list_sessions"];

/// A la ventana. `kind` dice qué es.
pub fn tell(app: &AppHandle, what: Value) {
    let _ = app.emit_to("main", "kravn", what);
}

fn to_panel(app: &AppHandle, id: &str, line: &str) {
    let _ = app.emit_to("main", "line", json!({"pane": id, "line": line}));
}

/// Lo que necesita el panel para arrancar: las preferencias del proyecto y los ajustes.
#[tauri::command]
pub fn pane_open(k: State<Arc<Kravn>>, id: String, cwd: String, chat: String) -> Value {
    let (tag, texts) = k.language().map_or(("es".into(), "{}".into()), |l| (l.tag, k.texts(&l.code)));
    let p = k.prefs.lock().unwrap();
    let mut chosen = p.chosen(&cwd);
    if Path::new(&cwd).starts_with(&k.topics) {
        // Un proyecto de Chat empieza con el modelo de los chats sueltos, no con el del código.
        let own = p.chosen.get(&cwd).cloned().unwrap_or_default();
        chosen = p.chosen(&k.general.display().to_string());
        chosen.remove("mode");
        chosen.extend(own);
    }
    let mut all = json!(chosen);
    all["chat"] = json!(chat);
    let flag = |on: bool| if on { "si" } else { "" };
    all["settings"] = json!({"language": tag, "texts": texts, "enter": if p.ctrl_enter { "ctrlEnter" } else { "enter" }, "timestamps": flag(p.timestamps), "suggestions": flag(p.suggestions), "folderless": flag(k.folderless(&cwd))});
    drop(p);
    k.panes.lock().unwrap().insert(id, Pane { cwd, chat, ..Default::default() });
    remember(&k);
    json!({"preferences": all})
}

#[tauri::command]
pub fn pane_close(k: State<Arc<Kravn>>, id: String) {
    // Al soltar la conexión, el agente sigue con lo que esté en curso.
    k.panes.lock().unwrap().remove(&id);
    remember(&k);
}

fn remember(k: &Kravn) {
    let mut open: Vec<(String, Open)> = k.panes.lock().unwrap().iter().filter(|(_, p)| !p.chat.is_empty()).map(|(id, p)| (id.clone(), Open { cwd: p.cwd.clone(), chat: p.chat.clone(), title: p.title.clone() })).collect();
    open.sort_by(|a, b| a.0.cmp(&b.0));
    k.change(|p| p.open = open.into_iter().map(|o| o.1).collect());
}

#[tauri::command]
pub async fn pane_say(app: AppHandle, k: State<'_, Arc<Kravn>>, id: String, line: String) -> Result<(), ()> {
    let Ok(mut v) = serde_json::from_str::<Value>(&line) else { return Ok(()) };
    let kind = v["type"].as_str().unwrap_or_default().to_string();
    let chat = v["chat"].as_str().unwrap_or_default().to_string();
    let mut out = vec![];
    {
        let mut panes = k.panes.lock().unwrap();
        let elsewhere = panes.iter().find(|(other, p)| **other != id && !chat.is_empty() && p.chat == chat).map(|(other, _)| other.clone());
        let Some(p) = panes.get_mut(&id) else { return Ok(()) };
        match kind.as_str() {
            "pick_files" => {
                let (app2, id) = (app.clone(), id.clone());
                app.dialog().file().set_directory(&p.cwd).pick_files(move |all| {
                    let paths: Vec<String> = all.into_iter().flatten().filter_map(|f| f.into_path().ok()).map(|f| f.display().to_string()).collect();
                    if !paths.is_empty() {
                        to_panel(&app2, &id, &json!({"type": "attach", "paths": paths}).to_string());
                    }
                });
                return Ok(());
            }
            // La configuración nueva vale desde el próximo mensaje: la conversación se retoma sola.
            "restart" => {
                if p.busy.is_empty() {
                    if let Some(to) = p.to.take() {
                        p.chats.drain().for_each(|c| drop(to.send(json!({"type": "close", "chat": c}).to_string())));
                    }
                }
                return Ok(());
            }
            "save" => {
                let (key, value) = (v["key"].as_str().unwrap_or_default(), v["value"].as_str().unwrap_or_default());
                if key == "chat" {
                    p.chat = value.into();
                    tell(&app, json!({"kind": "chat", "pane": id, "chat": value}));
                    drop(panes);
                    remember(&k);
                } else {
                    let cwd = p.cwd.clone();
                    drop(panes);
                    k.change(|p| p.choose(&cwd, key, value, !k.folderless(&cwd)));
                }
                return Ok(());
            }
            "title" => {
                p.title = v["text"].as_str().unwrap_or_default().trim().lines().next().unwrap_or_default().chars().take(80).collect();
                tell(&app, json!({"kind": "title", "pane": id, "title": p.title}));
                drop(panes);
                remember(&k);
                return Ok(());
            }
            "compare" => {
                tell(&app, json!({"kind": "diff", "pane": id, "permission": null}));
                for f in v["files"].as_array().into_iter().flatten() {
                    p.asked += 1;
                    let ask = format!("{id}-{}", p.asked);
                    p.comparing.insert(ask.clone());
                    out.push(json!({"type": "show_change", "cwd": p.cwd, "chat": chat, "id": ask, "path": f["path"], "before": f["before"]}));
                }
            }
            "preview" => {
                tell(&app, json!({"kind": "diff", "pane": id, "permission": v["permission"]}));
                for f in v["files"].as_array().into_iter().flatten() {
                    let text = |key: &str| f[key].as_str().unwrap_or_default();
                    tell(&app, json!({"kind": "diff_file", "pane": id, "file": diff::file(text("path"), text("before"), text("after"))}));
                }
                return Ok(());
            }
            "show_chat" => {
                tell(&app, match elsewhere {
                    Some(pane) => json!({"kind": "front", "pane": pane}),
                    None => json!({"kind": "open", "cwd": p.cwd, "chat": chat}),
                });
                return Ok(());
            }
            "open_chat" | "delete_chat" if elsewhere.is_some() => {
                // La misma conversación dos veces en la ventana confunde: se muestra la que ya está.
                tell(&app, json!({"kind": "front", "pane": elsewhere}));
                return Ok(());
            }
            _ => {
                if NEED_PLACE.contains(&kind.as_str()) {
                    v["cwd"] = json!(p.cwd);
                }
                match kind.as_str() {
                    "send" => {
                        p.chats.insert(chat.clone());
                        if !chat.starts_with(ASIDE) {
                            p.busy.insert(chat);
                        }
                    }
                    "close" => {
                        p.chats.remove(&chat);
                        p.busy.remove(&chat);
                    }
                    "decide" => tell(&app, json!({"kind": "diff_done", "pane": id, "permission": v["permission"]})),
                    _ => {}
                }
                out.push(v);
            }
        }
    }
    let to = connection(&app, &k, &id).await;
    for v in out {
        let _ = to.as_ref().map(|to| to.send(v.to_string()));
    }
    Ok(())
}

/// La conexión del chat con el agente, que se abre con lo primero que pide.
async fn connection(app: &AppHandle, k: &Arc<Kravn>, id: &str) -> Option<UnboundedSender<String>> {
    let mut panes = k.panes.lock().unwrap();
    let p = panes.get_mut(id)?;
    if let Some(to) = &p.to {
        return Some(to.clone());
    }
    let (tx, mut from) = unbounded_channel();
    let (back, mut lines) = unbounded_channel();
    p.to = Some(tx.clone());
    p.turn += 1;
    let turn = p.turn;
    drop(panes);
    let (app, k, id) = (app.clone(), k.clone(), id.to_string());
    let (app2, k2, id2) = (app.clone(), k.clone(), id.clone());
    tauri::async_runtime::spawn(async move {
        while let Some(line) = lines.recv().await {
            heard(&app2, &k2, &id2, turn, line);
        }
    });
    tauri::async_runtime::spawn(async move {
        let hello = k.hello().await;
        if agent::relay(&k.data, hello, &mut from, &back).await.is_err() {
            // Los que esperaban una respuesta no la van a tener.
            let lost: Vec<String> = match k.panes.lock().unwrap().get_mut(&id).filter(|p| p.turn == turn) {
                Some(p) => {
                    p.to = None;
                    p.busy.drain().collect()
                }
                None => return,
            };
            let message = say("El núcleo de Kravn se cerró. Volvé a enviar el mensaje para reiniciarlo.");
            to_panel(&app, &id, &json!({"type": "error", "chat": null, "message": message}).to_string());
            for chat in lost {
                to_panel(&app, &id, &json!({"type": "done", "chat": chat}).to_string());
            }
        }
    });
    Some(tx)
}

fn heard(app: &AppHandle, k: &Kravn, id: &str, turn: u64, line: String) {
    // Lo más común es un pedacito de texto: no hace falta mirarlo entero.
    let kind = line.strip_prefix(r#"{"type":""#).and_then(|l| l.split('"').next()).unwrap_or_default();
    let mut panes = k.panes.lock().unwrap();
    let Some(p) = panes.get_mut(id).filter(|p| p.turn == turn) else { return };
    match kind {
        "connected" | "welcome" => return,
        "diff" => {
            let v = serde_json::from_str::<Value>(&line).unwrap_or_default();
            if p.comparing.remove(v["id"].as_str().unwrap_or_default()) {
                let path = v["path"].as_str().unwrap_or_default();
                let now = std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let short = Path::new(path).strip_prefix(&p.cwd).map_or(path.into(), |s| s.display().to_string());
                tell(app, json!({"kind": "diff_file", "pane": id, "file": diff::file(&short, v["before"].as_str().unwrap_or_default(), &now)}));
            }
            return;
        }
        "imported" => {
            let v = serde_json::from_str::<Value>(&line).unwrap_or_default();
            tell(app, json!({"kind": "open", "cwd": p.cwd, "chat": v["chat"]}));
            return;
        }
        "started" | "asked" | "done" | "settled" | "history" | "sign_in" => {
            let v = serde_json::from_str::<Value>(&line).unwrap_or_default();
            let chat = v["chat"].as_str().unwrap_or_default().to_string();
            match kind {
                "started" | "asked" => drop(p.busy.insert(chat)),
                "history" => {
                    p.chats.insert(chat.clone());
                    if v["running"] == true {
                        p.busy.insert(chat);
                    }
                }
                "done" => {
                    p.busy.remove(&chat);
                    tell(app, json!({"kind": "diff_done", "pane": id, "permission": "*"}));
                }
                "settled" => tell(app, json!({"kind": "diff_done", "pane": id, "permission": v["id"]})),
                // La sesión es del programa de cada empresa: vale para todos los chats.
                _ if v["step"]["kind"] == "done" => {
                    panes.keys().for_each(|other| to_panel(app, other, &line));
                    return;
                }
                _ => {}
            }
        }
        _ => {}
    }
    to_panel(app, id, &line);
}

/// La ventana se cerró: el agente sigue con todo.
pub fn close_all(app: &AppHandle) {
    app.state::<Arc<Kravn>>().panes.lock().unwrap().clear();
}
