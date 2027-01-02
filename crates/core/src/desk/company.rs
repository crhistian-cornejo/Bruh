//! Two conversations that change the same folder step on each other. Before one begins where another is already at it, the user is told
//! and chooses: a worktree of its own, that goes away by itself once it is merged, or the same folder all the same.
use super::*;

const APART: &str = "apart";

impl Desk {
    /// Who is changing that folder now, leaving out the ones the user already said may share it with this chat.
    fn company(&self, chat: &str, folder: &Path) -> Option<(String, String)> {
        self.read(|s| {
            let allowed = |who: &str| s.beside.contains(&(chat.to_owned(), who.to_owned()));
            let other = s.live.iter().filter(|(id, l)| *id != chat && l.edits && l.folder == folder && !allowed(id)).min_by(|a, b| a.1.started.total_cmp(&b.1.started));
            if let Some((id, _)) = other { return Some((id.clone(), s.chat(id).map(|c| c.title.clone()).unwrap_or_default())); }
            s.crew.live.iter().filter(|(id, r)| r.writes_in(folder) && !allowed(id)).find_map(|(id, _)| Some((id.clone(), s.crew.member(id)?.profile.name.clone())))
        })
    }
    /// Before a turn finds its place. What nobody is in front of, and what already has a place of its own, is not asked.
    pub(super) fn elbow_room(self: &Arc<Self>, chat: &Chat, asked: &str, wish: &str) -> Chat {
        let same = || chat.clone();
        let Some(project) = chat.project.as_ref().filter(|_| chat.copy.is_none() && !chat.apart && !chat.access.looks()) else { return same() };
        if chat.automation.is_some() || chat.aside.is_some() || chat.born.is_some() || chat.band.is_some() { return same(); }
        if !chat.items.last().is_some_and(|i| i.mine && !i.auto && i.source.is_none()) || self.read(|s| s.only_look.contains(&chat.id)) { return same(); }
        let folder = Path::new(project);
        let before = self.edited.lock().unwrap().contains(folder);
        if !intent::edits(wish, before) && self.named_skills(&chat.id, asked).is_empty() { return same(); }
        let Some((who, title)) = self.company(&chat.id, folder) else { return same() };
        if !worktree::answer("can", &json!({"folder": project})).is_ok_and(|v| v == true) { return same(); }

        let (branch, name) = (git::branch(folder), folder.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let (apart, here) = (t!("Crear un worktree"), t!("Seguir en la misma carpeta"));
        let about = if branch.is_empty() { t!("Trabajo aparte, sin pisarnos. Al fusionarlo se borra solo.").to_owned() } else { tf!("Trabajo aparte desde {branch}, sin pisarnos. Al fusionarlo se borra solo.", branch = branch) };
        let question = Question { id: APART.into(), text: tf!("«{title}» está cambiando {name} ahora mismo. ¿Dónde trabajo yo?", title = title, name = name), many: false,
            options: vec![(apart.into(), about), (here.into(), t!("Los cambios de las dos quedan mezclados.").into())] };
        let card = Approval { id: format!("company-{}", id()), chat: chat.id.clone(), title: t!("Hay otra conversación en esta carpeta").into(), questions: vec![question], ..Approval::default() };
        self.leave_when_free(&card.id, &chat.id, folder);
        let chosen = match self.ask(card) { Answer::Chosen(all) => all.into_iter().find(|(id, _)| id == APART).and_then(|(_, a)| a.into_iter().next()), _ => None };
        match chosen {
            // From what is committed: what the other has half done is not its to take.
            Some(one) if one == apart => self.edit(&chat.id, |c| (c.apart, c.base) = (true, "HEAD".into())),
            Some(_) => { self.change(|s| { s.beside.insert((chat.id.clone(), who.clone())); s.beside.insert((who, chat.id.clone())); }); }
            None => {}
        }
        self.read(|s| s.chat(&chat.id).cloned()).unwrap_or_else(same)
    }
    /// The other ended while the card waited: there is nothing to choose any more, and this one goes on in the folder.
    fn leave_when_free(self: &Arc<Self>, card: &str, chat: &str, folder: &Path) {
        let (desk, card, chat, folder) = (Arc::downgrade(self), card.to_owned(), chat.to_owned(), folder.to_owned());
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(500));
            let Some(desk) = desk.upgrade() else { return };
            if !desk.read(|s| s.approvals.iter().any(|a| a.id == card)) { return; }
            if desk.company(&chat, &folder).is_none() { desk.change(|s| s.approvals.retain(|a| a.id != card)); return; }
        });
    }
}
