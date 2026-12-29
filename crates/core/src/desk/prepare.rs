//! What a copy of a project needs before anybody works in it: its packages and the script that leaves it ready. A copy brings the
//! code and nothing else, so without this its tests do not even begin.
//!
//! The words the user wrote in Ajustes are his. A script that comes in the repository is of whoever wrote the repository: it only
//! runs when he says so, and he is asked again each time it changes.
use super::*;
use crate::{builds, hand::Hand, process};

/// Where a project keeps its own script.
pub const SCRIPT: &str = if cfg!(windows) { ".bruh/preparar.cmd" } else { ".bruh/preparar.sh" };
/// Seconds. Installing the packages of a big project takes long.
const LONG: u64 = 1_200;
/// What of a failure is told to the model.
const TOLD: usize = 2_500;

impl Desk {
    /// The command the user wrote for the copies of that project.
    pub fn setup_of(&self, project: &str) -> String { self.read(|s| s.prefs.setup.get(project).cloned()).unwrap_or_default() }
    pub fn set_setup(&self, project: &str, command: &str) {
        let command = command.trim().to_owned();
        self.prefer(|p| if command.is_empty() { p.setup.remove(project); } else { p.setup.insert(project.into(), command); });
    }

    /// Leaves a new copy ready. It gives back what went wrong, for the model to repair it: the copy serves just the same.
    pub(crate) fn prepare(&self, chat: &str, project: &Path, copy: &Path, hand: &Hand, freely: bool) -> Option<String> {
        builds::stock(project, copy);
        let own = self.setup_of(&project.to_string_lossy());
        let command = if own.is_empty() { self.script(chat, project, copy, freely)? } else { own };
        let env = [("BRUH_PROJECT_ROOT", project.to_string_lossy()), ("BRUH_WORKTREE_PATH", copy.to_string_lossy())];
        let shared = builds::shared(true);
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_ref())).chain(shared.iter().map(|(k, v)| (*k, v.as_str()))).collect();
        // Asked for after the card: nobody holds a turn while the user reads.
        let _turn = builds::turn(&|| hand.stopped())?;
        let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else if cfg!(target_os = "macos") { ("/bin/zsh", "-c") } else { ("/bin/sh", "-c") };
        let why = match process::watched(shell, &[flag, &command], copy, LONG, None, &env, &|| hand.stopped()) {
            Ok(ran) if ran.ok => return None,
            Ok(ran) => format!("código {}\n{}", ran.code, process::tail(format!("{}\n{}", String::from_utf8_lossy(&ran.out), ran.err).trim(), TOLD)),
            Err(why) => why,
        };
        if hand.stopped() { return None; }
        Some(format!("La copia se preparó con `{command}` y falló: {why}\nArréglalo si te hace falta para comprobar tu trabajo, y cuéntaselo al usuario."))
    }
    /// The script of the repository, if the user lets it run. It is read from the project and not from the copy: the same text he sees.
    fn script(&self, chat: &str, project: &Path, copy: &Path, freely: bool) -> Option<String> {
        // Never through a link, that could lead out of the project.
        let text = std::fs::symlink_metadata(copy.join(SCRIPT)).ok().filter(|m| m.is_file() && m.len() < 40_000).and_then(|_| std::fs::read_to_string(copy.join(SCRIPT)).ok())?;
        let key = project.to_string_lossy().into_owned();
        if !freely && self.read(|s| s.prefs.scripts.get(&key) != Some(&text)) {
            let known = self.read(|s| s.prefs.scripts.contains_key(&key));
            let item = Approval {
                chat: chat.into(), title: t!("¿Preparo la copia con el script del proyecto?").into(),
                reason: if known { t!("El script cambió desde la última vez que lo permitiste.") } else { t!("Viene en el repositorio. Vuelvo a preguntar si cambia.") }.into(),
                detail: format!("{SCRIPT}\n\n{text}"), delicate: true, ..Approval::default()
            };
            if !matches!(self.ask(item), Answer::Allow | Answer::Always) { return None; }
            // It may have been changed while he read it.
            if std::fs::read_to_string(copy.join(SCRIPT)).ok().as_deref() != Some(text.as_str()) { return None; }
            self.prefer(|p| { p.scripts.insert(key, text); });
        }
        Some(if cfg!(windows) { SCRIPT.replace('/', "\\") } else { format!("sh {SCRIPT}") })
    }
}
