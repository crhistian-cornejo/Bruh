//! When a copy rests. What a conversation compiled weighs a hundred times its code, and is only of use while it works: once it
//! has been still for a while it goes, and the code and the branch stay to be reviewed. The copy itself goes when its work is in
//! the project (`ship::merged`, `copies::bring`).
use super::*;
use crate::builds;

/// Seconds. Enough to read the answer and ask for one more thing without compiling again.
const STILL: f64 = 600.0;
/// Whoever takes something from a copy and whoever begins to work in it go one after the other.
static DOOR: Mutex<()> = Mutex::new(());

impl State {
    /// Nobody works there, nor is about to.
    fn still(&self, root: &str, time: f64) -> bool {
        let uses = |c: &&Chat| c.copy.iter().chain(&c.left).any(|k| k.root == root);
        !self.jobs_in(Path::new(root)) && self.chats.iter().filter(uses).all(|c| !self.live.contains_key(&c.id) && !self.queue.contains_key(&c.id) && time - c.updated >= STILL)
    }
    /// What that conversation gave the user, or told him where it is.
    fn handed(&self, root: &str) -> Vec<String> {
        let here = |c: &&Chat| c.copy.iter().chain(&c.left).any(|k| k.root == root);
        self.chats.iter().filter(here).flat_map(given).collect()
    }
}
/// The files of its answers, and every path that is written in them.
fn given(c: &Chat) -> Vec<String> {
    let said = |i: &Item| i.text.split(|ch: char| ch.is_whitespace() || "`()<>«»\"'".contains(ch)).filter(|w| w.contains('/')).map(|w| w.trim_start_matches("file://").trim_end_matches(['.', ',', ':', ';']).to_owned()).collect::<Vec<_>>();
    let roots: Vec<&str> = c.copy.iter().chain(&c.left).map(|k| k.path.as_str()).collect();
    // One told from the folder of the project is as good as a whole one.
    c.items.iter().filter(|i| !i.mine).flat_map(|i| i.files.iter().cloned().chain(said(i)))
        .flat_map(|p| if Path::new(&p).is_absolute() { vec![p] } else { roots.iter().map(|r| Path::new(r).join(&p).to_string_lossy().into_owned()).collect() }).collect()
}

impl Desk {
    /// Looks now and then for the copies that have been still, and leaves them light. Erasing takes long, so it goes apart.
    pub(super) fn rest(self: &Arc<Self>, time: f64) {
        builds::mend();
        let still: Vec<String> = self.read(|s| {
            let all: HashSet<&String> = s.chats.iter().flat_map(|c| c.copy.iter().chain(&c.left)).filter(|k| !k.borrowed).map(|k| &k.root).collect();
            all.into_iter().filter(|r| s.still(r, time)).cloned().collect()
        });
        let still: Vec<PathBuf> = still.into_iter().map(PathBuf::from).filter(|r| r.is_dir() && !builds::light(r)).collect();
        if still.is_empty() { return; }
        let desk = self.clone();
        std::thread::spawn(move || for root in still {
            let taken = {
                let _door = DOOR.lock().unwrap_or_else(|e| e.into_inner());
                let name = root.to_string_lossy();
                // It may have begun meanwhile.
                let Some(handed) = desk.read(|s| s.still(&name, time).then(|| s.handed(&name))) else { continue };
                !builds::light(&root) && builds::lighten(&root, &handed)
            };
            if taken { builds::sweep(&root); }
        });
    }
    /// The copies of the helpers whose work did not get into the project. With the turn over nobody follows them, so they do not wait.
    pub(super) fn rest_helpers(&self, chat: &str, roots: Vec<PathBuf>) {
        let roots: Vec<PathBuf> = roots.into_iter().filter(|r| r.is_dir()).collect();
        if roots.is_empty() { return; }
        let handed = self.read(|s| s.chat(chat).map(given).unwrap_or_default());
        std::thread::spawn(move || for root in roots { if builds::lighten(&root, &handed) { builds::sweep(&root); } });
    }
    /// A conversation goes on in its copy: if it was resting, it has again what the project has compiled.
    pub(super) fn rouse(&self, chat: &str, copy: &Copy) {
        // With the door closed only for a moment: the conversation is at work by now, so nobody takes anything from it after this.
        drop(DOOR.lock().unwrap_or_else(|e| e.into_inner()));
        let root = Path::new(&copy.root);
        if !builds::light(root) { return; }
        let turn = self.read(|s| s.live.get(chat).map(|l| l.turn.clone())).unwrap_or_default();
        self.during(chat, &turn, |l| l.phase = t!("Preparando la copia…").into());
        builds::wake(&crate::git::root(Path::new(&copy.project)).unwrap_or_else(|_| copy.project.clone().into()), root);
        self.during(chat, &turn, |l| l.phase.clear());
    }
}
