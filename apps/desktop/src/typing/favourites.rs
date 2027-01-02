//! The models the user keeps at hand, each with its effort: a group of its own at the head of the picker, and the button that puts there
//! the one that is chosen.
use super::catalog::{self, ModelOption};
use crate::room::Room;
use bruh_core::model::{Client, Engine};

/// Where they are kept, in the order they were added.
pub const KEY: &str = "favouriteModels";

pub fn all(room: &Room) -> Vec<Engine> { room.body.prefs.get(KEY).unwrap_or_default() }
/// With the effort it really answers with, and only what the picker can name.
fn plain(room: &Room, e: &Engine) -> Option<Engine> {
    if e.model.is_empty() { return None; }
    let m = catalog::offered(&room.parts.clients.lists, &room.parts.clients.missing).into_iter().find(|(c, m)| catalog::chosen(e, *c, m, &room.parts.clients.lists))?;
    Some(Engine::new(e.client, &m.1.id, &catalog::effort(e)))
}
pub fn has(room: &Room, e: &Engine) -> bool { plain(room, e).is_some_and(|e| all(room).contains(&e)) }
/// Whether this one can be kept: who lets Bruh choose has nothing to keep.
pub fn may(room: &Room, e: &Engine) -> bool { plain(room, e).is_some() }
pub fn flip(room: &Room, e: &Engine) { if let Some(e) = plain(room, e) { room.body.prefs.set(KEY, turned(all(room), e)); } }
fn turned(mut all: Vec<Engine>, e: Engine) -> Vec<Engine> {
    match all.iter().position(|x| *x == e) { Some(at) => { all.remove(at); } None => all.push(e) }
    all
}
/// As rows of the picker. One whose client is no longer there waits for it without being seen.
pub fn rows(room: &Room) -> Vec<(Client, ModelOption, Option<String>)> {
    let offered = catalog::offered(&room.parts.clients.lists, &room.parts.clients.missing);
    all(room).into_iter().filter_map(|e| { let (client, model) = offered.iter().find(|(c, m)| *c == e.client && m.id == e.model)?; Some((*client, model.clone(), Some(e.effort))) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_model_is_kept_once_for_each_effort() {
        let (high, low) = (Engine::new(Client::Claude, "opus", "high"), Engine::new(Client::Claude, "opus", "low"));
        let both = turned(turned(vec![], high.clone()), low.clone());
        assert_eq!(both, [high.clone(), low.clone()]);
        assert_eq!(turned(both, high), [low]);
    }
}
