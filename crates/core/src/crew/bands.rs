//! Groups of agents. A group is a conversation as any other, with a list of who is in it: it is kept, searched, archived and seen on
//! the phone as the rest, and each agent has in it its own place (`Seat`), as when it is called with «@».
use super::{Member, talk_of};
use crate::{Done, desk::{Desk, New, State}, model::{Band, Chat, now}};
use std::sync::Arc;

/// With one alone, its own chat is the group.
pub const LEAST: usize = 2;

impl State {
    /// The groups, the one that moved last before the rest.
    pub fn bands(&self) -> Vec<&Chat> {
        let mut all: Vec<&Chat> = self.chats.iter().filter(|c| c.band.is_some() && c.aside.is_none()).collect();
        all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
        all
    }
    /// Who is in a group, in its order. Nobody when it is not one.
    pub fn band(&self, chat: &str) -> Vec<&Member> {
        self.chat(chat).and_then(|c| c.band.as_ref()).map_or_else(Vec::new, |b| b.members.iter().filter_map(|id| self.crew.member(id)).collect())
    }
    /// Which agents a message is for: the ones it names and, when it names nobody in a group, its lead or all of them. In any other
    /// conversation, naming nobody is speaking to its own model.
    pub fn addressed(&self, chat: Option<&str>, words: &str) -> Vec<String> {
        let ids = |all: Vec<&Member>| all.into_iter().map(|m| m.profile.id.clone()).collect::<Vec<_>>();
        let named = ids(self.crew.mentioned(words));
        if !named.is_empty() { return named; }
        let Some(chat) = chat else { return named };
        let all = ids(self.band(chat));
        match self.chat(chat).and_then(|c| c.band.as_ref()).and_then(|b| b.lead.clone()).filter(|l| all.contains(l)) { Some(lead) => vec![lead], None => all }
    }
    /// What an agent is told of the group it is asked in; `others` is how many more got the same message.
    pub(crate) fn band_told(&self, chat: &str, agent: &str, others: usize) -> Option<String> {
        let c = self.chat(chat)?;
        let band = c.band.as_ref()?;
        let trade = |m: &&Member| match m.profile.role.split(['.', '\n']).next().map(str::trim).filter(|r| !r.is_empty()) {
            Some(role) => format!("- @{}: {}", m.profile.name, role.chars().take(120).collect::<String>()),
            None => format!("- @{}", m.profile.name),
        };
        let rest: Vec<String> = self.band(chat).into_iter().filter(|m| m.profile.id != agent).map(|m| trade(&m)).collect();
        if rest.is_empty() { return None; }
        let how = if others > 0 {
            "El mensaje les llega también a otros del grupo y todos contestan a la vez. Responde corto, solo desde lo que sabes hacer, y no repitas lo que diría otro. Si no te toca nada, dilo en una línea."
        } else if band.lead.as_deref() == Some(agent) {
            "Contestas tú por el grupo. Si algo le toca más a otro, pídeselo y junta lo que te diga en una sola respuesta."
        } else { "Te lo piden a ti." };
        Some(format!("Estás en el grupo «{}» con:\n{}\n{how}", c.title, rest.join("\n")))
    }
}

impl Desk {
    /// Makes a group, or changes the one of `chat`. Gives its conversation.
    pub fn put_band(self: &Arc<Self>, chat: Option<&str>, name: &str, mut band: Band) -> Done<String> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() { return Err(t!("Ponle un nombre al grupo.").into()); }
        self.read(|s| { let mut seen = std::collections::HashSet::new(); band.members.retain(|id| s.crew.member(id).is_some() && seen.insert(id.clone())); });
        if band.members.len() < LEAST { return Err(t!("Elige al menos dos agentes.").into()); }
        if band.lead.as_ref().is_some_and(|l| !band.members.contains(l)) { band.lead = None; }
        let id = match chat.filter(|id| self.read(|s| s.chat(id).is_some())) { Some(id) => id.to_owned(), None => self.start(New { title: name.clone(), ..New::default() }) };
        self.edit(&id, |c| { (c.title, c.named, c.band) = (name, true, Some(band)); if c.items.is_empty() { c.updated = now(); } });
        Ok(id)
    }
    /// An agent that is no more leaves its groups. What it said in them stays, and so does a group with nobody: its messages go to the
    /// model of the conversation until others are put in it.
    pub(super) fn leave_bands(&self, agent: &str) {
        let all: Vec<String> = self.read(|s| s.chats.iter().filter(|c| c.band.as_ref().is_some_and(|b| b.members.iter().any(|m| m == agent))).map(|c| c.id.clone()).collect());
        for id in all {
            self.edit(&id, |c| if let Some(b) = &mut c.band { b.members.retain(|m| m != agent); if b.lead.as_deref() == Some(agent) { b.lead = None; } });
        }
    }
    /// The agents at work in a group now, in the order of the group.
    pub fn band_busy(&self, chat: &str) -> Vec<String> {
        self.read(|s| s.band(chat).into_iter().filter(|m| s.crew.live.keys().any(|who| super::owner(who) == m.profile.id && talk_of(who) == Some(chat))).map(|m| m.profile.id.clone()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{crew::Profile, model::Item};
    fn desk() -> (std::path::PathBuf, Arc<Desk>) {
        let home = std::env::temp_dir().join(format!("bruh-grupos-{}", crate::model::id()));
        let desk = Desk::open(home.clone(), Default::default());
        for (id, role) in [("ana", "Revisa el código. Con calma."), ("leo", "Escribe textos"), ("mia", "")] { desk.put_agent(Profile { id: id.into(), name: id.into(), role: role.into(), ..Profile::default() }).unwrap(); }
        (home, desk)
    }
    fn of(all: &[&str]) -> Band { Band { members: all.iter().map(|m| m.to_string()).collect(), ..Band::default() } }
    #[test]
    fn a_message_goes_to_who_it_names_and_else_to_the_group() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "  Equipo   web ", of(&["ana", "leo", "ana", "nadie"])).unwrap();
        let to = |words: &str| desk.read(|s| s.addressed(Some(&id), words));
        assert_eq!(desk.read(|s| s.chat(&id).unwrap().title.clone()), "Equipo web");
        assert_eq!(to("¿qué tal?"), ["ana", "leo"]);
        // Also one that is not of the group.
        assert_eq!(to("@mia mira esto"), ["mia"]);
        desk.put_band(Some(&id), "Equipo web", Band { lead: Some("leo".into()), ..of(&["ana", "leo"]) }).unwrap();
        assert_eq!(to("¿qué tal?"), ["leo"]);
        assert_eq!(to("@ana ¿qué tal?"), ["ana"]);
        // Elsewhere nobody answers for a message that names nobody.
        let other = desk.start(New::default());
        assert!(desk.read(|s| s.addressed(Some(&other), "hola").is_empty() && s.addressed(None, "hola").is_empty()));
        assert!(desk.put_band(None, "", of(&["ana", "leo"])).is_err() && desk.put_band(None, "Sola", of(&["ana"])).is_err());
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn a_group_is_kept_with_nothing_said_in_it_and_loses_who_is_gone() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "Textos", Band { emblem: "compass".into(), lead: Some("leo".into()), ..of(&["leo", "mia"]) }).unwrap();
        desk.save();
        let again = crate::store::chats(&home);
        assert_eq!(again.iter().find(|c| c.id == id).and_then(|c| c.band.clone()).unwrap().emblem, "compass");
        desk.remove_agent("leo");
        assert_eq!(desk.read(|s| s.chat(&id).unwrap().band.clone()).unwrap(), Band { emblem: "compass".into(), ..of(&["mia"]) });
        // Never put away for being quiet, as no agent is.
        desk.edit(&id, |c| c.items.push(Item::mine("hola")));
        assert!(!desk.read(|s| s.can_auto_archive(&id)));
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn who_answers_knows_who_else_is_there() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "Equipo", Band { lead: Some("leo".into()), ..of(&["ana", "leo"]) }).unwrap();
        let told = desk.read(|s| s.band_told(&id, "leo", 0)).unwrap();
        assert!(told.contains("«Equipo»") && told.contains("- @ana: Revisa el código\n") && !told.contains("@leo") && told.contains("por el grupo"), "{told}");
        assert!(desk.read(|s| s.band_told(&id, "ana", 1)).unwrap().contains("a la vez"));
        let other = desk.start(New::default());
        assert!(desk.read(|s| s.band_told(&other, "ana", 1)).is_none());
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn a_conversation_of_before_is_no_group() {
        let c: Chat = serde_json::from_str(r#"{"id":"a","title":"x","group":"g"}"#).unwrap();
        assert!(c.band.is_none() && !serde_json::to_string(&c).unwrap().contains("band"));
    }
}
