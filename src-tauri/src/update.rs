//! Las versiones nuevas: las busca al abrir y cada 6 horas, las baja sin molestar y las instala cuando el usuario
//! reinicia o apaga Kravn. Las conversaciones siguen: las lleva el agente, que es otro programa.
//!
//! La firma se revisa al bajar y otra vez al instalar, con la clave pública de `tauri.conf.json`. Ver `docs/updates.md`.

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use kravn_say::say;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::panes::tell;
use crate::system::Kravn;

const PAGE: &str = "https://github.com/kravn-ai/kravn-local/releases";
/// Para que abrir la app no compita con la red.
const FIRST: Duration = Duration::from_secs(10);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Con la Mac dormida el reloj de las esperas se detiene: se mira seguido la hora de verdad.
const TICK: Duration = Duration::from_secs(5 * 60);
/// `0`, `false`, `off` o `no`: no baja nada hasta que el usuario lo pida.
const AUTO: &str = "KRAVN_AUTO_UPDATE";

/// Lo que muestra la ventana.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Idle,
    Looking,
    /// No hay nada más nuevo.
    Latest,
    /// No se pudo buscar o bajar.
    Failed,
    /// Hay una y espera al usuario. `here`: se puede instalar sola.
    Found { version: String, here: bool },
    Downloading { version: String, percent: u8 },
    Ready { version: String },
    /// Es la primera vez que abre esta versión.
    Updated { version: String },
}

#[derive(Default)]
pub struct Updates {
    stage: Mutex<Stage>,
    found: Mutex<Option<Update>>,
    /// La versión y su paquete, en un archivo sin nombre: no ocupa memoria y se borra solo.
    package: Mutex<Option<(Update, File)>>,
    /// Una búsqueda a la vez.
    one: tokio::sync::Mutex<()>,
}

impl Updates {
    fn set(&self, app: &AppHandle, stage: Stage) {
        let before = std::mem::replace(&mut *self.stage.lock().unwrap(), stage.clone());
        if before == stage {
            return;
        }
        tell(app, message(&stage));
        if matches!(before, Stage::Ready { .. }) != matches!(stage, Stage::Ready { .. }) {
            crate::watch::redraw(app);
        }
    }

    /// La versión que espera el reinicio.
    pub fn ready(&self) -> Option<String> {
        self.package.lock().unwrap().as_ref().map(|(u, _)| u.version.clone())
    }
}

fn message(stage: &Stage) -> serde_json::Value {
    let mut v = serde_json::to_value(stage).unwrap_or_default();
    v["kind"] = "update".into();
    v
}

/// Busca mientras la app esté abierta.
pub async fn run(app: AppHandle) {
    welcome(&app);
    tokio::time::sleep(FIRST).await;
    loop {
        let last = SystemTime::now();
        look(&app, false).await;
        // Un reloj atrasado cuenta como que ya pasó el tiempo.
        while last.elapsed().is_ok_and(|t| t < EVERY) {
            tokio::time::sleep(TICK).await;
        }
    }
}

/// Avisa si esta versión es nueva acá.
fn welcome(app: &AppHandle) {
    let k = app.state::<Arc<Kravn>>();
    let now = app.package_info().version.to_string();
    let before = k.prefs.lock().unwrap().version.clone();
    if before == now {
        return;
    }
    k.change(|p| p.version = now.clone());
    if before.is_empty() {
        return;
    }
    if k.prefs.lock().unwrap().notifications {
        let _ = app.notification().builder().title("Kravn").body(say("Kravn se actualizó a la versión {}.").replace("{}", &now)).show();
    }
    app.state::<Updates>().set(app, Stage::Updated { version: now });
}

/// `asked`: lo pidió el usuario y espera una respuesta.
async fn look(app: &AppHandle, asked: bool) {
    let u = app.state::<Updates>();
    let Ok(_one) = u.one.try_lock() else { return };
    if asked {
        u.set(app, Stage::Looking);
    }
    let done = check(app).await;
    let waiting = u.ready().map(|version| Stage::Ready { version });
    match done {
        Ok(Some(new)) if waiting != Some(Stage::Ready { version: new.version.clone() }) => {
            let here = place().is_some();
            *u.found.lock().unwrap() = Some(new.clone());
            if here && automatic(std::env::var(AUTO).ok().as_deref()) {
                fetch(app, new, asked).await;
            } else {
                u.set(app, Stage::Found { version: new.version, here });
            }
        }
        // Lo ya bajado sigue valiendo aunque ahora no haya red.
        Ok(_) if waiting.is_some() => u.set(app, waiting.unwrap()),
        Err(e) => {
            eprintln!("No se pudo buscar una versión nueva: {e:#}");
            match waiting {
                Some(w) => u.set(app, w),
                None if asked => u.set(app, Stage::Failed),
                None => {}
            }
        }
        Ok(_) if asked => u.set(app, Stage::Latest),
        Ok(_) => {}
    }
}

async fn check(app: &AppHandle) -> Result<Option<Update>> {
    let builder = app.updater_builder().timeout(Duration::from_secs(30));
    // Solo en desarrollo: `test/update.py` publica las suyas, firmadas con otra clave.
    #[cfg(debug_assertions)]
    let builder = match (std::env::var("KRAVN_UPDATE_ENDPOINT"), std::env::var("KRAVN_UPDATE_PUBKEY")) {
        (Ok(from), Ok(key)) => builder.endpoints(vec![from.parse()?])?.pubkey(key),
        _ => return Ok(None),
    };
    Ok(builder.build()?.check().await?)
}

async fn fetch(app: &AppHandle, mut new: Update, asked: bool) {
    let u = app.state::<Updates>();
    let version = new.version.clone();
    u.set(app, Stage::Downloading { version: version.clone(), percent: 0 });
    // El tiempo de la búsqueda no alcanza para bajarla.
    new.timeout = Some(Duration::from_secs(60 * 60));
    let mut got = 0u64;
    let progress = |n: usize, all: Option<u64>| {
        got += n as u64;
        let percent = all.filter(|a| *a > 0).map_or(0, |a| (got * 100 / a).min(100) as u8);
        u.set(app, Stage::Downloading { version: version.clone(), percent });
    };
    let done = new.download(progress, || {}).await.map_err(anyhow::Error::from).and_then(|bytes| {
        let mut file = tempfile::tempfile().context("sin lugar para guardarla")?;
        file.write_all(&bytes)?;
        Ok(file)
    });
    match done {
        Ok(file) => {
            *u.package.lock().unwrap() = Some((new, file));
            u.set(app, Stage::Ready { version });
        }
        Err(e) => {
            eprintln!("No se pudo bajar la versión {version}: {e:#}");
            let before = u.ready().map(|version| Stage::Ready { version });
            u.set(app, before.unwrap_or(if asked { Stage::Failed } else { Stage::Idle }));
        }
    }
}

fn automatic(value: Option<&str>) -> bool {
    !value.is_some_and(|v| ["0", "false", "off", "no"].contains(&v.trim().to_lowercase().as_str()))
}

/// La app, si se puede cambiar donde está. Abierta desde el instalador, o desde la copia que hace macOS cuando no se
/// movió a Aplicaciones, no.
fn place() -> Option<PathBuf> {
    movable(&std::env::current_exe().ok()?)
}

fn movable(exe: &Path) -> Option<PathBuf> {
    let app = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"))?;
    let lent = exe.starts_with("/Volumes") || exe.components().any(|c| c.as_os_str() == "AppTranslocation");
    (!lent).then(|| app.into())
}

fn install(app: &AppHandle) -> Result<()> {
    let u = app.state::<Updates>();
    let (new, mut file) = u.package.lock().unwrap().take().context("no hay ninguna lista")?;
    let mut bytes = Vec::new();
    file.rewind()?;
    file.read_to_end(&mut bytes)?;
    new.install(bytes)?;
    Ok(())
}

/// Al apagar Kravn: la próxima vez abre la nueva. Sin preguntas: si haría falta la contraseña de la Mac, queda para después.
pub fn on_quit(app: &AppHandle) {
    let free = place().and_then(|a| tempfile::tempfile_in(a.parent()?).ok()).is_some();
    if app.state::<Updates>().ready().is_none() || !free {
        return;
    }
    if let Err(e) = install(app) {
        eprintln!("No se pudo instalar la versión nueva: {e:#}");
    }
}

/// Lo que hay ahora, para una ventana recién abierta.
#[tauri::command]
pub fn update_stage(u: State<Updates>) -> serde_json::Value {
    message(&u.stage.lock().unwrap())
}

#[tauri::command]
pub async fn update_look(app: AppHandle) {
    look(&app, true).await;
}

/// La que se encontró y no se bajó sola.
#[tauri::command]
pub async fn update_fetch(app: AppHandle) {
    let u = app.state::<Updates>();
    let Ok(_one) = u.one.try_lock() else { return };
    let new = u.found.lock().unwrap().clone();
    if let Some(new) = new {
        fetch(&app, new, true).await;
    }
}

/// Ya se vio.
#[tauri::command]
pub fn update_seen(app: AppHandle) {
    app.state::<Updates>().set(&app, Stage::Idle);
}

/// La página de una versión. Con `None`, la última.
#[tauri::command]
pub fn update_page(app: AppHandle, version: Option<String>) {
    let page = version.map_or(format!("{PAGE}/latest"), |v| format!("{PAGE}/tag/v{v}"));
    crate::window::open_url(app, page);
}

/// Instala y vuelve a abrir. Solo pregunta si Kravn está usando la computadora, que es lo único que se corta.
#[tauri::command]
pub fn update_restart(app: AppHandle) {
    if app.state::<crate::computer::Computer>().status().is_none() {
        return restart(app);
    }
    let to = app.clone();
    app.dialog().message(say("Kravn está usando la computadora y se va a detener.")).title(say("Reiniciar para actualizar"))
        .buttons(MessageDialogButtons::OkCancelCustom(say("Reiniciar"), say("Cancelar"))).show(move |yes| if yes { restart(to) });
}

fn restart(app: AppHandle) {
    // Puede pedir la contraseña de la Mac: no en el hilo de la ventana.
    tauri::async_runtime::spawn_blocking(move || match install(&app) {
        Ok(()) => {
            app.state::<Arc<Kravn>>().change(|p| p.show = true);
            app.restart()
        }
        Err(e) => {
            eprintln!("No se pudo instalar la versión nueva: {e:#}");
            app.state::<Updates>().set(&app, Stage::Failed);
            app.dialog().message(say("No se pudo instalar la versión nueva. Podés bajarla a mano.")).title("Kravn")
                .buttons(MessageDialogButtons::OkCancelCustom(say("Abrir la página de descarga"), say("Cancelar"))).show(move |yes| if yes { update_page(app, None) });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_replaces_an_app_that_was_installed() {
        let at = |p: &str| movable(Path::new(p)).map(|p| p.display().to_string());
        assert_eq!(at("/Applications/Kravn.app/Contents/MacOS/kravn-local").as_deref(), Some("/Applications/Kravn.app"));
        assert_eq!(at("/Volumes/Kravn/Kravn.app/Contents/MacOS/kravn-local"), None);
        assert_eq!(at("/private/var/folders/x/T/AppTranslocation/1/d/Kravn.app/Contents/MacOS/kravn-local"), None);
        assert_eq!(at("/kravn/target/debug/kravn-local"), None);
    }

    #[test]
    fn downloads_by_itself_unless_told_not_to() {
        assert!(automatic(None) && automatic(Some("1")) && automatic(Some("")));
        assert!(!automatic(Some("0")) && !automatic(Some(" OFF ")) && !automatic(Some("No")));
    }

    #[test]
    fn the_window_gets_what_it_shows() {
        assert_eq!(message(&Stage::Downloading { version: "1.2.0".into(), percent: 40 }), serde_json::json!({"kind": "update", "state": "downloading", "version": "1.2.0", "percent": 40}));
        assert_eq!(message(&Stage::Idle), serde_json::json!({"kind": "update", "state": "idle"}));
    }

    /// Sin clave no se podría actualizar nunca más.
    #[test]
    fn carries_the_key_and_requires_the_signed_version() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let u = &conf["plugins"]["updater"];
        assert!(u["pubkey"].as_str().unwrap().len() > 100 && u["requireSignedVersion"] == true);
        assert_eq!(u["endpoints"], serde_json::json!([format!("{PAGE}/latest/download/latest.json")]));
    }
}
