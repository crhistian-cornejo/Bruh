//! What the terminal asks (`door::chat`): who there is, a word to one of them and what it answered. It speaks as the user, so it is off
//! until they turn it on in Settings; and it gives no permissions: those are answered in the window.
use super::*;
use crate::{crew::talk_of, door::Pass};

/// The only things its pass is good for.
pub(crate) const TOOLS: &[&str] = &["talks", "say", "heard", "duties"];
/// The file of that pass, always the same one: the terminal looks for it there.
pub(crate) const FILE: &str = "terminal.json";
/// As many conversations as fit in a look.
const RECENT: usize = 12;

impl State {
    /// An agent by its name, or a group or a conversation by its title or the start of it. Gives its place and how it is called.
    fn place_of(&self, name: &str) -> Done<(String, String)> {
        let name = name.trim().trim_start_matches('@');
        if name.is_empty() { return Err(t!("Di con quién.").into()); }
        if let Some(m) = self.crew.named(name) { return Ok((format!("{ASKS}{}", m.profile.id), m.profile.name.clone())); }
        let low = name.to_lowercase();
        let all: Vec<&Chat> = self.chats.iter().filter(|c| c.aside.is_none() && !c.title.is_empty() && (c.band.is_some() || !c.items.is_empty())).collect();
        let found = |is: &dyn Fn(&Chat) -> bool| { let some: Vec<&&Chat> = all.iter().filter(|c| is(c)).collect(); match &some[..] { [] => None, [one] => Some(Ok((one.id.clone(), one.title.clone()))), _ => Some(Err(tf!("Hay varias que se llaman así: {names}", names = some.iter().take(5).map(|c| format!("«{}»", c.title)).collect::<Vec<_>>().join(", ")))) } };
        found(&|c| c.id == name).or_else(|| found(&|c| c.title.to_lowercase() == low)).or_else(|| found(&|c| c.title.to_lowercase().starts_with(&low))).unwrap_or_else(|| Err(tf!("No hay nadie que se llame «{name}».", name = name)))
    }
    /// What stands still there until the user answers in the window.
    fn asked_there(&self, list: &str) -> Vec<String> {
        self.approvals.iter().filter(|a| a.chat == list || a.chat.strip_prefix(ASKS).and_then(talk_of) == Some(list)).map(|a| a.title.clone()).collect()
    }
}
impl Desk {
    /// Lets the terminal speak with the agents, or no more.
    pub fn set_terminal(&self, on: bool) -> Done<()> { self.prefer(|p| p.terminal = on); self.open_console() }
    /// Leaves the pass where the terminal looks for it, or takes it away.
    pub(super) fn open_console(&self) -> Done<()> {
        let pass = if self.read(|s| s.prefs.terminal) { self.door.lock().unwrap().as_ref().map(|d| d.pass_at(self.home.join(FILE))).transpose()? } else { None };
        // The old one goes first: it takes its file with it, which is the same one.
        let old: Option<Pass> = self.console.lock().unwrap().take();
        if let (Some(old), Some(_)) = (&old, &pass) { old.leave_file(); }
        drop(old);
        *self.console.lock().unwrap() = pass;
        Ok(())
    }
    pub(super) fn console_tool(self: &Arc<Self>, tool: &str, input: &Value) -> Done<String> {
        if !self.read(|s| s.prefs.terminal) { return Err(t!("Hablar desde la terminal está apagado en Ajustes.").into()); }
        if tool == "talks" {
            return Ok(self.read(|s| {
                let row = |kind: &str, list: &str, name: &str| json!({"kind": kind, "name": name, "busy": s.occupied(list), "asks": !s.asked_there(list).is_empty(), "pending": s.pace.left(list).len()});
                let agents = s.crew.members.iter().map(|m| row("agent", &format!("{ASKS}{}", m.profile.id), &m.profile.name));
                let mut talks: Vec<&Chat> = s.talks().filter(|c| c.band.is_none() && !c.title.is_empty() && c.automation.is_none()).collect();
                talks.sort_by(|a, b| b.updated.total_cmp(&a.updated));
                let groups = s.bands().into_iter().map(|c| row("group", &c.id, &c.title));
                json!(agents.chain(groups).chain(talks.into_iter().take(RECENT).map(|c| row("thread", &c.id, &c.title))).collect::<Vec<_>>()).to_string()
            }));
        }
        let (list, name) = self.read(|s| s.place_of(text(input, "to")))?;
        match tool {
            "duties" => Ok(self.read(|s| s.pace.left(&list).iter().map(|d| format!("- {}", d.title)).collect::<Vec<_>>().join("\n"))),
            "say" => {
                let words = text(input, "text").trim();
                if words.is_empty() { return Err(t!("El mensaje está vacío.").into()); }
                let after = self.read(|s| s.said_there(&list).last().map(|i| i.id.clone()).unwrap_or_default());
                match list.strip_prefix(ASKS) {
                    Some(agent) => self.agent_say(agent, words, vec![], None),
                    None => {
                        let (team, ground) = self.read(|s| (s.addressed(Some(&list), words), s.ground(&list)));
                        if team.is_empty() { self.send(&list, words) } else { self.assign(&list, words, &team, vec![], ground) }
                    }
                }
                Ok(json!({"to": list, "name": name, "after": after}).to_string())
            }
            _ => Ok(self.read(|s| {
                let all = s.said_there(&list);
                let from = all.iter().position(|i| i.id == text(input, "after")).map_or(0, |at| at + 1);
                let said: Vec<Value> = all[from..].iter().filter(|i| !i.mine && !i.text.is_empty()).map(|i| json!({"id": i.id, "who": if i.agent.is_empty() { &name } else { &i.agent }, "text": i.text, "failed": i.failed})).collect();
                json!({"busy": s.occupied(&list), "asks": s.asked_there(&list), "said": said}).to_string()
            })),
        }
    }
}
