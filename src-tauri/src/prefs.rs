//! Lo que el usuario eligió en la app, en `app.json` de la carpeta de datos de Kravn.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::topics::Topic;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Vacío: el de la Mac.
    pub language: String,
    /// `light`, `dark` o vacío para seguir a la Mac.
    pub theme: String,
    pub notifications: bool,
    /// Arrancar con la Mac.
    pub login: bool,
    /// Mandar con Ctrl+Enter.
    pub ctrl_enter: bool,
    pub suggestions: bool,
    pub timestamps: bool,
    /// Carpetas que agregó el usuario.
    pub projects: Vec<String>,
    /// Las que quitó de la lista. Sus conversaciones siguen guardadas.
    pub hidden: Vec<String>,
    /// Lo elegido en el chat de cada proyecto: modelo, permisos y demás.
    pub chosen: BTreeMap<String, BTreeMap<String, String>>,
    /// Lo que estaba abierto, para volver a abrirlo.
    pub open: Vec<Open>,
    pub front: String,
    /// Las fijadas, en el orden en que se fijaron.
    pub pins: Vec<Open>,
    /// Los proyectos de Chat.
    pub topics: Vec<Topic>,
    pub size: Option<(f64, f64)>,
    /// La última que se abrió acá, para avisar cuando cambia.
    pub version: String,
    /// Se reinicia para actualizarse: mostrar la ventana al volver.
    pub show: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Open {
    pub cwd: String,
    pub chat: String,
    #[serde(default)]
    pub title: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { language: String::new(), theme: String::new(), notifications: true, login: true, ctrl_enter: false, suggestions: true, timestamps: true, projects: vec![], hidden: vec![], chosen: BTreeMap::new(), open: vec![], front: String::new(), pins: vec![], topics: vec![], size: None, version: String::new(), show: false }
    }
}

fn file(data: &Path) -> PathBuf {
    data.join("app.json")
}

impl Prefs {
    pub fn load(data: &Path) -> Self {
        std::fs::read(file(data)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    /// Se escribe aparte y se cambia de una vez: un corte no la deja por la mitad.
    pub fn save(&self, data: &Path) {
        let part = data.join("app.json.part");
        let done = std::fs::create_dir_all(data).and_then(|()| std::fs::write(&part, serde_json::to_vec_pretty(self)?)).and_then(|()| std::fs::rename(&part, file(data)));
        if let Err(e) = done {
            eprintln!("No se pudo guardar app.json: {e}");
        }
    }

    /// `project`: lo último que se eligió en uno sirve de punto de partida para el siguiente. Lo del chat general, no.
    pub fn choose(&mut self, cwd: &str, key: &str, value: &str, project: bool) {
        self.chosen.entry(cwd.into()).or_default().insert(key.into(), value.into());
        if !project {
            return;
        }
        self.chosen.entry(String::new()).or_default().insert(key.into(), value.into());
    }

    pub fn chosen(&self, cwd: &str) -> BTreeMap<String, String> {
        let mut all = self.chosen.get("").cloned().unwrap_or_default();
        // Dejar de pedir permisos se elige en cada proyecto: no se hereda.
        all.remove("mode");
        all.extend(self.chosen.get(cwd).cloned().unwrap_or_default());
        all
    }

    /// Los proyectos de la lista: los agregados y los que ya tienen conversaciones.
    pub fn list(&self, used: Vec<PathBuf>, home: &Path) -> Vec<String> {
        // El chat del navegador trabaja en una carpeta propia, y las pruebas en las temporales.
        let own = |p: &Path| p.starts_with(home.join("Library")) || ["/private/var", "/var", "/private/tmp", "/tmp"].iter().any(|t| p.starts_with(t));
        let mut all: Vec<String> = self.projects.iter().rev().cloned().collect();
        for p in used.iter().filter(|p| !own(p)).map(|p| p.display().to_string()) {
            if !all.contains(&p) {
                all.push(p);
            }
        }
        all.retain(|p| !self.hidden.contains(p));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_come_from_the_user_and_from_the_conversations() {
        let mut p = Prefs { projects: vec!["/a".into(), "/b".into()], ..Default::default() };
        let used = || vec!["/b".into(), "/c".into(), "/u/Library/x".into(), "/tmp/y".into()];
        assert_eq!(p.list(used(), Path::new("/u")), ["/b", "/a", "/c"]);
        p.hidden = vec!["/b".into()];
        assert_eq!(p.list(used(), Path::new("/u")), ["/a", "/c"]);
    }

    #[test]
    fn a_new_project_starts_with_the_last_choices_but_asks_for_permission() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Prefs::default();
        p.choose("/a", "model", "Claude|opus", true);
        p.choose("/a", "mode", "bypass", true);
        p.choose("/general", "model", "Ollama|chico", false);
        p.save(dir.path());
        let p = Prefs::load(dir.path());
        assert_eq!(p.chosen("/b"), [("model".to_string(), "Claude|opus".to_string())].into());
        assert_eq!(p.chosen("/a")["mode"], "bypass");
    }
}
