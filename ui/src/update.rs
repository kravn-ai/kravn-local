//! La versión nueva: el botón de arriba, su lugar en los ajustes y el aviso de que se actualizó. La baja y la instala
//! `src-tauri/src/update.rs`.

use kravn_say::say;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::desk::{ask, order, Desk};
use crate::side::small;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Update {
    pub state: String,
    pub version: String,
    pub percent: u8,
    /// Se puede instalar sola donde está.
    pub here: bool,
}

pub fn heard(d: Desk, v: &Value) {
    if let Ok(u) = serde_json::from_value(v.clone()) {
        d.update.set(u);
    }
}

/// Lo que ya se sabía antes de abrir la ventana.
pub fn begin(d: Desk) {
    leptos::task::spawn_local(async move {
        if let Some(v) = ask("update_stage", json!({})).await {
            heard(d, &v);
        }
    });
}

fn with(text: &str, u: &Update) -> String {
    say(text).replacen("{}", &u.version, 1).replacen("{}", &u.percent.to_string(), 1)
}

/// Arriba a la derecha, solo cuando hay algo para hacer.
pub fn button(d: Desk) -> impl IntoView {
    move || {
        let u = d.update.get();
        match u.state.as_str() {
            "ready" => view! { <button class="update" title=with("Kravn {} está lista. Las conversaciones siguen trabajando.", &u) on:click=|_| order("update_restart", json!({}))>{say("Reiniciar para actualizar")}</button> }.into_any(),
            "found" => view! { <button class="update" on:click=move |_| d.setting.set(true)>{say("Hay una versión nueva")}</button> }.into_any(),
            _ => ().into_any(),
        }
    }
}

/// En los ajustes: qué pasa ahora y qué se puede hacer.
pub fn row(d: Desk) -> impl IntoView {
    let button = |text: &str, act: fn()| view! { <button on:click=move |_| act()>{say(text)}</button> }.into_any();
    let look: fn() = || order("update_look", json!({}));
    let page: fn() = || order("update_page", json!({"version": null}));
    move || {
        let u = d.update.get();
        let (text, act) = match u.state.as_str() {
            "looking" => (say("Buscando actualizaciones…"), None),
            "latest" => (say("Ya tenés la última versión."), Some(button("Buscar actualizaciones", look))),
            "failed" => (say("No se pudo buscar actualizaciones. Probá más tarde."), Some(button("Buscar actualizaciones", look))),
            "found" if u.here => (with("Hay una versión nueva: {}.", &u), Some(button("Bajar la actualización", || order("update_fetch", json!({}))))),
            "found" => (with("Hay una versión nueva: {}. Para que Kravn se actualice sola, movela a Aplicaciones.", &u), Some(button("Abrir la página de descarga", page))),
            "downloading" => (with("Bajando la versión {}: {} %", &u), None),
            "ready" => (with("Kravn {} está lista. Las conversaciones siguen trabajando.", &u), Some(button("Reiniciar para actualizar", || order("update_restart", json!({}))))),
            _ => (String::new(), Some(button("Buscar actualizaciones", look))),
        };
        view! { <div class="setting news"><span role="status">{text}</span>{act}</div> }
    }
}

/// La primera vez que se abre una versión nueva.
pub fn notice(d: Desk) -> impl IntoView {
    move || {
        let u = d.update.get();
        (u.state == "updated").then(|| {
            let (text, version) = (with("Kravn se actualizó a la versión {}.", &u), u.version.clone());
            view! {
                <div class="notice" role="status"><span>{text}</span>
                    <button on:click=move |_| { order("update_page", json!({"version": version.clone()})); order("update_seen", json!({})) }>{say("Ver novedades")}</button>
                    {small("close", "Cerrar", || order("update_seen", json!({})))}
                </div>
            }
        })
    }
}
