use chrono::{DateTime, Local};

use crate::{Done, daily::{Desk, Event, Person}};

pub struct Real;
fn only<T>(what: &str) -> Done<T> { Err(tf!("{what} solo está en el Mac.", what = what)) }

/// Windows has no calendar, notes nor contacts that an app outside its store can ask.
impl Desk for Real {
    fn events(&self, _: DateTime<Local>, _: DateTime<Local>) -> Done<Vec<Event>> { only(t!("Leer el calendario")) }
    fn add_event(&self, _: &str, _: DateTime<Local>, _: f64) -> Done<()> { only(t!("Apuntar en el calendario")) }
    fn add_reminder(&self, _: &str, _: Option<DateTime<Local>>) -> Done<()> { only(t!("Guardar recordatorios")) }
    fn add_note(&self, _: &str, _: &str) -> Done<()> { only(t!("Guardar en Notas")) }
    fn shortcuts(&self) -> Vec<String> { vec![] }
    fn run_shortcut(&self, _: &str) -> Done<String> { only(t!("Usar Atajos")) }
    fn people(&self, _: &str) -> Done<Vec<(Person, bool)>> { only(t!("Buscar en los contactos")) }
    fn message(&self, _: &str, _: &str) -> Done<bool> { only(t!("Enviar por Mensajes")) }
    fn play_library(&self, _: &str) -> Option<String> { None }
}
/// Windows has no way to open an address behind: it comes to the front, and who sends puts back the window that was there.
pub fn open_behind(address: &str) -> bool { crate::music::Players::visit(&super::players::Real, address) }
/// It is never closed nor hidden here: the user may have had it anywhere.
pub fn in_sight() -> bool { true }
pub fn put_away() {}
