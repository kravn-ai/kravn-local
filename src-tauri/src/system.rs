//! Lo que la app necesita de la Mac: dónde está cada cosa, el entorno de la terminal y el arranque.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::Result;
use kravn_core::agent::{Hello, Status};
use kravn_core::detect::Env;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc::UnboundedSender;

use crate::panes::Pane;
use crate::prefs::Prefs;

const LOGIN: &str = "com.addlayer.kravn";
/// Entre lo que imprime la terminal al abrirse y el entorno.
const MARK: &str = "--kravn-env--";

const RULES: &str = "# Chat general

El usuario te escribe para preguntar o pensar algo, sin un proyecto de por medio.

- Respondé directo, sin buscar archivos ni proponer un plan de trabajo.
- Acá no hay proyecto, y no podés usar la terminal ni crear o editar archivos. Si te pide código o un texto, escribilo en la respuesta.
- Si lo que pide necesita trabajar sobre sus archivos, decile que lo haga desde la pestaña Code.
";

pub struct Kravn {
    pub home: PathBuf,
    pub data: PathBuf,
    /// Donde trabajan los chats sin proyecto. Como el núcleo siempre necesita una carpeta, tienen una propia y vacía.
    pub general: PathBuf,
    /// Donde está cada proyecto de Chat.
    pub topics: PathBuf,
    /// Lo que viene con la app: los programas y los idiomas.
    pub resources: PathBuf,
    pub prefs: Mutex<Prefs>,
    pub panes: Mutex<HashMap<String, Pane>>,
    pub status: Mutex<Vec<Status>>,
    /// Hacia el agente, para apagarlo.
    pub link: Mutex<Option<UnboundedSender<String>>>,
    env: tokio::sync::OnceCell<BTreeMap<String, String>>,
    /// La versión del agente que viene con la app.
    build: tokio::sync::OnceCell<u64>,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct Language {
    pub code: String,
    pub tag: String,
    pub name: String,
    pub editor: Vec<String>,
}

impl Kravn {
    pub fn new(resources: PathBuf) -> Result<Self> {
        let env = Env::from_system();
        let data = env.data();
        let prefs = Mutex::new(Prefs::load(&data));
        let (general, topics) = (data.join("general"), data.join("topics"));
        Ok(Kravn { home: env.home, data, general, topics, resources, prefs, panes: Mutex::default(), status: Mutex::default(), link: Mutex::default(), env: tokio::sync::OnceCell::new(), build: tokio::sync::OnceCell::new() })
    }

    pub fn change(&self, how: impl FnOnce(&mut Prefs)) {
        let mut p = self.prefs.lock().unwrap();
        let before = p.clone();
        how(&mut p);
        if *p != before {
            p.save(&self.data);
        }
    }

    /// Las carpetas de los chats, siempre con sus reglas y permisos al día.
    pub fn prepare_chats(&self) -> Result<()> {
        self.seal(&self.general)?;
        let all = self.prefs.lock().unwrap().topics.clone();
        all.iter().try_for_each(|t| self.prepare(t))
    }

    /// Una carpeta donde solo se conversa.
    pub fn seal(&self, dir: &Path) -> Result<()> {
        // El navegador pide permiso por su cuenta en cada sitio.
        let permissions = json!({"allow": ["WebSearch", "mcp__kravn_browser"], "deny": ["Bash", "Edit", "Write", "NotebookEdit", "Glob", "Grep"]});
        for (file, text) in [(".kravn/rules/general.md", RULES.into()), (".claude/settings.json", format!("{:#}\n", json!({"permissions": permissions})))] {
            let file = dir.join(file);
            std::fs::create_dir_all(file.parent().unwrap())?;
            std::fs::write(file, text)?;
        }
        Ok(())
    }

    /// Un chat, suelto o de un proyecto de Chat: no trabaja sobre los archivos del usuario.
    pub fn folderless(&self, cwd: &str) -> bool {
        Path::new(cwd) == self.general || Path::new(cwd).starts_with(&self.topics)
    }

    /// El nombre del proyecto, si la conversación tiene uno.
    pub fn project(&self, cwd: &str) -> Option<String> {
        let path = Path::new(cwd);
        let name = path.file_name().map_or(cwd.into(), |n| n.to_string_lossy().into_owned());
        if path.starts_with(&self.topics) {
            return self.prefs.lock().unwrap().topics.iter().find(|t| t.id == name).map(|t| t.name.clone());
        }
        (path != self.general).then_some(name)
    }

    pub fn core(&self) -> PathBuf {
        self.resources.join("bin/kravn-core")
    }

    /// Con qué se presenta la app al agente. Con el entorno de la terminal: abierta desde el Dock no lo recibe.
    pub async fn hello(&self) -> Hello {
        let mut env = self.env.get_or_init(terminal).await.clone();
        env.insert("KRAVN_ARCHIVE_DAYS".into(), "14".into());
        if self.prefs.lock().unwrap().suggestions {
            env.insert("KRAVN_SUGGESTIONS".into(), "1".into());
        }
        let build = self.build.get_or_init(|| async {
            let out = tokio::process::Command::new(self.core()).arg("version").stdin(Stdio::null()).output().await;
            // Sin respuesta vale 0: así usa el agente que haya, sin reemplazarlo.
            out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or_default()
        });
        Hello { build: *build.await, ..Hello::new(self.core(), env) }
    }

    pub fn languages(&self) -> Vec<Language> {
        std::fs::read(self.resources.join("locales/languages.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    /// El elegido o, si no, el primero de la Mac que Kravn tenga. Inglés si no tiene ninguno.
    pub fn language(&self) -> Option<Language> {
        let all = self.languages();
        let chosen = self.prefs.lock().unwrap().language.clone();
        let find = |f: &dyn Fn(&Language) -> bool| all.iter().find(|l| f(l)).cloned();
        find(&|l| l.code == chosen).or_else(|| mac_languages().iter().find_map(|m| {
            let m = m.to_lowercase();
            find(&|l| l.editor.contains(&m)).or_else(|| find(&|l| Some(l.code.as_str()) == m.split('-').next()))
        })).or_else(|| find(&|l| l.code == "en"))
    }

    pub fn texts(&self, code: &str) -> String {
        std::fs::read_to_string(self.resources.join(format!("locales/{code}.json"))).unwrap_or_else(|_| "{}".into())
    }

    pub fn choose_language(&self) {
        if let Some(l) = self.language() {
            kravn_say::choose(&l.tag, &self.texts(&l.code));
        }
    }
}

/// `es-AR`, `en-US`: en el orden que eligió el usuario.
fn mac_languages() -> Vec<String> {
    let out = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLanguages"]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// El entorno con el que se abre una terminal: el PATH y lo demás que el usuario configuró.
async fn terminal() -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect();
    let shell = env.get("SHELL").cloned().unwrap_or_else(|| "/bin/zsh".into());
    let mut cmd = tokio::process::Command::new(shell);
    cmd.args(["-ilc", &format!("printf '%s' '{MARK}'; /usr/bin/env -0")]).stdin(Stdio::null()).stderr(Stdio::null()).process_group(0).kill_on_drop(true);
    // Una configuración lenta o que espera algo no puede trabar la app.
    if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(8), cmd.output()).await {
        env.extend(vars(&String::from_utf8_lossy(&out.stdout)));
    }
    env
}

fn vars(text: &str) -> Vec<(String, String)> {
    let text = text.split_once(MARK).map_or("", |t| t.1);
    let own = ["_", "SHLVL", "PWD", "OLDPWD"];
    text.split('\0').filter_map(|v| v.split_once('=')).filter(|(k, _)| !own.contains(k)).map(|(k, v)| (k.into(), v.into())).collect()
}

/// Un archivo que la Mac lee al iniciar sesión. Se escribe de nuevo cada vez, por si la app cambió de lugar.
pub fn keep_at_login(k: &Kravn) {
    let file = k.home.join(format!("Library/LaunchAgents/{LOGIN}.plist"));
    let Ok(exe) = std::env::current_exe() else { return };
    // Abierta desde el instalador o sin instalar, esa ruta no va a existir mañana.
    let installed = exe.starts_with("/Applications") || exe.starts_with(k.home.join("Applications"));
    if !k.prefs.lock().unwrap().login {
        let _ = std::fs::remove_file(file);
        return;
    }
    if !installed {
        return;
    }
    let done = std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, plist(&exe.display().to_string())));
    if let Err(e) = done {
        eprintln!("No se pudo preparar el arranque con la Mac: {e}");
    }
}

fn plist(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{LOGIN}</string>
<key>AssociatedBundleIdentifiers</key><string>{LOGIN}</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>--hidden</string></array>
<key>RunAtLoad</key><true/>
<key>ProcessType</key><string>Interactive</string>
</dict></plist>
"#)
}

/// Deja conectados los navegadores con Kravn, si falta o si la app trae una versión nueva del programa que los une.
pub fn connect_browsers(k: &Kravn) {
    let own = k.resources.join("bin/kravn-browser");
    let Ok(new) = std::fs::read(&own) else { return };
    if std::fs::read(k.data.join("browser/kravn-browser")).is_ok_and(|old| old == new) {
        return;
    }
    match std::process::Command::new(&own).arg("install").output() {
        Ok(o) if o.status.success() => {}
        Ok(o) => eprintln!("No se pudo conectar el navegador: {}", String::from_utf8_lossy(&o.stderr)),
        Err(e) => eprintln!("No se pudo conectar el navegador: {e}"),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn kravn(dir: &Path) -> Kravn {
        Kravn { home: dir.into(), data: dir.into(), general: dir.join("general"), topics: dir.join("topics"), resources: PathBuf::new(), prefs: Mutex::default(), panes: Mutex::default(), status: Mutex::default(), link: Mutex::default(), env: Default::default(), build: Default::default() }
    }

    #[test]
    fn the_general_chat_has_no_project_and_cannot_touch_files() {
        let dir = tempfile::tempdir().unwrap();
        let k = kravn(dir.path());
        k.prepare_chats().unwrap();
        let rules: serde_json::Value = serde_json::from_slice(&std::fs::read(k.general.join(".claude/settings.json")).unwrap()).unwrap();
        assert!(["Bash", "Edit", "Write"].iter().all(|t| rules["permissions"]["deny"].as_array().unwrap().contains(&json!(t))));
        assert_eq!((k.project(&k.general.display().to_string()), k.project("/u/tienda")), (None, Some("tienda".into())));
    }

    #[test]
    fn reads_the_terminal_environment_after_whatever_it_prints() {
        let text = format!("Hola!\nX=1\n{MARK}PATH=/a:/b\0SHLVL=2\0V=una\nlínea=rara\0");
        assert_eq!(vars(&text), [("PATH".to_string(), "/a:/b".to_string()), ("V".into(), "una\nlínea=rara".into())]);
        assert!(vars("X=1").is_empty());
    }

    #[test]
    fn the_login_file_is_valid() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.plist");
        std::fs::write(&file, plist("/Applications/A & B.app/x")).unwrap();
        assert!(std::process::Command::new("/usr/bin/plutil").arg("-lint").arg(&file).output().unwrap().status.success());
    }
}
