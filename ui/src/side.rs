//! La lista de la izquierda y el menú de cada conversación.

use kravn_say::say;
use leptos::prelude::*;
use wasm_bindgen::prelude::*;

use crate::desk::{focus, order, Desk, Menu, Open, Page};
use crate::state::{self, Mark, Row};

/// Conversaciones de cada proyecto antes de «Ver más».
const FEW: usize = 6;
/// Lo mismo para los chats sueltos, que tienen casi toda la lista para ellos.
const MANY: usize = 40;

/// Dibujos de una línea, todos del mismo tamaño.
pub fn icon(name: &str) -> impl IntoView + use<> {
    let path = match name {
        "side" => "<rect x='2' y='3' width='12' height='10' rx='2'/><path d='M6.2 3v10'/>",
        "back" => "<path d='M9.8 3.5 5.3 8l4.5 4.5'/>",
        "forward" => "<path d='M6.2 3.5 10.7 8l-4.5 4.5'/>",
        "chat" => "<path d='M13.5 7.6c0 2.7-2.5 4.9-5.5 4.9-.7 0-1.4-.1-2-.3L3 13.4l.7-2.5c-.8-.9-1.2-2-1.2-3.3 0-2.7 2.5-4.9 5.5-4.900s5.5 2.2 5.5 4.900z'/>",
        "code" => "<path d='M5.2 4.5 1.8 8l3.4 3.500M10.8 4.5 14.2 8l-3.4 3.500M9.2 3 6.8 13'/>",
        "new" => "<circle cx='8' cy='8' r='5.8'/><path d='M8 5.400v5.200M5.4 8h5.2'/>",
        "search" => "<circle cx='7' cy='7' r='4.3'/><path d='m10.2 10.2 3.3 3.3'/>",
        "projects" => "<path d='M2 4.700c0-.7.5-1.2 1.2-1.200h2.900l1.4 1.700h5.300c.7 0 1.2.5 1.2 1.200v5.200c0 .7-.5 1.2-1.2 1.200H3.200c-.7 0-1.2-.5-1.2-1.200z'/>",
        "settings" => "<path d='M2.5 5h6M12 5h1.500M2.5 11H4M7.5 11h6'/><circle cx='10.2' cy='5' r='1.7'/><circle cx='5.7' cy='11' r='1.7'/>",
        "dots" => "<path stroke-width='2' d='M3.5 8h.01M8 8h.01M12.5 8h.01'/>",
        "file" => "<path d='M4 2.500h5l3 3v8H4zM9 2.500v3h3'/>",
        _ => "<path d='m4 4 8 8M12 4l-8 8'/>",
    };
    let svg = format!("<svg viewBox='0 0 16 16' width='16' height='16' fill='none' stroke='currentColor' stroke-width='1.3' stroke-linecap='round' stroke-linejoin='round'>{path}</svg>");
    view! { <span class="icon" aria-hidden="true" inner_html=svg></span> }
}

pub fn small<F: Fn() + 'static>(name: &'static str, text: &str, act: F) -> impl IntoView + use<F> {
    let text = say(text);
    view! { <button class="small" title=text.clone() aria-label=text on:click=move |_| act()>{icon(name)}</button> }
}

/// Un botón que borra: hay que tocarlo dos veces.
pub fn sure<F: Fn() + 'static>(text: &str, again: &str, act: F) -> impl IntoView + use<F> {
    let armed = RwSignal::new(false);
    let (text, again) = (say(text), say(again));
    view! { <button class="danger" class:armed=armed on:click=move |_| if armed.get_untracked() { act() } else { armed.set(true) }>{move || if armed.get() { again.clone() } else { text.clone() }}</button> }
}

pub fn label(mark: Mark) -> (String, &'static str) {
    match mark {
        Mark::None => (String::new(), "mark"),
        Mark::Working => (say("Trabajando…"), "mark working"),
        Mark::Waiting => (say("Te espera"), "mark waiting"),
        Mark::New => (say("Terminó"), "mark new"),
    }
}

/// Ocultar la lista, atrás y adelante. Con la lista oculta pasan a la barra de arriba.
pub fn steps(d: Desk) -> impl IntoView {
    let step = move |name: &'static str, text: &str, forward: bool| {
        let text = say(text);
        view! { <button class="small" title=text.clone() aria-label=text disabled=move || !d.trail.with(|t| t.can(forward)) on:click=move |_| d.go(forward)>{icon(name)}</button> }
    };
    view! {
        <div class="steps">
            {small("side", "Mostrar u ocultar la lista", move || d.side.update(|s| *s = !*s))}
            {step("back", "Atrás", false)}
            {step("forward", "Adelante", true)}
        </div>
    }
}

/// Para escribir el nombre nuevo en el lugar. Escape lo deja como estaba, y pasar a otra app no lo termina.
pub fn naming_input(d: Desk, o: Open) -> impl IntoView {
    let title = o.title.clone();
    let save = move |text: String| if d.naming.with_untracked(Option::is_some) { d.rename(o.cwd.clone(), o.chat.clone(), if text == o.title { String::new() } else { text }) };
    let enter = save.clone();
    let select = |e: web_sys::FocusEvent| event_target::<web_sys::HtmlInputElement>(&e).select();
    view! {
        <input id="naming" class="naming" aria-label=say("Cambiar nombre") prop:value=title
            on:focus=select
            on:blur=move |e| if document().has_focus().unwrap_or(true) { save(event_target_value(&e)) }
            on:keydown=move |e| if e.key() == "Enter" { enter(event_target_value(&e)) }/>
    }
}

/// Abajo del botón, también si se lo apretó con el teclado.
pub fn below(e: &web_sys::MouseEvent) -> (i32, i32) {
    let button = e.current_target().map(|t| t.unchecked_into::<web_sys::Element>().get_bounding_client_rect());
    button.map_or((e.client_x(), e.client_y()), |r| (r.left() as i32, r.bottom() as i32 + 2))
}

pub fn row(d: Desk, cwd: String, r: Row) -> impl IntoView {
    let o = StoredValue::new(Open { cwd, chat: r.chat.clone(), title: r.title.clone() });
    let is = move || d.page.with(Option::is_none) && d.current().is_some_and(|p| o.with_value(|o| p.chat.with(|x| *x == o.chat)));
    let naming = move || d.naming.with(|n| o.with_value(|o| n.as_ref().is_some_and(|(c, bar)| *c == o.chat && !bar)));
    let menu = move |at: (i32, i32)| {
        let o = o.get_value();
        d.menu.set(Some(Menu { cwd: o.cwd, chat: o.chat, title: o.title, at, bar: false }));
    };
    let (label, class) = label(r.mark);
    view! {
        <div class="row" class:on=is on:contextmenu=move |e| { e.prevent_default(); menu((e.client_x(), e.client_y())) }>
            <Show when=move || !naming() fallback=move || naming_input(d, o.get_value())>
                <button class="chat" class:on=is aria-current=move || is().then_some("true") title=o.with_value(|o| o.title.clone()) on:click=move |_| { let o = o.get_value(); d.open(o.cwd, o.chat, o.title) }>
                    <span class=class role="img" aria-label=label.clone() title=label.clone()></span>
                    <span class="name">{o.with_value(|o| o.title.clone())}</span>
                    <span class="ago">{move || state::ago(d.clock.get(), r.updated)}</span>
                </button>
                <button class="small dots" aria-haspopup="menu" title=say("Más opciones") aria-label=say("Más opciones") on:click=move |e| menu(below(&e))>{icon("dots")}</button>
            </Show>
        </div>
    }
}

pub fn rows(d: Desk, cwd: impl Fn(&Row) -> String + Copy + Send + Sync + 'static, list: impl Fn() -> Vec<Row> + Send + Sync + 'static) -> impl IntoView {
    view! { <For each=list key=|r| (r.chat.clone(), r.title.clone(), r.updated, r.mark as u8) children=move |r| row(d, cwd(&r), r)/> }
}

fn arrow(open: impl Fn() -> bool + Copy + Send + Sync + 'static, name: impl Fn() -> String + Send + 'static, title: String, act: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button class="fold" aria-expanded=move || open().to_string() title=title on:click=move |_| act()>
            <b>{name}</b><span class="arrow" aria-hidden="true">"›"</span>
        </button>
    }
}

/// Un proyecto y sus conversaciones, de cualquiera de las dos pestañas.
fn project(d: Desk, folded: RwSignal<Vec<String>>, cwd: String) -> impl IntoView {
    let talk = d.is_talk(&cwd);
    let at = StoredValue::new(cwd.clone());
    let whole = RwSignal::new(false);
    let shown = move || !folded.with(|f| at.with_value(|c| f.contains(c)));
    let list = Memo::new(move |_| at.with_value(|c| d.rows(c)));
    let hidden = move || if whole.get() { 0 } else { list.with(Vec::len).saturating_sub(FEW) };
    let none = move || at.with_value(|c| d.all(c).is_empty());
    let topic = move || d.topics.with_untracked(|t| t.iter().find(|t| at.with_value(|c| t.cwd == *c)).map(|t| t.id.clone()));
    let place = if talk { String::new() } else { d.home.with_value(|h| state::place(&cwd, h)) };
    view! {
        <section class="project">
            <header>
                {arrow(shown, move || at.with_value(|c| d.owner(c)).unwrap_or_default(), place, move || folded.update(|f| if shown() { f.push(at.get_value()) } else { f.retain(|c| at.with_value(|a| c != a)) }))}
                {if talk {
                    small("settings", "Instrucciones y archivos", move || if let Some(id) = topic() { d.show(Page::Topic(id)) }).into_any()
                } else {
                    small("close", "Quitar de la lista. No borra nada.", move || { d.projects.update(|p| p.retain(|c| at.with_value(|a| c != a))); order("hide_project", serde_json::json!({"cwd": at.get_value()})) }).into_any()
                }}
                {small("new", "Nueva conversación", move || d.start(at.get_value()))}
            </header>
            <Show when=shown>
                {rows(d, move |_| at.get_value(), move || list.with(|l| l.iter().take(if whole.get() { usize::MAX } else { FEW }).cloned().collect()))}
                <Show when=none><p class="nothing">{say("Sin conversaciones")}</p></Show>
                <Show when=move || { hidden() != 0 }>
                    <button class="more" on:click=move |_| whole.set(true)>{move || say("Ver {} más").replace("{}", &hidden().to_string())}</button>
                </Show>
            </Show>
        </section>
    }
}

#[component]
pub fn Side(d: Desk) -> impl IntoView {
    let folded = RwSignal::new(Vec::<String>::new());
    let limit = RwSignal::new(MANY);
    let talks = Memo::new(move |_| d.general.with_value(|c| d.rows(c)));
    let more = move || talks.with(Vec::len).saturating_sub(limit.get());
    // Las fijadas de la pestaña que se ve, con su carpeta.
    let pins = Memo::new(move |_| {
        let talk = d.talk.get();
        d.pins.with(|p| p.iter().filter(|o| d.is_talk(&o.cwd) == talk).filter_map(|o| d.all(&o.cwd).into_iter().find(|r| r.chat == o.chat)).collect::<Vec<_>>())
    });
    let pinned_at = move |r: &Row| d.pins.with_untracked(|p| p.iter().find(|o| o.chat == r.chat).map(|o| o.cwd.clone())).unwrap_or_default();
    let section = move |key: &'static str, text: &str| {
        let text = say(text);
        let shown = move || !folded.with(|f| f.iter().any(|k| k == key));
        (shown, view! { <header>{arrow(shown, move || text.clone(), String::new(), move || folded.update(|f| if shown() { f.push(key.into()) } else { f.retain(|k| k != key) }))}</header> })
    };
    let tab = move |name: &'static str, picture: &'static str, talk: bool| {
        // La marca de lo que pasa en la otra pestaña.
        let mark = move || if d.talk.get() == talk { Mark::None } else { d.urgent(talk) };
        view! {
            <button role="tab" aria-selected=move || (d.talk.get() == talk).to_string() on:click=move |_| d.turn(talk)>
                {icon(picture)}{say(name)}<span class=move || label(mark()).1 role="img" aria-label=move || label(mark()).0 title=move || label(mark()).0></span>
            </button>
        }
    };
    let item = move |name: &'static str, text: &str, keys: &'static str, act: fn(Desk)| view! {
        <button class="item" on:click=move |_| act(d)>{icon(name)}<span>{say(text)}</span><kbd>{keys}</kbd></button>
    };
    let (pins_shown, pins_head) = section("pins", "Fijadas");
    let (loose_shown, loose_head) = section("loose", "Recientes");
    view! {
        <aside class="side" aria-label=say("Proyectos y conversaciones")>
            <div class="top" data-tauri-drag-region="true">{steps(d)}</div>
            <div class="tabs" role="tablist">{tab("Chat", "chat", true)}{tab("Code", "code", false)}</div>
            <div class="items">
                {item("new", "Nueva conversación", "⌘N", |d| d.fresh())}
                {item("search", "Buscar", "⌘K", |d| d.searching.set(true))}
                {item("projects", "Proyectos", "", |d| d.show(Page::Projects))}
            </div>
            <nav>
                <section class="project" hidden=move || pins.with(Vec::is_empty)>
                    {pins_head}
                    <Show when=pins_shown>{rows(d, pinned_at, move || pins.get())}</Show>
                </section>
                <div class="codes" hidden=move || d.talk.get()>
                    <For each=move || d.projects.get() key=|p| p.clone() children=move |p| project(d, folded, p)/>
                </div>
                <div class="talks" hidden=move || !d.talk.get()>
                    <For each=move || d.topics.get() key=|t| t.id.clone() children=move |t| project(d, folded, t.cwd)/>
                    <section class="project">
                        {loose_head}
                        <Show when=loose_shown>
                            {rows(d, move |_| d.general.get_value(), move || talks.with(|t| t.iter().take(limit.get()).cloned().collect()))}
                            <Show when=move || talks.with(Vec::is_empty)><p class="nothing">{say("Sin conversaciones")}</p></Show>
                            <Show when=move || { more() != 0 }>
                                <button class="more" on:click=move |_| limit.update(|l| *l += MANY)>{move || say("Ver {} más").replace("{}", &more().to_string())}</button>
                            </Show>
                        </Show>
                    </section>
                </div>
            </nav>
            <footer><button class="item" on:click=move |_| d.setting.set(true)>{icon("settings")}<span>{say("Ajustes")}</span></button></footer>
        </aside>
    }
}

/// El menú de una conversación. Va arriba de todo para que la lista no lo corte.
pub fn menu(d: Desk, m: Menu) -> impl IntoView {
    focus("menu-first".into());
    let o = StoredValue::new(Open { cwd: m.cwd.clone(), chat: m.chat.clone(), title: m.title });
    let (cwd, chat) = (m.cwd, m.chat);
    let (pinned, talk) = (d.pins.with_untracked(|p| p.iter().any(|p| p.chat == chat)), d.is_talk(&cwd));
    let archived = d.chats.with_untracked(|c| c.get(&cwd).is_some_and(|l| l.iter().any(|c| c.id == chat && c.archived)));
    let moving = RwSignal::new(false);
    let places: Vec<(String, String)> = [(d.general.get_value(), say("Sin proyecto"))].into_iter().chain(d.topics.get_untracked().into_iter().map(|t| (t.cwd, t.name))).filter(|(c, _)| *c != cwd).collect();
    let places = StoredValue::new(places);
    let edge = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(800.0) as i32;
    let style = format!("left:{}px;top:{}px", m.at.0.min(edge(window().inner_width()) - 236).max(8), m.at.1.min(edge(window().inner_height()) - 250).max(8));
    let close = move || d.menu.set(None);
    let arrows = move |e: web_sys::KeyboardEvent| {
        let here = document().active_element();
        let next = match e.key().as_str() {
            "ArrowDown" => here.and_then(|h| h.next_element_sibling()),
            "ArrowUp" => here.and_then(|h| h.previous_element_sibling()),
            _ => return,
        };
        e.prevent_default();
        if let Some(n) = next {
            let _ = n.unchecked_into::<web_sys::HtmlElement>().focus();
        }
    };
    view! {
        <div class="away" on:click=move |_| close() on:contextmenu=move |e| { e.prevent_default(); close() }></div>
        <div class="menu" role="menu" aria-label=say("Más opciones") style=style on:keydown=arrows>
            <button id="menu-first" role="menuitem" on:click=move |_| { let o = o.get_value(); d.pin(o.cwd, o.chat, !pinned); close() }>{if pinned { say("Desfijar") } else { say("Fijar") }}</button>
            <button role="menuitem" on:click=move |_| { d.naming.set(Some((o.with_value(|o| o.chat.clone()), m.bar))); close(); focus("naming".into()) }>{say("Cambiar nombre")}</button>
            {(talk && !places.with_value(Vec::is_empty)).then(|| view! {
                <button role="menuitem" aria-expanded=move || moving.get().to_string() on:click=move |_| moving.update(|m| *m = !*m)>{say("Mover a un proyecto")}</button>
                <Show when=move || moving.get()>
                    <div class="places">{places.get_value().into_iter().map(|(to, name)| view! {
                        <button role="menuitem" on:click=move |_| { d.move_to(o.get_value(), to.clone()); close() }>{name}</button>
                    }).collect_view()}</div>
                </Show>
            })}
            <button role="menuitem" on:click=move |_| { let o = o.get_value(); d.archive(o.cwd, o.chat, !archived); close() }>{if archived { say("Sacar del archivo") } else { say("Archivar") }}</button>
            {sure("Borrar", "¿Borrar? No se puede deshacer", move || { d.delete(o.get_value()); close() })}
        </div>
    }
}
