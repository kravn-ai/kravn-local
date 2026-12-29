//! Lo que se ve en la lista de la izquierda, sin nada de interfaz.

use std::collections::HashMap;

use kravn_protocol::ChatInfo;
use kravn_say::say;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Status {
    pub chat: String,
    pub cwd: String,
    pub title: String,
    pub busy: bool,
    pub waiting: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    None,
    Working,
    Waiting,
    /// Terminó y todavía no se miró.
    New,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub chat: String,
    pub title: String,
    pub updated: u64,
    pub mark: Mark,
}

/// Las conversaciones de un proyecto: primero las que están en curso y después las guardadas, sin las archivadas.
pub fn rows(cwd: &str, saved: &[ChatInfo], live: &[Status], unread: &[String]) -> Vec<Row> {
    let mark = |chat: &str| match live.iter().find(|s| s.chat == chat) {
        Some(s) if s.waiting => Mark::Waiting,
        Some(s) if s.busy => Mark::Working,
        _ if unread.iter().any(|u| u == chat) => Mark::New,
        _ => Mark::None,
    };
    // Recién empezada: todavía no está en el disco.
    let fresh = live.iter().filter(|s| s.cwd == cwd && s.busy && !saved.iter().any(|c| c.id == s.chat));
    let mut all: Vec<Row> = fresh.map(|s| Row { chat: s.chat.clone(), title: s.title.clone(), updated: u64::MAX, mark: mark(&s.chat) }).collect();
    all.extend(saved.iter().filter(|c| !c.archived || mark(&c.id) != Mark::None).map(|c| Row { chat: c.id.clone(), title: c.title.clone(), updated: c.updated, mark: mark(&c.id) }));
    all
}

/// Lo más urgente de una lista, para la pestaña que no se está mirando.
pub fn urgent(rows: &[Row]) -> Mark {
    [Mark::Waiting, Mark::New, Mark::Working].into_iter().find(|m| rows.iter().any(|r| r.mark == *m)).unwrap_or(Mark::None)
}

/// "ahora", "5 min", "3 h", "2 d".
pub fn ago(now: u64, at: u64) -> String {
    match now.saturating_sub(at) / 60 {
        _ if at == u64::MAX => String::new(),
        0 => say("ahora"),
        m @ 1..60 => format!("{m} {}", say("min")),
        m @ 60..1440 => format!("{} {}", m / 60, say("h")),
        m => format!("{} {}", m / 1440, say("d")),
    }
}

pub fn name(cwd: &str) -> String {
    cwd.rsplit('/').find(|p| !p.is_empty()).unwrap_or(cwd).to_string()
}

/// La ruta con `~`, para distinguir dos carpetas con el mismo nombre.
pub fn place(cwd: &str, home: &str) -> String {
    match cwd.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => format!("~{rest}"),
        _ => cwd.into(),
    }
}

/// La ruta dentro del proyecto. La de otro lado queda entera.
pub fn inside<'a>(path: &'a str, cwd: &str) -> &'a str {
    path.strip_prefix(cwd).and_then(|p| p.strip_prefix('/')).unwrap_or(path)
}

/// Sin mayúsculas ni acentos, para buscar.
pub fn plain(text: &str) -> String {
    let bare = |c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', c => c };
    text.trim().to_lowercase().chars().map(bare).collect()
}

/// Por dónde se pasó, para volver atrás y adelante.
#[derive(Debug, Clone, PartialEq)]
pub struct Trail<T> {
    steps: Vec<T>,
    at: usize,
}

impl<T: PartialEq + Clone> Trail<T> {
    pub fn new() -> Self {
        Trail { steps: vec![], at: 0 }
    }

    /// Ir a un lugar nuevo descarta lo que había adelante. Quedarse en el mismo no cuenta.
    pub fn visit(&mut self, step: T) {
        if self.steps.get(self.at) != Some(&step) {
            self.steps.truncate(self.at + 1);
            self.steps.push(step);
            self.at = self.steps.len() - 1;
        }
    }

    fn next(&self, forward: bool) -> Option<usize> {
        if forward { Some(self.at + 1).filter(|n| *n < self.steps.len()) } else { self.at.checked_sub(1) }
    }

    pub fn can(&self, forward: bool) -> bool {
        self.next(forward).is_some()
    }

    pub fn go(&mut self, forward: bool) -> Option<T> {
        self.at = self.next(forward)?;
        self.steps.get(self.at).cloned()
    }

    /// Un lugar que ya no existe.
    pub fn forget(&mut self, step: &T) {
        let before = self.steps[..self.at.min(self.steps.len())].iter().filter(|s| *s == step).count();
        self.steps.retain(|s| s != step);
        self.at = (self.at - before).min(self.steps.len().saturating_sub(1));
        for n in (1..self.steps.len()).rev() {
            if self.steps[n] == self.steps[n - 1] {
                self.steps.remove(n);
                self.at -= usize::from(self.at >= n);
            }
        }
    }
}

/// Las que terminaron desde la última vez y no están adelante.
pub fn finished(before: &[Status], now: &[Status], front: &str) -> Vec<String> {
    let still = |c: &str| now.iter().any(|s| s.chat == c && s.busy);
    before.iter().filter(|s| s.busy && !still(&s.chat) && s.chat != front).map(|s| s.chat.clone()).collect()
}

/// Cuál chat cerrar para no tener demasiados abiertos: el que hace más que no se mira.
pub fn oldest(seen: &HashMap<String, u64>, open: &[String], front: &str, max: usize) -> Option<String> {
    (open.len() > max).then(|| open.iter().filter(|p| *p != front).min_by_key(|p| seen.get(*p).copied().unwrap_or(0)).cloned()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kravn_protocol::ProviderId;

    fn saved(id: &str, archived: bool) -> ChatInfo {
        ChatInfo { id: id.into(), title: format!("Título {id}"), provider: ProviderId::Claude, model: "opus".into(), updated: 100, group: String::new(), archived }
    }

    fn live(chat: &str, busy: bool, waiting: bool) -> Status {
        Status { chat: chat.into(), cwd: "/a".into(), title: "nueva".into(), busy, waiting }
    }

    #[test]
    fn the_list_shows_what_each_conversation_is_doing() {
        let all = rows("/a", &[saved("1", false), saved("2", true), saved("3", true), saved("4", false)], &[live("1", true, true), live("3", true, false), live("9", true, false)], &["4".into()]);
        assert_eq!(all.iter().map(|r| (r.chat.as_str(), r.mark)).collect::<Vec<_>>(), [("9", Mark::Working), ("1", Mark::Waiting), ("3", Mark::Working), ("4", Mark::New)]);
        assert!(rows("/b", &[], &[live("9", true, false)], &[]).is_empty());
        assert_eq!((urgent(&all), urgent(&all[2..]), urgent(&all[2..3]), urgent(&[])), (Mark::Waiting, Mark::New, Mark::Working, Mark::None));
    }

    #[test]
    fn goes_back_and_forward() {
        let mut t = Trail::new();
        assert!(!t.can(false) && !t.can(true));
        [1, 2, 2, 3].into_iter().for_each(|n| t.visit(n));
        assert_eq!((t.go(false), t.go(false), t.go(false), t.go(true)), (Some(2), Some(1), None, Some(2)));
        t.visit(2);
        assert!(t.can(true), "quedarse no borra lo de adelante");
        t.visit(4);
        assert_eq!((t.can(true), t.go(false)), (false, Some(2)));
        let mut t = Trail::new();
        [1, 2, 1, 3].into_iter().for_each(|n| t.visit(n));
        t.forget(&2);
        assert_eq!((t.go(false), t.go(false)), (Some(1), None), "no quedan dos iguales seguidos");
        t.forget(&1);
        t.forget(&3);
        assert!(!t.can(false) && !t.can(true));
        assert_eq!(plain(" Árbol ÚNICO "), "arbol unico");
    }

    #[test]
    fn marks_what_ended_out_of_sight() {
        let before = [live("1", true, false), live("2", true, false), live("3", true, false)];
        assert_eq!(finished(&before, &[live("1", false, false), live("3", true, false)], "2"), ["1"]);
    }

    #[test]
    fn names_and_times_are_short() {
        assert_eq!((name("/u/m/app/"), place("/u/m/app", "/u/m"), place("/u/mm", "/u/m")), ("app".into(), "~/app".into(), "/u/mm".into()));
        assert_eq!((inside("/u/app/src/a.rs", "/u/app"), inside("/u/apple/a.rs", "/u/app")), ("src/a.rs", "/u/apple/a.rs"));
        assert_eq!([ago(100, 90), ago(1000, 100), ago(90_000, 0), ago(9000, 0)], ["ahora", "15 min", "1 d", "2 h"]);
        let seen = [("a".to_string(), 5), ("b".to_string(), 2)].into();
        let open = ["a".to_string(), "b".into(), "c".into()];
        assert_eq!(oldest(&seen, &open, "c", 2).as_deref(), Some("b"));
        assert_eq!(oldest(&seen, &open, "c", 3), None);
    }
}
