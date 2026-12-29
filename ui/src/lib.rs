//! La ventana de Kravn: proyectos y conversaciones a la izquierda, el chat en el medio y los cambios a la derecha.
//! Cada chat es un marco con el mismo panel que usan el editor y el navegador.

mod desk;
mod projects;
mod search;
mod side;
mod state;
mod update;

use desk::{order, Begin, Desk, Diff, File, Page, Settings};
use kravn_say::{self as language, say};
use leptos::prelude::*;
use serde_json::{json, Value};
use side::{icon, small, steps};
use state::Status;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn start(begin: &str) {
    console_error_panic_hook::set_once();
    let b: Begin = serde_json::from_str(begin).expect("datos de inicio");
    language::choose(&b.tag, &b.texts);
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("lang", &b.tag);
    }
    mount_to_body(move || view! { <App begin=b.clone()/> });
}

fn paint(theme: &str) {
    if let Some(root) = document().document_element() {
        let _ = root.unchecked_into::<web_sys::HtmlElement>().style().set_property("color-scheme", theme);
    }
}

#[component]
fn App(begin: Begin) -> impl IntoView {
    let d = Desk::new(&begin);
    paint(&begin.settings.theme);
    // Lo que estaba abierto la última vez.
    let last = begin.open.iter().find(|o| o.chat == begin.front).or(begin.open.last()).cloned();
    match last {
        Some(o) => d.open(o.cwd, o.chat, o.title),
        None if d.talk.get_untracked() => d.fresh(),
        None => d.show(Page::Projects),
    }

    let heard = Closure::<dyn Fn(String)>::new(move |text: String| {
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return };
        let word = |key: &str| v[key].as_str().unwrap_or_default().to_string();
        let pane = word("pane");
        match v["kind"].as_str().unwrap_or_default() {
            "status" => {
                let Ok(new) = serde_json::from_value::<Vec<Status>>(v["chats"].clone()) else { return };
                let shown = d.front.get_untracked().and_then(|id| d.find(&id)).map(|p| p.chat.get_untracked()).unwrap_or_default();
                let before = d.status.get_untracked();
                let done = state::finished(&before, &new, &shown);
                d.unread.update(|u| u.extend(done));
                // La lista cambia al empezar y al terminar, no con cada cosa que hace.
                let mut places: Vec<String> = before.iter().chain(&new).filter(|s| before.iter().any(|o| o.chat == s.chat && o.busy) != new.iter().any(|n| n.chat == s.chat && n.busy)).map(|s| s.cwd.clone()).collect();
                places.sort();
                places.dedup();
                d.status.set(new);
                places.into_iter().for_each(|p| d.load(p));
            }
            "chat" => {
                if let Some(p) = d.find(&pane) {
                    p.chat.set(word("chat"));
                    if word("chat").is_empty() {
                        p.title.set(String::new());
                    }
                    if d.front.get_untracked() == Some(pane) {
                        order("arrange", json!({"front": word("chat")}));
                    }
                    d.load(p.cwd.get_value());
                }
            }
            "title" => {
                if let Some(p) = d.find(&pane) {
                    p.title.set(word("title"));
                }
            }
            "front" => d.bring(pane),
            "open" => d.open(word("cwd"), word("chat"), String::new()),
            "diff" => d.diff.set(Some(Diff { pane, permission: v["permission"].as_str().map(String::from), files: vec![] })),
            "diff_file" => {
                if let Ok(file) = serde_json::from_value::<File>(v["file"].clone()) {
                    d.diff.update(|d| if let Some(d) = d.as_mut().filter(|d| d.pane == pane) { d.files.push(file) });
                }
            }
            // El permiso ya se contestó: lo que se mostraba dejó de ser una propuesta.
            "diff_done" => d.diff.update(|d| if d.as_ref().is_some_and(|d| d.pane == pane && d.permission.is_some() && (v["permission"] == "*" || d.permission.as_deref() == v["permission"].as_str())) { *d = None }),
            "settings" => d.setting.set(true),
            "update" => update::heard(d, &v),
            "new" => d.fresh(),
            "folder" => d.add(),
            "talk" => d.turn(true),
            "work" => d.turn(false),
            "search" => d.searching.set(true),
            "back" => d.go(false),
            "forward" => d.go(true),
            "side" => d.side.update(|s| *s = !*s),
            "shut" => {
                if let Some(id) = d.front.get_untracked() {
                    d.shut(id);
                    if d.talk.get_untracked() && d.front.with_untracked(Option::is_none) {
                        d.fresh();
                    }
                }
            }
            _ => {}
        }
    });
    let _ = js_sys::Reflect::set(&window(), &"kravnHeard".into(), heard.as_ref());
    heard.forget();
    update::begin(d);

    let change = move |key: &'static str, value: String| {
        let on = value == "true";
        d.settings.update(|s| match key {
            "language" => s.language = value.clone(),
            "theme" => s.theme = value.clone(),
            "notifications" => s.notifications = on,
            "login" => s.login = on,
            "ctrl_enter" => s.ctrl_enter = on,
            "suggestions" => s.suggestions = on,
            _ => s.timestamps = on,
        });
        if key == "theme" {
            paint(&value);
            for p in d.panes.get_untracked() {
                let frame = document().get_element_by_id(&format!("pane-{}", p.id.get_value())).and_then(|e| e.unchecked_into::<web_sys::HtmlIFrameElement>().content_document());
                if let Some(root) = frame.and_then(|d| d.document_element()) {
                    let _ = root.unchecked_into::<web_sys::HtmlElement>().style().set_property("color-scheme", &value);
                }
            }
        }
        order("set", json!({"key": key, "value": value}));
    };
    window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            // De a uno, lo que está más arriba primero.
            if d.menu.with_untracked(Option::is_some) { d.menu.set(None) }
            else if d.naming.with_untracked(Option::is_some) { d.naming.set(None) }
            else if d.searching.get_untracked() { d.searching.set(false) }
            else { d.setting.set(false) }
        }
    });

    let toggle = move |key: &'static str, text: &str, is: fn(&Settings) -> bool| view! {
        <label class="setting"><span>{say(text)}</span><input type="checkbox" prop:checked=move || d.settings.with(is) on:change=move |e| change(key, event_target_checked(&e).to_string())/></label>
    };
    let languages = StoredValue::new(begin.languages.clone());
    let version = StoredValue::new(begin.version.clone());
    // Code sin ninguna conversación abierta muestra los proyectos.
    let page = Memo::new(move |_| d.page.get().or_else(|| (d.front.with(Option::is_none) && !d.talk.get()).then_some(Page::Projects)));
    let shown = move || if page.with(Option::is_none) { d.current() } else { None };
    let naming = move || shown().is_some_and(|p| d.naming.with(|n| n.as_ref().is_some_and(|(c, bar)| *bar && p.chat.with(|x| x == c))));
    let title = move || match page.get() {
        Some(Page::Projects) => say("Proyectos"),
        Some(Page::Topic(id)) => d.topics.with(|t| t.iter().find(|t| t.id == id).map(|t| t.name.clone())).unwrap_or_else(|| say("Nuevo proyecto")),
        None => d.current().map(|p| p.title.get()).filter(|t| !t.is_empty()).unwrap_or_else(|| say("Nueva conversación")),
    };

    view! {
        <div class="app" class:closed=move || !d.side.get()>
            <side::Side d=d/>
            <main>
                <div class="bar" data-tauri-drag-region="true">
                    <Show when=move || !d.side.get()>{steps(d)}</Show>
                    <Show when=naming fallback=move || view! { <span class="title" data-tauri-drag-region="true">{title}</span> }>
                        {move || shown().map(|p| side::naming_input(d, desk::Open { cwd: p.cwd.get_value(), chat: p.chat.get_untracked(), title: p.title.get_untracked() }))}
                    </Show>
                    <span class="where" data-tauri-drag-region="true">{move || shown().and_then(|p| p.cwd.with_value(|c| d.owner(c)))}</span>
                    <Show when=move || shown().is_some_and(|p| p.chat.with(|c| !c.is_empty()))>
                        <button class="small dots" aria-haspopup="menu" title=say("Más opciones") aria-label=say("Más opciones") on:click=move |e| if let Some(p) = shown() {
                            d.menu.set(Some(desk::Menu { cwd: p.cwd.get_value(), chat: p.chat.get_untracked(), title: p.title.get_untracked(), at: side::below(&e), bar: true }));
                        }>{icon("dots")}</button>
                    </Show>
                    {update::button(d)}
                </div>
                <div class="work">
                    <div class="frames">
                        <For each=move || d.panes.get() key=|p| p.id.get_value() children=move |p| view! {
                            <iframe id=format!("pane-{}", p.id.get_value()) src=format!("panel.html?pane={}", p.id.get_value()) title=move || p.title.get()
                                class:hidden=move || page.with(Option::is_some) || d.front.with(|f| f.as_ref() != Some(&p.id.get_value()))></iframe>
                        }/>
                        {move || match page.get() {
                            Some(Page::Topic(id)) => projects::topic(d, id).into_any(),
                            Some(Page::Projects) if d.talk.get() => projects::topics(d).into_any(),
                            Some(Page::Projects) => projects::folders(d).into_any(),
                            None => ().into_any(),
                        }}
                    </div>
                    <Show when=move || page.with(Option::is_none) && d.diff.with(|c| c.as_ref().is_some_and(|c| d.front.with(|f| f.as_ref() == Some(&c.pane))))>
                        <aside class="diff" aria-label=say("Cambios")>
                            <header>
                                <b>{move || if d.diff.with(|d| d.as_ref().is_some_and(|d| d.permission.is_some())) { say("Cambios propuestos") } else { say("Cambios") }}</b>
                                {small("close", "Cerrar", move || d.diff.set(None))}
                            </header>
                            <div class="files">{move || {
                                let cwd = d.current().map(|p| p.cwd.get_value()).unwrap_or_default();
                                d.diff.with(|d| d.as_ref().map(|d| d.files.iter().cloned().map(|f| changed(f, &cwd)).collect_view()))
                            }}</div>
                        </aside>
                    </Show>
                </div>
            </main>
            <Show when=move || d.setting.get()>
                <div class="veil" on:click=move |_| d.setting.set(false)>
                    <div class="settings" role="dialog" aria-modal="true" aria-label=say("Ajustes") on:click=|e| e.stop_propagation()>
                        <header><h2>{say("Ajustes")}</h2>{small("close", "Cerrar", move || d.setting.set(false))}</header>
                        <label class="setting"><span>{say("Idioma")}</span>
                            <select on:change=move |e| change("language", event_target_value(&e))>
                                <option value="" selected=move || d.settings.with(|s| s.language.is_empty())>{say("El de la Mac")}</option>
                                {languages.get_value().into_iter().map(|l| { let code = l.code.clone(); view! { <option value=l.code selected=move || d.settings.with(|s| s.language == code)>{l.name}</option> } }).collect_view()}
                            </select>
                        </label>
                        <label class="setting"><span>{say("Colores")}</span>
                            <select on:change=move |e| change("theme", event_target_value(&e))>
                                {[("", "Los de la Mac"), ("light", "Claros"), ("dark", "Oscuros")].map(|(v, t)| view! { <option value=v selected=move || d.settings.with(|s| s.theme == v)>{say(t)}</option> }).collect_view()}
                            </select>
                        </label>
                        {toggle("login", "Arrancar con la Mac y seguir en segundo plano", |s| s.login)}
                        {toggle("notifications", "Avisar cuando termina o necesita algo", |s| s.notifications)}
                        {toggle("ctrl_enter", "Enviar con Ctrl+Enter", |s| s.ctrl_enter)}
                        {toggle("suggestions", "Sugerir el próximo mensaje", |s| s.suggestions)}
                        {toggle("timestamps", "Mostrar la hora de los mensajes", |s| s.timestamps)}
                        <p class="note">{say("Los cambios en el chat valen para las conversaciones que abras desde ahora.")}</p>
                        {update::row(d)}
                        <footer><span>{format!("Kravn {}", version.get_value())}</span><button on:click=|_| order("turn_off", json!({}))>{say("Apagar Kravn")}</button></footer>
                    </div>
                </div>
            </Show>
            <Show when=move || d.searching.get()>{search::search(d)}</Show>
            {move || d.menu.get().map(|m| side::menu(d, m))}
            {update::notice(d)}
            <div class="notice" role="status" hidden=move || d.notice.with(Option::is_none)><span>{move || d.notice.get()}</span>{small("close", "Cerrar", move || d.notice.set(None))}</div>
        </div>
    }
}

fn changed(f: File, cwd: &str) -> impl IntoView + use<> {
    // La marca del principio mantiene las barras en su lugar: el recorte es por la izquierda para que se lea el nombre.
    let path = format!("\u{200e}{}", state::inside(&f.path, cwd));
    let number = |n: Option<usize>| n.map(|n| n.to_string());
    view! {
        <details open>
            <summary><span class="path" title=f.path.clone()>{path}</span><span class="plus">{format!("+{}", f.added)}</span><span class="less">{format!("−{}", f.removed)}</span></summary>
            {f.opaque.then(|| view! { <p class="nothing">{say("No se puede mostrar: no es texto o es demasiado grande.")}</p> })}
            {(!f.opaque && f.lines.is_empty()).then(|| view! { <p class="nothing">{say("Quedó igual que antes.")}</p> })}
            <div class="lines">
                {f.lines.into_iter().map(|l| {
                    let class = match l.kind { '+' => "line plus", '-' => "line less", '~' => "line skip", _ => "line" };
                    view! { <div class=class><i>{number(l.old)}</i><i>{number(l.new)}</i><code>{if l.kind == '~' { "⋯".into() } else { l.text }}</code></div> }
                }).collect_view()}
            </div>
            {f.cut.then(|| view! { <p class="nothing">{say("El archivo sigue: acá se muestra solo el principio.")}</p> })}
        </details>
    }
}
