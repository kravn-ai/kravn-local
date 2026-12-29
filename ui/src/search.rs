//! Buscar en todas las conversaciones: por el título al instante y por lo que se dijo un momento después.

use kravn_say::say;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use wasm_bindgen_futures::spawn_local;

use crate::desk::{ask, focus, Desk, Open};
use crate::side::icon;
use crate::state::plain;

const MOST: usize = 40;

#[derive(Clone, PartialEq, Deserialize)]
struct Hit {
    cwd: String,
    chat: String,
    text: String,
}

#[derive(Clone, PartialEq)]
struct Found {
    cwd: String,
    chat: String,
    title: String,
    text: String,
    archived: bool,
    updated: u64,
}

pub fn search(d: Desk) -> impl IntoView {
    d.places().into_iter().for_each(|p| d.load(p));
    let query = RwSignal::new(String::new());
    let hits = RwSignal::new(Vec::<Hit>::new());
    let chosen = RwSignal::new(0usize);
    let waiting = RwSignal::new(false);
    let found = Memo::new(move |_| {
        let wanted = query.with(|q| plain(q));
        let texts = hits.get();
        let mut all: Vec<(bool, Found)> = d.chats.with(|c| c.iter().flat_map(|(cwd, list)| list.iter().map(move |c| (cwd, c))).filter_map(|(cwd, c)| {
            let titled = plain(&c.title).contains(&wanted);
            let text = texts.iter().find(|h| h.chat == c.id).map(|h| h.text.clone());
            let archived = c.archived;
            // Sin nada escrito son las últimas, sin las archivadas.
            (if wanted.is_empty() { !archived } else { titled || text.is_some() }).then(|| (!titled, Found { cwd: cwd.clone(), chat: c.id.clone(), title: c.title.clone(), text: text.unwrap_or_default(), archived, updated: c.updated }))
        }).collect());
        all.sort_by_key(|(said, f)| (*said, u64::MAX - f.updated));
        all.into_iter().map(|(_, f)| f).take(if wanted.is_empty() { 12 } else { MOST }).collect::<Vec<_>>()
    });
    let typed = move |text: String| {
        query.set(text.clone());
        chosen.set(0);
        hits.set(vec![]);
        waiting.set(!text.trim().is_empty());
        set_timeout(move || {
            if query.with_untracked(|q| *q != text) || text.trim().is_empty() {
                return;
            }
            spawn_local(async move {
                let said = ask("search", json!({"places": d.places(), "query": text})).await.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
                // Pudo haber seguido escribiendo o haber cerrado la búsqueda.
                if query.try_with_untracked(|q| *q == text) == Some(true) {
                    hits.set(said);
                    waiting.set(false);
                }
            });
        }, Duration::from_millis(250));
    };
    let go = move |f: Found| {
        d.searching.set(false);
        let o = Open { cwd: f.cwd, chat: f.chat, title: f.title };
        d.open(o.cwd, o.chat, o.title);
    };
    let keys = move |e: web_sys::KeyboardEvent| {
        let last = found.with_untracked(Vec::len).saturating_sub(1);
        match e.key().as_str() {
            "ArrowDown" => chosen.update(|c| *c = (*c + 1).min(last)),
            "ArrowUp" => chosen.update(|c| *c = c.saturating_sub(1)),
            "Enter" => if let Some(f) = found.with_untracked(|f| f.get(chosen.get_untracked()).cloned()) { go(f) },
            _ => return,
        }
        e.prevent_default();
        if let Some(el) = document().get_element_by_id(&format!("found-{}", chosen.get_untracked())) {
            el.scroll_into_view_with_bool(false);
        }
    };
    focus("search".into());
    view! {
        <div class="veil high" on:click=move |_| d.searching.set(false)>
            <div class="search" role="dialog" aria-modal="true" aria-label=say("Buscar") on:click=|e| e.stop_propagation()>
                <label>{icon("search")}<input id="search" type="text" autocomplete="off" spellcheck="false" placeholder=say("Buscar en todas las conversaciones") aria-label=say("Buscar en todas las conversaciones")
                    role="combobox" aria-expanded="true" aria-controls="found" aria-activedescendant=move || format!("found-{}", chosen.get()) on:input=move |e| typed(event_target_value(&e)) on:keydown=keys/></label>
                <div class="found" id="found" role="listbox">
                    {move || found.get().into_iter().enumerate().map(|(n, f)| {
                        let place = d.owner(&f.cwd).unwrap_or_else(|| "Chat".into());
                        let place = if f.archived { format!("{place} · {}", say("Archivada")) } else { place };
                        let (title, text) = (f.title.clone(), f.text.clone());
                        view! {
                            <button id=format!("found-{n}") role="option" tabindex="-1" aria-selected=move || (chosen.get() == n).to_string() on:click=move |_| go(f.clone())>
                                <span class="name">{title}</span><span class="where">{place}</span>
                                {(!text.is_empty()).then(|| view! { <span class="said">{text}</span> })}
                            </button>
                        }
                    }).collect_view()}
                    <Show when=move || found.with(Vec::is_empty)><p class="nothing">{move || if waiting.get() { say("Buscando…") } else { say("No se encontró nada") }}</p></Show>
                </div>
            </div>
        </div>
    }
}
