//! More than one account of the same client: the one of home and the one of work. Claude and ChatGPT keep all they know of a
//! session in a folder, and let who starts them say which: each account is one of those folders, and nothing of its keys goes
//! through Bruh. The one the user already had is the usual folder, and is not touched.
use crate::{Done, model::Client};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}, process::Command, sync::RwLock};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account { pub client: Client, pub id: String, pub name: String,
    /// It is the one that answers now. With none, the usual one.
    pub on: bool }

/// The variable each client reads its folder from. The others have only one account.
pub fn variable(client: Client) -> Option<&'static str> { match client { Client::Claude => Some("CLAUDE_CONFIG_DIR"), Client::Codex => Some("CODEX_HOME"), _ => None } }
/// What is of the user and not of the account: it is the same in all of them.
fn shared(client: Client) -> &'static [&'static str] {
    match client { Client::Claude => &["CLAUDE.md", "skills", "agents", "commands", "plugins", "settings.json"], Client::Codex => &["AGENTS.md", "config.toml", "skills", "prompts", "rules"], _ => &[] }
}

/// Where the account that answers now is, for all that starts a client, wherever it is.
static NOW: RwLock<BTreeMap<&'static str, PathBuf>> = RwLock::new(BTreeMap::new());
pub(crate) fn choose(client: Client, folder: Option<PathBuf>) {
    let Some(name) = variable(client) else { return };
    let mut now = NOW.write().unwrap_or_else(|e| e.into_inner());
    match folder { Some(at) => { now.insert(name, at); } None => { now.remove(name); } }
}
/// The folder of the account that answers now, when it is not the usual one.
pub fn folder(client: Client) -> Option<PathBuf> { NOW.read().unwrap_or_else(|e| e.into_inner()).get(variable(client)?).cloned() }
/// Every program of Bruh goes by here (`process::order`): the ones of a client start with their account.
pub(crate) fn dress(program: &Path, order: &mut Command) {
    let stem = program.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
    if let Some(client) = [Client::Claude, Client::Codex].into_iter().find(|c| c.program() == stem) { wear(client, order); }
}
pub fn wear(client: Client, order: &mut Command) { if let (Some(name), Some(at)) = (variable(client), folder(client)) { order.env(name, at); } }

pub(crate) fn place(home: &Path, account: &Account) -> PathBuf { home.join("cuentas").join(format!("{}-{}", account.client.command(), account.id)) }
/// Makes the folder of a new one, that only the user can read, with what is his in it.
pub(crate) fn make(home: &Path, account: &Account) -> Done<()> {
    let at = place(home, account);
    std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        let usual = variable(account.client).and_then(std::env::var_os).map(PathBuf::from).unwrap_or_else(|| crate::process::home().join(if account.client == Client::Codex { ".codex" } else { ".claude" }));
        for one in shared(account.client) { let (from, to) = (usual.join(one), at.join(one)); if from.exists() && to.symlink_metadata().is_err() { let _ = symlink(from, to); } }
    }
    #[cfg(not(unix))]
    let _ = shared(account.client);
    Ok(())
}
