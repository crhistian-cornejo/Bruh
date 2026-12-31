//! Starting a web of the project because the user pressed its button: it is one more thing in the background, with its output and its
//! stop where the others have them, and the model of the conversation is told of it like of any other.
use super::*;
use crate::{sites::{self, Site}};
use std::net::{TcpStream, ToSocketAddrs};

/// How a web that was started goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Served { Starting, At(String), Ended }

/// The folder a conversation works in.
pub fn folder(chat: &Chat) -> Option<PathBuf> { chat.copy.as_ref().map(|c| c.path.clone()).or_else(|| chat.project.clone()).map(PathBuf::from) }

impl State {
    /// The one that serves it now, started from any conversation.
    pub fn serving(&self, root: &Path, site: &Site) -> Option<&jobs::Job> { self.jobs.iter().find(|j| j.working() && !j.stopping && j.runs(&site.command, root)) }
}
impl Desk {
    /// Starts it, or gives the one that already serves it: twice the same web would only take another port.
    pub fn serve(self: &Arc<Self>, chat: &str, root: &Path, site: &Site) -> Done<String> {
        if let Some(id) = self.read(|s| s.serving(root, site).map(|j| j.id.clone())) { return Ok(id); }
        let by = self.read(|s| s.chat(chat).map(|c| c.engine.client)).ok_or(t!("No se puede ejecutar esta tarea en la conversación actual."))?;
        self.run_job(chat, &site.name, &site.command, root, by, false, None)
    }
    /// Whether it can be opened yet. It knocks at its port, so it is not for the thread that draws.
    pub fn served(&self, id: &str) -> Served {
        let Some((working, said)) = self.read(|s| s.jobs.iter().find(|j| j.id == id).map(|j| (j.working(), j.output()))) else { return Served::Ended };
        // Some tools end at once because the same web is already served, and say where: that is where it is.
        match sites::address(&said) { Some(at) if answers(&at) => Served::At(at), _ if working => Served::Starting, _ => Served::Ended }
    }
}
fn answers(at: &str) -> bool {
    let place = at.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("");
    let place = if place.contains(':') { place.to_owned() } else { format!("{place}:{}", if at.starts_with("https") { 443 } else { 80 }) };
    place.to_socket_addrs().is_ok_and(|all| all.into_iter().any(|a| TcpStream::connect_timeout(&a, std::time::Duration::from_millis(400)).is_ok()))
}
