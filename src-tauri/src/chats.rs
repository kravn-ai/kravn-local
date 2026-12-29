//! Lo que se hace con una conversación desde la lista: fijarla, cambiarle el nombre, archivarla, moverla, borrarla y buscar.

use std::path::Path;
use std::sync::Arc;

use kravn_core::agent::Status;
use kravn_core::history;
use kravn_say::say;
use serde_json::{json, Value};
use tauri::State;

use crate::prefs::Open;
use crate::system::Kravn;

impl Kravn {
    /// Falla si alguna de esas está trabajando o la muestra otra pantalla.
    pub fn idle(&self, which: impl Fn(&Status) -> bool) -> Result<(), String> {
        match self.status.lock().unwrap().iter().find(|c| which(c) && (c.busy || c.seen)) {
            Some(c) if c.busy => Err(say("Esa conversación está trabajando. Detenela o esperá a que termine.")),
            Some(_) => Err(say("Esa conversación está abierta en otra pantalla. Cerrala ahí primero.")),
            None => Ok(()),
        }
    }
}

/// Espera a que nadie las tenga abiertas. El agente guarda un rato las que se cerraron, con su carpeta: hay que soltarlas.
pub async fn settled(k: &Kravn, which: impl Fn(&Status) -> bool) -> Result<(), String> {
    for _ in 0..20 {
        let mine: Vec<Status> = k.status.lock().unwrap().iter().filter(|c| which(c)).cloned().collect();
        if mine.is_empty() {
            break;
        }
        if let Some(link) = k.link.lock().unwrap().as_ref() {
            for c in mine.iter().filter(|c| !c.busy && !c.seen) {
                let _ = link.send(json!({"type": "close", "chat": c.chat}).to_string());
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    k.idle(which)
}

#[tauri::command]
pub fn pin(k: State<Arc<Kravn>>, cwd: String, chat: String, on: bool) {
    k.change(|p| {
        p.pins.retain(|o| o.chat != chat);
        if on {
            p.pins.push(Open { cwd, chat, title: String::new() });
        }
    });
}

#[tauri::command]
pub fn chat_edit(k: State<Arc<Kravn>>, cwd: String, chat: String, title: Option<String>, archived: Option<bool>) -> Result<(), String> {
    history::path(&k.data, cwd.as_ref(), &chat).and_then(|p| history::edit(&p, title, None, archived)).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn chat_delete(k: State<'_, Arc<Kravn>>, cwd: String, chat: String) -> Result<(), String> {
    settled(&k, |c| c.chat == chat).await?;
    history::path(&k.data, cwd.as_ref(), &chat).and_then(|p| history::delete(&p)).map_err(|e| format!("{e:#}"))?;
    k.change(|p| p.pins.retain(|o| o.chat != chat));
    Ok(())
}

/// Entre los proyectos de Chat y los chats sueltos.
#[tauri::command]
pub async fn chat_move(k: State<'_, Arc<Kravn>>, cwd: String, chat: String, to: String) -> Result<(), String> {
    if !k.folderless(&cwd) || !k.folderless(&to) {
        return Err(say("Una conversación de código no se puede mover: trabaja sobre su carpeta."));
    }
    settled(&k, |c| c.chat == chat).await?;
    history::transfer(&k.data, cwd.as_ref(), to.as_ref(), &chat).map_err(|e| format!("{e:#}"))?;
    k.change(|p| p.pins.iter_mut().filter(|o| o.chat == chat).for_each(|o| o.cwd = to.clone()));
    Ok(())
}

/// Qué se dijo, en todas las conversaciones de esas carpetas.
#[tauri::command]
pub async fn search(k: State<'_, Arc<Kravn>>, places: Vec<String>, query: String) -> Result<Vec<Value>, ()> {
    let data = k.data.clone();
    let find = move || places.iter().flat_map(|cwd| history::search(&data, Path::new(cwd), &query).into_iter().map(move |h| json!({"cwd": cwd, "chat": h.chat, "text": h.text}))).collect();
    Ok(tauri::async_runtime::spawn_blocking(find).await.unwrap_or_default())
}
