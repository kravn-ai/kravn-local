//! Los proyectos de Chat: un tema con sus instrucciones, sus archivos y sus conversaciones. No son una carpeta de código.
//! Cada uno tiene una carpeta propia, con las mismas prohibiciones que el chat general.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use kravn_core::history;
use kravn_say::say;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::system::Kravn;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub id: String,
    pub name: String,
    pub instructions: String,
}

impl Kravn {
    pub fn place(&self, id: &str) -> PathBuf {
        self.topics.join(id)
    }

    /// Lo que ve la ventana.
    pub fn topic(&self, t: &Topic) -> Value {
        json!({"id": t.id, "name": t.name, "instructions": t.instructions, "cwd": self.place(&t.id), "files": files(&self.place(&t.id))})
    }

    fn find(&self, id: &str) -> Option<Topic> {
        self.prefs.lock().unwrap().topics.iter().find(|t| t.id == id).cloned()
    }

    /// Las reglas de cada uno, al día con lo que escribió el usuario.
    pub fn prepare(&self, t: &Topic) -> Result<()> {
        let dir = self.place(&t.id);
        self.seal(&dir)?;
        let mut text = format!("# Proyecto: {}\n\nLas conversaciones de esta carpeta son sobre este tema.\n", t.name);
        if !t.instructions.trim().is_empty() {
            text.push_str(&format!("\n## Instrucciones del usuario\n\n{}\n", t.instructions.trim()));
        }
        let files = files(&dir);
        if !files.is_empty() {
            let list: String = files.iter().map(|f| format!("- {f}\n")).collect();
            text.push_str(&format!("\n## Archivos del proyecto\n\n{list}\nLeelos con `ReadProjectFile` del servidor `kravn_agents` cuando el pedido pueda depender de ellos, sin pedirle al usuario que los pegue.\n"));
        }
        Ok(std::fs::write(dir.join(".kravn/rules/project.md"), text)?)
    }
}

fn folder(dir: &Path) -> PathBuf {
    dir.join(".kravn/files")
}

fn files(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder(dir)).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|n| !n.starts_with('.')).collect();
    all.sort_by_key(|n| n.to_lowercase());
    all
}

/// Copia un archivo sin pisar otro con el mismo nombre.
fn copy(from: &Path, dir: &Path) -> Result<()> {
    let name = from.file_name().and_then(|n| n.to_str()).context("El archivo no tiene un nombre válido")?;
    let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    std::fs::create_dir_all(dir)?;
    let free = (1..).map(|n| dir.join(if n == 1 { name.into() } else { format!("{stem} {n}{end}") })).find(|p| !p.exists()).unwrap();
    std::fs::copy(from, free)?;
    Ok(())
}

/// Crea uno, sin `id`, o guarda los cambios.
#[tauri::command]
pub fn topic_save(k: State<Arc<Kravn>>, id: String, name: String, instructions: String) -> Result<Value, String> {
    let id = if id.is_empty() { format!("t{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()) } else { id };
    let topic = Topic { id, name: name.trim().chars().take(80).collect(), instructions };
    k.prepare(&topic).map_err(|e| format!("{e:#}"))?;
    k.change(|p| match p.topics.iter_mut().find(|t| t.id == topic.id) {
        Some(t) => *t = topic.clone(),
        None => p.topics.insert(0, topic.clone()),
    });
    Ok(k.topic(&topic))
}

/// Suma los archivos que el usuario elige.
#[tauri::command]
pub async fn topic_add(app: AppHandle, k: State<'_, Arc<Kravn>>, id: String) -> Result<Value, String> {
    let topic = k.find(&id).or_gone()?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_files(move |f| drop(tx.send(f)));
    for file in rx.await.ok().flatten().unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()) {
        copy(&file, &folder(&k.place(&id))).map_err(|e| format!("{}: {e:#}", file.display()))?;
    }
    k.prepare(&topic).map_err(|e| format!("{e:#}"))?;
    Ok(k.topic(&topic))
}

#[tauri::command]
pub fn topic_remove(k: State<Arc<Kravn>>, id: String, name: String) -> Result<Value, String> {
    let topic = k.find(&id).or_gone()?;
    let dir = k.place(&id);
    if files(&dir).contains(&name) {
        std::fs::remove_file(folder(&dir).join(&name)).map_err(|e| e.to_string())?;
    }
    k.prepare(&topic).map_err(|e| format!("{e:#}"))?;
    Ok(k.topic(&topic))
}

/// Sus conversaciones no se pierden: pasan a los chats sueltos.
#[tauri::command]
pub async fn topic_delete(k: State<'_, Arc<Kravn>>, id: String) -> Result<(), String> {
    k.find(&id).or_gone()?;
    let dir = k.place(&id);
    crate::chats::settled(&k, |c| Path::new(&c.cwd) == dir).await?;
    for c in history::list(&k.data, &dir, 0) {
        history::transfer(&k.data, &dir, &k.general, &c.id).map_err(|e| format!("{e:#}"))?;
    }
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    let (from, to) = (dir.display().to_string(), k.general.display().to_string());
    k.change(|p| {
        p.topics.retain(|t| t.id != id);
        p.chosen.remove(&from);
        p.pins.iter_mut().chain(&mut p.open).filter(|o| o.cwd == from).for_each(|o| o.cwd = to.clone());
    });
    Ok(())
}

trait Found<T> {
    fn or_gone(self) -> Result<T, String>;
}

impl<T> Found<T> for Option<T> {
    fn or_gone(self) -> Result<T, String> {
        self.ok_or_else(|| say("Ese proyecto ya no existe"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_topic_carries_its_instructions_and_files() {
        let dir = tempfile::tempdir().unwrap();
        let k = crate::system::tests::kravn(dir.path());
        let t = Topic { id: "t1".into(), name: "Marketing".into(), instructions: " Tono formal ".into() };
        let from = dir.path().join("marca.md");
        std::fs::write(&from, "x").unwrap();
        copy(&from, &folder(&k.place("t1"))).unwrap();
        copy(&from, &folder(&k.place("t1"))).unwrap();
        k.prepare(&t).unwrap();
        assert_eq!(k.topic(&t)["files"], json!(["marca 2.md", "marca.md"]));
        let rule = std::fs::read_to_string(k.place("t1").join(".kravn/rules/project.md")).unwrap();
        assert!(rule.contains("Marketing") && rule.contains("\nTono formal\n") && rule.contains("- marca.md"));
        k.change(|p| p.topics.push(t));
        let cwd = k.place("t1").display().to_string();
        assert_eq!((k.project(&cwd), k.folderless(&cwd), k.folderless("/u/tienda")), (Some("Marketing".into()), true, false));
        assert!(k.place("t1").join(".claude/settings.json").exists());
    }
}
