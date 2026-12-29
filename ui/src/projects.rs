//! La pantalla de Proyectos: las carpetas de Code, y los temas de Chat con sus instrucciones y archivos.

use kravn_say::say;
use leptos::prelude::*;
use serde_json::{json, Value};
use wasm_bindgen_futures::spawn_local;

use crate::desk::{attempt, Desk, Page, Step, Topic};
use crate::side::{icon, rows, small, sure};
use crate::state;

const LOGO: &str = include_str!("../../../kravn-core/web/kravn.svg");

fn amount(d: Desk, cwd: &str) -> String {
    match d.all(cwd).len() {
        0 => say("Sin conversaciones"),
        1 => say("1 conversación"),
        n => say("{} conversaciones").replace("{}", &n.to_string()),
    }
}

/// Las carpetas de Code. También es lo que se ve al empezar.
pub fn folders(d: Desk) -> impl IntoView {
    view! {
        <div class="page">
            <div class="logo" inner_html=LOGO></div>
            <h1>{say("¿En qué proyecto trabajamos?")}</h1>
            <div class="choices">
                <For each=move || d.projects.get() key=|p| p.clone() children=move |p| {
                    let (name, path, cwd) = (state::name(&p), d.home.with_value(|h| state::place(&p, h)), StoredValue::new(p));
                    view! { <button on:click=move |_| d.start(cwd.get_value())>{icon("projects")}<b>{name}</b><span>{path}</span><i>{move || cwd.with_value(|c| amount(d, c))}</i></button> }
                }/>
            </div>
            <button class="main" on:click=move |_| d.add()>{say("Abrir carpeta…")}</button>
        </div>
    }
}

pub fn topics(d: Desk) -> impl IntoView {
    view! {
        <div class="page">
            <h1>{say("Proyectos de Chat")}</h1>
            <p class="lead">{say("Juntan las conversaciones de un tema, con sus propias instrucciones y archivos. Sirven con cualquier modelo.")}</p>
            <div class="choices">
                <For each=move || d.topics.get() key=|t| (t.id.clone(), t.name.clone()) children=move |t| {
                    let (id, cwd) = (t.id, t.cwd);
                    view! { <button on:click=move |_| d.show(Page::Topic(id.clone()))>{icon("projects")}<b>{t.name}</b><span></span><i>{move || amount(d, &cwd)}</i></button> }
                }/>
            </div>
            <button class="main" on:click=move |_| d.show(Page::Topic(String::new()))>{say("Nuevo proyecto")}</button>
        </div>
    }
}

pub fn topic(d: Desk, id: String) -> impl IntoView {
    let first = d.topics.with_untracked(|t| t.iter().find(|t| t.id == id).cloned()).unwrap_or_default();
    let new = first.id.is_empty();
    let id = StoredValue::new(first.id.clone());
    let cwd = StoredValue::new(first.cwd.clone());
    let name = RwSignal::new(first.name.clone());
    let instructions = RwSignal::new(first.instructions.clone());
    let saved = RwSignal::new(false);
    let files = Memo::new(move |_| d.topics.with(|t| t.iter().find(|t| id.with_value(|i| t.id == *i)).map(|t| t.files.clone()).unwrap_or_default()));
    // Lo que devuelve cada pedido es el proyecto como quedó.
    let send = move |what: &'static str, args: Value| {
        spawn_local(async move {
            match attempt(what, args).await.and_then(|v| serde_json::from_value::<Topic>(v).map_err(|e| e.to_string())) {
                Ok(t) => {
                    let made = t.id.clone();
                    d.keep(t);
                    if new {
                        d.trail.update(|t| t.forget(&Step::Page(Page::Topic(String::new()), true)));
                        d.show(Page::Topic(made));
                    } else {
                        saved.set(what == "topic_save");
                    }
                }
                Err(e) => d.tell(e),
            }
        });
    };
    let save = move || {
        if name.with_untracked(|n| n.trim().is_empty()) {
            // Un proyecto no puede quedar sin nombre.
            return if !new { name.set(d.topics.with_untracked(|t| t.iter().find(|t| id.with_value(|i| t.id == *i)).map(|t| t.name.clone()).unwrap_or_default())) };
        }
        send("topic_save", json!({"id": id.get_value(), "name": name.get_untracked(), "instructions": instructions.get_untracked()}));
    };
    let changed = move || if !new { save() };
    view! {
        <div class="page topic">
            <label class="field"><b>{say("Nombre")}</b>
                <input id="topic-name" type="text" maxlength="80" placeholder=say("Por ejemplo: Viaje a Japón") prop:value=name on:input=move |e| { saved.set(false); name.set(event_target_value(&e)) } on:change=move |_| changed()
                    on:keydown=move |e| if new && e.key() == "Enter" { save() }/>
            </label>
            <label class="field"><b>{say("Instrucciones")}</b>
                <textarea id="topic-instructions" rows="6" placeholder=say("Qué tiene que saber y cómo querés que responda.") prop:value=instructions on:input=move |e| { saved.set(false); instructions.set(event_target_value(&e)) } on:change=move |_| changed()></textarea>
                <span class="note">{move || if saved.get() { say("Guardado. Vale para las conversaciones que empieces desde ahora.") } else { say("Vale para las conversaciones que empieces desde ahora.") }}</span>
            </label>
            {if new {
                view! { <button class="main" disabled=move || name.with(|n| n.trim().is_empty()) on:click=move |_| save()>{say("Crear proyecto")}</button> }.into_any()
            } else {
                view! {
                    <div class="field"><b>{say("Archivos")}</b>
                        <ul class="papers">
                            <For each=move || files.get() key=|f| f.clone() children=move |f| {
                                let (gone, title) = (f.clone(), f.clone());
                                view! { <li>{icon("file")}<span title=title>{f}</span>{small("close", "Quitar", move || send("topic_remove", json!({"id": id.get_value(), "name": gone})))}</li> }
                            }/>
                        </ul>
                        <div><button class="plain" on:click=move |_| send("topic_add", json!({"id": id.get_value()}))>{say("Agregar archivos…")}</button></div>
                        <span class="note">{say("Son copias: el original no se toca. Los leen los modelos que pueden usar herramientas.")}</span>
                    </div>
                    <div class="field"><b>{say("Conversaciones")}</b>
                        <div class="talks">{rows(d, move |_| cwd.get_value(), move || cwd.with_value(|c| d.all(c)))}</div>
                        <div><button class="main" on:click=move |_| d.start(cwd.get_value())>{say("Nueva conversación")}</button></div>
                    </div>
                    <div class="field end">{sure("Borrar proyecto", "¿Borrarlo? Sus conversaciones pasan a Recientes", move || if let Some(t) = d.topics.with_untracked(|t| t.iter().find(|t| id.with_value(|i| t.id == *i)).cloned()) { d.drop_topic(t) })}</div>
                }.into_any()
            }}
        </div>
    }
}
