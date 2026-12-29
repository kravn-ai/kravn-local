//! Lo que la ventana tiene abierto y lo que se puede hacer: lo usan la lista, la búsqueda y los proyectos.

use std::collections::HashMap;
use std::time::Duration;

use kravn_protocol::ChatInfo;
use kravn_say::say;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};

use crate::state::{self, Mark, Row, Status, Trail};

/// Chats abiertos a la vez. Los demás se vuelven a cargar al elegirlos; su trabajo sigue igual.
const MAX_OPEN: usize = 8;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = kravnInvoke, catch)]
    fn invoke(name: &str, args: &str) -> Result<js_sys::Promise, JsValue>;
}

/// Le pide algo a la parte nativa. El error es el texto para mostrar.
pub async fn attempt(name: &str, args: Value) -> Result<Value, String> {
    let told = |e: JsValue| e.as_string().unwrap_or_else(|| format!("{e:?}"));
    let answer = JsFuture::from(invoke(name, &args.to_string()).map_err(told)?).await.map_err(told)?;
    let text = js_sys::JSON::stringify(&answer).ok().and_then(|t| t.as_string());
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
}

pub async fn ask(name: &str, args: Value) -> Option<Value> {
    attempt(name, args).await.ok()
}

pub fn order(name: &'static str, args: Value) {
    spawn_local(async move { drop(ask(name, args).await) });
}

pub fn now() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

pub fn focus(id: String) {
    request_animation_frame(move || {
        if let Some(el) = document().get_element_by_id(&id) {
            let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
        }
    });
}

#[derive(Clone, Deserialize)]
pub struct Begin {
    pub tag: String,
    pub texts: String,
    pub languages: Vec<Language>,
    pub home: String,
    pub projects: Vec<String>,
    /// La carpeta de los chats sin proyecto.
    pub general: String,
    /// Donde está la carpeta de cada proyecto de Chat.
    pub topics_home: String,
    pub topics: Vec<Topic>,
    pub pins: Vec<Open>,
    pub open: Vec<Open>,
    pub front: String,
    pub status: Vec<Status>,
    pub settings: Settings,
    pub version: String,
}

#[derive(Clone, Deserialize)]
pub struct Language {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Deserialize)]
pub struct Open {
    pub cwd: String,
    pub chat: String,
    pub title: String,
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub notifications: bool,
    pub login: bool,
    pub ctrl_enter: bool,
    pub suggestions: bool,
    pub timestamps: bool,
}

#[derive(Clone, Copy)]
pub struct Pane {
    pub id: StoredValue<String>,
    pub cwd: StoredValue<String>,
    pub chat: RwSignal<String>,
    pub title: RwSignal<String>,
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct Line {
    pub kind: char,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct File {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<Line>,
    pub opaque: bool,
    pub cut: bool,
}

/// Los cambios que se están mirando, de un chat. Con `permission`, todavía no se hicieron.
#[derive(Clone, PartialEq)]
pub struct Diff {
    pub pane: String,
    pub permission: Option<String>,
    pub files: Vec<File>,
}

/// Un proyecto de Chat.
#[derive(Clone, PartialEq, Default, Deserialize)]
pub struct Topic {
    pub id: String,
    pub name: String,
    pub instructions: String,
    pub cwd: String,
    pub files: Vec<String>,
}

/// Lo que se ve en el medio cuando no es una conversación.
#[derive(Clone, PartialEq)]
pub enum Page {
    Projects,
    /// Uno de Chat. Vacío, todavía no se creó.
    Topic(String),
}

#[derive(Clone, PartialEq)]
pub enum Step {
    Pane(String),
    /// Con la pestaña desde la que se abrió.
    Page(Page, bool),
}

/// El menú de una conversación, donde se tocó.
#[derive(Clone, PartialEq)]
pub struct Menu {
    pub cwd: String,
    pub chat: String,
    pub title: String,
    pub at: (i32, i32),
    /// Se abrió desde el título, arriba del chat.
    pub bar: bool,
}

#[derive(Clone, Copy)]
pub struct Desk {
    pub home: StoredValue<String>,
    pub general: StoredValue<String>,
    topics_home: StoredValue<String>,
    /// Qué pestaña se ve: Chat o Code.
    pub talk: RwSignal<bool>,
    pub page: RwSignal<Option<Page>>,
    pub projects: RwSignal<Vec<String>>,
    pub topics: RwSignal<Vec<Topic>>,
    pub pins: RwSignal<Vec<Open>>,
    pub chats: RwSignal<HashMap<String, Vec<ChatInfo>>>,
    pub status: RwSignal<Vec<Status>>,
    pub unread: RwSignal<Vec<String>>,
    pub panes: RwSignal<Vec<Pane>>,
    pub front: RwSignal<Option<String>>,
    pub trail: RwSignal<Trail<Step>>,
    pub diff: RwSignal<Option<Diff>>,
    pub settings: RwSignal<Settings>,
    pub setting: RwSignal<bool>,
    pub searching: RwSignal<bool>,
    pub side: RwSignal<bool>,
    pub menu: RwSignal<Option<Menu>>,
    /// La conversación a la que se le está cambiando el nombre, y si es desde el título de arriba.
    pub naming: RwSignal<Option<(String, bool)>>,
    pub notice: RwSignal<Option<String>>,
    pub update: RwSignal<crate::update::Update>,
    pub clock: RwSignal<u64>,
    seen: StoredValue<HashMap<String, u64>>,
    /// Las que se cerraron, para poder volver.
    gone: StoredValue<HashMap<String, Open>>,
    count: StoredValue<u64>,
}

impl Desk {
    pub fn new(b: &Begin) -> Self {
        let desk = Desk {
            home: StoredValue::new(b.home.clone()),
            general: StoredValue::new(b.general.clone()),
            topics_home: StoredValue::new(b.topics_home.clone()),
            talk: RwSignal::new(b.projects.is_empty()),
            page: RwSignal::new(None),
            projects: RwSignal::new(b.projects.clone()),
            topics: RwSignal::new(b.topics.clone()),
            pins: RwSignal::new(b.pins.clone()),
            chats: RwSignal::new(HashMap::new()),
            status: RwSignal::new(b.status.clone()),
            unread: RwSignal::new(vec![]),
            panes: RwSignal::new(vec![]),
            front: RwSignal::new(None),
            trail: RwSignal::new(Trail::new()),
            diff: RwSignal::new(None),
            settings: RwSignal::new(b.settings.clone()),
            setting: RwSignal::new(false),
            searching: RwSignal::new(false),
            side: RwSignal::new(true),
            menu: RwSignal::new(None),
            naming: RwSignal::new(None),
            notice: RwSignal::new(None),
            update: RwSignal::new(Default::default()),
            clock: RwSignal::new(now()),
            seen: StoredValue::default(),
            gone: StoredValue::default(),
            count: StoredValue::new(0),
        };
        set_interval(move || desk.clock.set(now()), Duration::from_secs(30));
        desk.places().into_iter().for_each(|p| desk.load(p));
        desk
    }

    /// Un chat, suelto o de un proyecto de Chat.
    pub fn is_talk(&self, cwd: &str) -> bool {
        self.general.with_value(|g| g == cwd) || self.topics_home.with_value(|t| cwd.strip_prefix(t.as_str()).is_some_and(|r| r.starts_with('/')))
    }

    /// Todas las carpetas con conversaciones.
    pub fn places(&self) -> Vec<String> {
        let topics = self.topics.with_untracked(|t| t.iter().map(|t| t.cwd.clone()).collect::<Vec<_>>());
        [self.general.get_value()].into_iter().chain(topics).chain(self.projects.get_untracked()).collect()
    }

    /// El proyecto de una conversación. Los chats sueltos no tienen.
    pub fn owner(&self, cwd: &str) -> Option<String> {
        if self.is_talk(cwd) { self.topics.with(|t| t.iter().find(|t| t.cwd == cwd).map(|t| t.name.clone())) } else { Some(state::name(cwd)) }
    }

    pub fn find(&self, id: &str) -> Option<Pane> {
        self.panes.with_untracked(|all| all.iter().find(|p| p.id.with_value(|i| i == id)).copied())
    }

    fn holding(&self, chat: &str) -> Option<Pane> {
        self.panes.with_untracked(|all| all.iter().find(|p| p.chat.with_untracked(|c| c == chat)).copied())
    }

    pub fn current(&self) -> Option<Pane> {
        self.front.get().and_then(|id| self.panes.with(|all| all.iter().find(|p| p.id.with_value(|i| *i == id)).copied()))
    }

    /// Las conversaciones de una carpeta, sin las fijadas.
    pub fn rows(&self, cwd: &str) -> Vec<Row> {
        let mut all = self.all(cwd);
        self.pins.with(|p| all.retain(|r| !p.iter().any(|o| o.chat == r.chat)));
        all
    }

    pub fn all(&self, cwd: &str) -> Vec<Row> {
        self.chats.with(|c| self.status.with(|s| self.unread.with(|u| state::rows(cwd, c.get(cwd).map_or(&[], |v| v), s, u))))
    }

    /// Lo más urgente de una pestaña.
    pub fn urgent(&self, talk: bool) -> Mark {
        let places: Vec<String> = if talk { self.topics.with(|t| t.iter().map(|t| t.cwd.clone()).chain([self.general.get_value()]).collect()) } else { self.projects.get() };
        state::urgent(&places.iter().flat_map(|p| self.all(p)).collect::<Vec<_>>())
    }

    pub fn load(self, cwd: String) {
        spawn_local(async move { self.reload(cwd).await });
    }

    async fn reload(self, cwd: String) {
        let found = ask("chats", json!({"cwd": cwd})).await.and_then(|v| serde_json::from_value::<Vec<ChatInfo>>(v).ok());
        if let Some(list) = found {
            self.chats.update(|c| drop(c.insert(cwd, list)));
        }
    }

    /// Un aviso corto abajo: algo que no se pudo hacer.
    pub fn tell(self, text: String) {
        self.notice.set(Some(text.clone()));
        set_timeout(move || self.notice.update(|n| if n.as_ref() == Some(&text) { *n = None }), Duration::from_secs(7));
    }

    pub fn show(self, page: Page) {
        self.trail.update(|t| t.visit(Step::Page(page.clone(), self.talk.get_untracked())));
        self.page.set(Some(page));
    }

    pub fn shut(self, id: String) {
        let Some(pane) = self.find(&id) else { return };
        let (cwd, chat) = (pane.cwd.get_value(), pane.chat.get_untracked());
        let mine = self.is_talk(&cwd);
        let next = self.panes.with_untracked(|all| {
            let all: Vec<&Pane> = all.iter().filter(|p| p.cwd.with_value(|c| self.is_talk(c)) == mine).collect();
            let at = all.iter().position(|p| p.id.with_value(|i| *i == id)).unwrap_or(0);
            all.get(at + 1).or(at.checked_sub(1).and_then(|n| all.get(n))).map(|p| p.id.get_value())
        });
        if self.front.get_untracked().as_ref() == Some(&id) {
            self.front.set(next);
        }
        self.panes.update(|all| all.retain(|p| p.id.with_value(|i| *i != id)));
        self.diff.update(|d| if d.as_ref().is_some_and(|d| d.pane == id) { *d = None });
        if chat.is_empty() {
            self.trail.update(|t| t.forget(&Step::Pane(id.clone())));
        } else {
            self.gone.update_value(|g| drop(g.insert(id.clone(), Open { cwd: cwd.clone(), chat, title: pane.title.get_untracked() })));
        }
        self.load(cwd);
        order("pane_close", json!({"id": id}));
    }

    pub fn bring(self, id: String) {
        self.seen.update_value(|s| { s.insert(id.clone(), js_sys::Date::now() as u64); });
        let Some(pane) = self.find(&id) else { return };
        self.talk.set(pane.cwd.with_value(|c| self.is_talk(c)));
        self.page.set(None);
        self.trail.update(|t| t.visit(Step::Pane(id.clone())));
        let chat = pane.chat.get_untracked();
        self.unread.update(|u| u.retain(|c| *c != chat));
        order("arrange", json!({"front": chat}));
        self.front.set(Some(id.clone()));
        let open: Vec<String> = self.panes.with_untracked(|all| all.iter().map(|p| p.id.get_value()).collect());
        if let Some(old) = self.seen.with_value(|s| state::oldest(s, &open, &id, MAX_OPEN)) {
            self.shut(old);
        }
        // Para escribir sin tener que tocar el chat.
        focus(format!("pane-{id}"));
    }

    pub fn open(self, cwd: String, chat: String, title: String) {
        let same = self.panes.with_untracked(|all| all.iter().find(|p| p.chat.with_untracked(|c| *c == chat) && (!chat.is_empty() || p.cwd.with_value(|c| *c == cwd))).map(|p| p.id.get_value()));
        if let Some(id) = same {
            return self.bring(id);
        }
        self.count.update_value(|c| *c += 1);
        // Ordenados como se abrieron, y distintos de los de una ventana anterior.
        self.open_as(format!("{}-{:03}", js_sys::Date::now() as u64, self.count.get_value()), Open { cwd, chat, title });
    }

    fn open_as(self, id: String, o: Open) {
        spawn_local(async move {
            let Some(mut given) = ask("pane_open", json!({"id": id, "cwd": o.cwd, "chat": o.chat})).await else { return };
            given["theme"] = json!(self.settings.with_untracked(|s| s.theme.clone()));
            // El marco lo lee al cargar.
            if let (Ok(all), Ok(v)) = (js_sys::Reflect::get(&window(), &"kravnPanes".into()), js_sys::JSON::parse(&given.to_string())) {
                let _ = js_sys::Reflect::set(&all, &id.as_str().into(), &v);
            }
            self.panes.update(|all| all.push(Pane { id: StoredValue::new(id.clone()), cwd: StoredValue::new(o.cwd), chat: RwSignal::new(o.chat), title: RwSignal::new(o.title) }));
            self.bring(id);
        });
    }

    pub fn start(self, cwd: String) {
        self.open(cwd, String::new(), String::new());
    }

    pub fn add(self) {
        spawn_local(async move {
            if let Some(cwd) = ask("add_project", json!({})).await.and_then(|v| v.as_str().map(String::from)) {
                self.projects.update(|p| {
                    p.retain(|o| *o != cwd);
                    p.insert(0, cwd.clone());
                });
                self.load(cwd.clone());
                self.start(cwd);
            }
        });
    }

    pub fn fresh(self) {
        if self.talk.get_untracked() {
            return self.start(self.general.get_value());
        }
        let here = self.front.get_untracked().and_then(|id| self.find(&id)).map(|p| p.cwd.get_value());
        match here.or_else(|| self.projects.with_untracked(|p| p.first().cloned())) {
            Some(cwd) => self.start(cwd),
            None => self.add(),
        }
    }

    /// Al cambiar de pestaña vuelve lo último que se vio ahí. Un chat no necesita nada para empezar.
    pub fn turn(self, to_talk: bool) {
        if self.talk.get_untracked() == to_talk && self.front.with_untracked(Option::is_some) {
            return self.page.set(None);
        }
        self.talk.set(to_talk);
        self.page.set(None);
        let ids = self.panes.with_untracked(|all| all.iter().filter(|p| p.cwd.with_value(|c| self.is_talk(c)) == to_talk).map(|p| p.id.get_value()).collect::<Vec<_>>());
        match ids.into_iter().max_by_key(|id| self.seen.with_value(|s| s.get(id).copied())) {
            Some(id) => self.bring(id),
            None if to_talk => self.fresh(),
            None => {
                self.front.set(None);
                self.show(Page::Projects);
            }
        }
    }

    pub fn go(self, forward: bool) {
        match self.trail.try_update(|t| t.go(forward)).flatten() {
            Some(Step::Page(page, talk)) => {
                self.talk.set(talk);
                self.page.set(Some(page));
            }
            Some(Step::Pane(id)) if self.find(&id).is_some() => self.bring(id),
            Some(Step::Pane(id)) => {
                if let Some(o) = self.gone.with_value(|g| g.get(&id).cloned()) {
                    // Pudo haberse abierto de nuevo por otro lado.
                    match self.holding(&o.chat) {
                        Some(p) => self.bring(p.id.get_value()),
                        None => self.open_as(id, o),
                    }
                }
            }
            None => {}
        }
    }

    pub fn pin(self, cwd: String, chat: String, on: bool) {
        self.pins.update(|p| {
            p.retain(|o| o.chat != chat);
            if on {
                p.push(Open { cwd: cwd.clone(), chat: chat.clone(), title: String::new() });
            }
        });
        order("pin", json!({"cwd": cwd, "chat": chat, "on": on}));
    }

    pub fn rename(self, cwd: String, chat: String, title: String) {
        self.naming.set(None);
        let title = title.trim().to_string();
        if title.is_empty() {
            return;
        }
        self.chats.update(|all| all.get_mut(&cwd).into_iter().flatten().filter(|c| c.id == chat).for_each(|c| c.title = title.clone()));
        if let Some(p) = self.holding(&chat) {
            p.title.set(title.clone());
        }
        self.edit(cwd, json!({"chat": chat, "title": title}));
    }

    pub fn archive(self, cwd: String, chat: String, on: bool) {
        if on {
            self.pin(cwd.clone(), chat.clone(), false);
            self.close(&chat);
        }
        self.edit(cwd, json!({"chat": chat, "archived": on}));
    }

    fn edit(self, cwd: String, mut args: Value) {
        args["cwd"] = json!(cwd);
        spawn_local(async move {
            if let Err(e) = attempt("chat_edit", args).await {
                self.tell(e);
            }
            self.reload(cwd).await;
        });
    }

    /// La saca de la vista. Devuelve si era la que se estaba viendo.
    fn close(self, chat: &str) -> bool {
        let Some(pane) = self.holding(chat) else { return false };
        let shown = self.front.with_untracked(|f| f.as_ref() == Some(&pane.id.get_value()));
        self.shut(pane.id.get_value());
        if shown {
            match self.front.get_untracked() {
                Some(id) => self.bring(id),
                None if self.talk.get_untracked() => self.fresh(),
                None => self.show(Page::Projects),
            }
        }
        shown
    }

    /// Las que están trabajando no se tocan. Lo que muestra otra pantalla lo sabe la parte nativa.
    fn working(self, chat: &str) -> bool {
        let busy = self.status.with_untracked(|s| s.iter().any(|s| s.chat == chat && s.busy));
        if busy {
            self.tell(say("Esa conversación está trabajando. Detenela o esperá a que termine."));
        }
        busy
    }

    pub fn delete(self, o: Open) {
        if self.working(&o.chat) {
            return;
        }
        let shown = self.close(&o.chat);
        spawn_local(async move {
            match attempt("chat_delete", json!({"cwd": o.cwd, "chat": o.chat})).await {
                Ok(_) => {
                    self.pins.update(|p| p.retain(|p| p.chat != o.chat));
                    let ids: Vec<String> = self.gone.with_value(|g| g.iter().filter(|(_, g)| g.chat == o.chat).map(|(id, _)| id.clone()).collect());
                    self.trail.update(|t| ids.into_iter().for_each(|id| t.forget(&Step::Pane(id))));
                }
                Err(e) => {
                    self.tell(e);
                    if shown {
                        self.open(o.cwd.clone(), o.chat, o.title);
                    }
                }
            }
            self.reload(o.cwd).await;
        });
    }

    /// A otro proyecto de Chat, o a los chats sueltos.
    pub fn move_to(self, o: Open, to: String) {
        if o.cwd == to || self.working(&o.chat) {
            return;
        }
        let shown = self.close(&o.chat);
        spawn_local(async move {
            let there = match attempt("chat_move", json!({"cwd": o.cwd, "chat": o.chat, "to": to})).await {
                Ok(_) => {
                    self.moved(|p| p.chat == o.chat, &to);
                    to
                }
                Err(e) => {
                    self.tell(e);
                    o.cwd.clone()
                }
            };
            self.reload(o.cwd).await;
            self.reload(there.clone()).await;
            if shown {
                self.open(there, o.chat, o.title);
            }
        });
    }

    fn moved(self, which: impl Fn(&Open) -> bool, to: &str) {
        self.pins.update(|p| p.iter_mut().filter(|p| which(p)).for_each(|p| p.cwd = to.into()));
        self.gone.update_value(|g| g.values_mut().filter(|p| which(p)).for_each(|p| p.cwd = to.into()));
    }

    /// Guarda lo que devolvió la parte nativa.
    pub fn keep(self, topic: Topic) {
        self.topics.update(|all| match all.iter_mut().find(|t| t.id == topic.id) {
            Some(t) => *t = topic,
            None => all.insert(0, topic),
        });
    }

    pub fn drop_topic(self, topic: Topic) {
        let busy = self.status.with_untracked(|s| s.iter().find(|s| s.cwd == topic.cwd && s.busy).map(|s| s.chat.clone()));
        if busy.is_some_and(|chat| self.working(&chat)) {
            return;
        }
        let mine: Vec<String> = self.panes.with_untracked(|p| p.iter().filter(|p| p.cwd.with_value(|c| *c == topic.cwd)).map(|p| p.id.get_value()).collect());
        mine.into_iter().for_each(|id| self.shut(id));
        spawn_local(async move {
            if let Err(e) = attempt("topic_delete", json!({"id": topic.id})).await {
                return self.tell(e);
            }
            let general = self.general.get_value();
            self.moved(|p| p.cwd == topic.cwd, &general);
            self.topics.update(|all| all.retain(|t| t.id != topic.id));
            self.chats.update(|c| drop(c.remove(&topic.cwd)));
            self.trail.update(|t| t.forget(&Step::Page(Page::Topic(topic.id.clone()), true)));
            self.reload(general).await;
            self.show(Page::Projects);
        });
    }
}
