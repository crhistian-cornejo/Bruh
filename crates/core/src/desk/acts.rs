//! What the user asks of git with a button: one thing at a time, in the folder of a conversation or in the one about to begin, and
//! never under the feet of who is working in it.
use super::*;
use crate::git::{next::Act, words::Words};

impl Desk {
    /// Who is working in the same files as that folder, by its name: conversations, and agents called from one or in their own chat.
    /// It may be in another folder of the same checkout, which git moves as a whole.
    pub fn working_beside(&self, folder: &Path) -> Vec<String> {
        let all: Vec<(PathBuf, String)> = self.read(|s| {
            let talks = s.live.iter().map(|(id, l)| (l.folder.clone(), s.chat(id).map(|c| c.title.clone()).unwrap_or_default()));
            let agents = s.crew.live.iter().map(|(id, r)| (r.folder().to_owned(), s.crew.member(id).map(|m| m.profile.name.clone()).unwrap_or_default()));
            talks.chain(agents).filter(|(f, _)| !f.as_os_str().is_empty()).collect()
        });
        if all.is_empty() { return vec![]; }
        let real = |f: &Path| git::root(f).ok().map(|r| r.canonicalize().unwrap_or(r));
        let Some(root) = real(folder) else { return vec![] };
        let mut names: Vec<String> = all.into_iter().filter(|(f, _)| real(f).as_ref() == Some(&root)).map(|(_, n)| n).collect();
        names.sort();
        names.dedup();
        names
    }
    pub(super) fn idle(&self, folder: &Path) -> Done<()> {
        match self.working_beside(folder).as_slice() {
            [] => Ok(()),
            [one] if !one.is_empty() => Err(tf!("«{one}» todavía trabaja en esta carpeta. Espera a que termine o usa un worktree.", one = one)),
            _ => Err(t!("Todavía hay alguien trabajando en esta carpeta. Espera a que termine o usa un worktree.").into()),
        }
    }
    /// What was being done with git ended, well or not: the conversation says it no more, and its pull request is looked at again.
    pub fn shipping_over(self: &Arc<Self>, chat: &str) { self.edit(chat, |c| c.ship.busy.clear()); self.look(chat); self.hurry(chat); }
    /// The branch a conversation began from, where its pull request goes. Nothing when it is the main one, or the server does not have it.
    fn onto(&self, chat: &str, folder: &Path) -> String {
        let base = self.read(|s| s.chat(chat).filter(|c| c.copy.is_some()).map(|c| c.base.clone())).unwrap_or_default();
        let base = base.strip_prefix("origin/").unwrap_or(&base);
        let there = !base.is_empty() && base != git::branch(folder) && git::say(folder, &["rev-parse", "-q", "--verify", &format!("refs/remotes/origin/{base}")]).is_ok();
        if there { base.to_owned() } else { String::new() }
    }
    /// Does it, and says what was done. `words` are for what writes a commit or opens a pull request.
    pub fn act(&self, folder: &Path, chat: Option<&str>, act: Act, words: &Words, draft: bool) -> Done<String> {
        // What only sends does not touch the files.
        if !matches!(act, Act::Push | Act::Open) { self.idle(folder)?; }
        let ask = json!({"folder": folder});
        let many = |v: &Value| v["commits"].as_u64().unwrap_or(0);
        let some = |n: u64| if n == 1 { t!("1 commit").to_owned() } else { tf!("{n} commits", n = n) };
        let phase = |what: &str| if let Some(chat) = chat { self.shipping(chat, what) };
        match act {
            Act::Abort => { git::answer("abort", &ask)?; return Ok(t!("Lo cancelé. La carpeta está como antes.").into()); }
            Act::Pull => return git::answer("pull", &ask).map(|v| if many(&v) == 0 { t!("Ya tienes lo último.").into() } else { tf!("Bajé {}.", some(many(&v))) }),
            Act::Sync => {
                let down = many(&git::answer("sync", &ask)?);
                git::answer("push", &ask)?;
                return Ok(if down == 0 { t!("Subí tus commits.").into() } else { tf!("Bajé {} y subí los tuyos.", some(down)) });
            }
            Act::Update => return git::answer("update", &ask).map(|v| if many(&v) == 0 { t!("Ya tiene lo último de la rama principal.").into() } else { tf!("La rama ya tiene {} de la principal.", some(many(&v))) }),
            _ => {}
        }
        let options = self.read(|s| s.prefs.git.clone());
        let pull = matches!(act, Act::CommitPull | Act::Open);
        let state = git::answer("state", &ask)?;
        // From the main branch it goes up in another one: a pull request needs two.
        let onto = if pull && state["branch"] == state["trunk"] { words.title.clone() } else { String::new() };
        if act.commits() {
            phase(t!("Confirmando…"));
            git::answer("commit", &json!({"folder": folder, "message": options.commit(&words.message), "branch": onto}))?;
        } else if !onto.is_empty() { git::answer("branch", &json!({"folder": folder, "name": onto}))?; }
        if act == Act::Commit { return Ok(tf!("Commit: {title}", title = words.message.lines().next().unwrap_or_default())); }
        phase(t!("Subiendo…"));
        git::answer("push", &ask)?;
        if !pull { return Ok(t!("Subí tus commits.").into()); }
        phase(t!("Abriendo la pull request…"));
        let old = pull::answer("view", &ask)?;
        if old["state"] == "OPEN" { return Ok(tf!("Subí los cambios a la pull request #{n}.", n = old["number"])); }
        let new = pull::answer("create", &json!({"folder": folder, "title": words.title, "body": chat.map_or_else(|| words.body.clone(), |c| options.body(c, &words.body)), "draft": draft, "base": chat.map(|c| self.onto(c, folder)).unwrap_or_default()}))?;
        let said = tf!("Abrí la pull request #{n}.", n = new["number"]);
        if let Some(chat) = chat { self.edit(chat, |c| { c.ship.pull = new; c.ship.fix = options.fix; c.ship.tries = 0; c.ship.seen.clear(); }); }
        Ok(said)
    }
}
