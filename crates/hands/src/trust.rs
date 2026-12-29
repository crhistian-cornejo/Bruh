//! What the user allowed for good: apps where Bruh may use the mouse and keyboard, and commands.
//! Kept between launches, so the same question is never asked twice.
use crate::keep;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// How much he does without asking. The same three levels the coding agents have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Before each app, change and command.
    Ask,
    /// Only before deleting, sending, paying or uploading code.
    #[default]
    Auto,
    /// Never, except before paying.
    Full,
}
/// Something the user may allow for good. Goes in a question, and back to `Trust::keep` when the answer is «Siempre».
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    App(String),
    Command(String),
    /// Such as reading the clipboard.
    Flag(String),
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    access: Access,
    apps: Vec<String>,
    commands: Vec<String>,
    flags: Vec<String>,
}
pub struct Trust {
    file: Option<PathBuf>,
    kept: Mutex<Kept>,
}
impl Trust {
    pub fn new(file: Option<PathBuf>) -> Self {
        let mut kept: Kept = file.as_deref().map(keep::read).unwrap_or_default();
        // A broken file may have said that he has to ask: that is what is believed.
        if file.as_deref().is_some_and(|f| f.exists() && !keep::whole::<Kept>(f)) {
            kept.access = Access::Ask;
        }
        let kept = Mutex::new(kept);
        Self { file, kept }
    }
    fn change(&self, work: impl FnOnce(&mut Kept)) {
        let mut kept = self.kept.lock().unwrap();
        work(&mut kept);
        if let Some(file) = &self.file {
            keep::write(file, &*kept);
        }
    }
    pub fn access(&self) -> Access {
        self.kept.lock().unwrap().access
    }
    pub fn set_access(&self, access: Access) {
        self.change(|k| k.access = access);
    }
    /// He acts without asking, except for what is dangerous.
    pub fn autonomous(&self) -> bool {
        self.access() != Access::Ask
    }
    pub fn full(&self) -> bool {
        self.access() == Access::Full
    }
    pub fn app(&self, id: &str) -> bool {
        self.kept.lock().unwrap().apps.contains(&id.to_lowercase())
    }
    pub fn flag(&self, name: &str) -> bool {
        self.kept.lock().unwrap().flags.iter().any(|f| f == name)
    }
    /// `delicate`: what the core says of the command. A dangerous one is asked every time.
    pub fn command(&self, command: &str, delicate: bool) -> bool {
        lasting(command, delicate) && self.kept.lock().unwrap().commands.contains(&head(command))
    }
    /// Everything allowed for good, for the settings.
    pub fn all(&self) -> Vec<Keep> {
        let kept = self.kept.lock().unwrap().clone();
        kept.apps
            .into_iter()
            .map(Keep::App)
            .chain(kept.commands.into_iter().map(Keep::Command))
            .chain(kept.flags.into_iter().map(Keep::Flag))
            .collect()
    }
    pub fn keep(&self, what: &Keep) {
        self.change(|k| {
            let (list, value) = place(k, what);
            if !value.is_empty() && !list.contains(&value) {
                list.push(value);
                let over = list.len().saturating_sub(200);
                list.drain(..over);
            }
        });
    }
    pub fn forget(&self, what: &Keep) {
        self.change(|k| {
            let (list, value) = place(k, what);
            list.retain(|v| *v != value);
        });
    }
    pub fn clear(&self) {
        self.change(|k| *k = Kept { access: k.access, ..Kept::default() });
    }
}
fn place<'a>(kept: &'a mut Kept, what: &Keep) -> (&'a mut Vec<String>, String) {
    match what {
        Keep::App(id) => (&mut kept.apps, id.to_lowercase()),
        Keep::Command(command) => (&mut kept.commands, head(command)),
        Keep::Flag(name) => (&mut kept.flags, name.clone()),
    }
}
/// A command is remembered by its first words: "git commit", "npm run", "swift".
pub fn head(command: &str) -> String {
    const TOOLS: [&str; 19] = [
        "git",
        "npm",
        "pnpm",
        "yarn",
        "bun",
        "cargo",
        "swift",
        "go",
        "pip",
        "pip3",
        "brew",
        "docker",
        "make",
        "xcodebuild",
        "python",
        "python3",
        "node",
        "npx",
        "uv",
    ];
    let mut words = command.split_whitespace();
    match (words.next(), words.next()) {
        (Some(first), Some(second)) if TOOLS.contains(&first) && !second.starts_with('-') => format!("{first} {second}"),
        // `git -C folder push` is not «git»: said that short, one yes would be for all it can do. The ones kept so before stop counting.
        (Some("git"), Some(_)) => command.split_whitespace().collect::<Vec<_>>().join(" "),
        (Some(first), _) => first.to_owned(),
        _ => String::new(),
    }
}
/// Whether a yes for good means something. Several commands in one line are more than its first words say,
/// and an interpreter given its program on the spot may do anything.
pub fn lasting(command: &str, delicate: bool) -> bool {
    static RUNS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(python|node|ruby|perl|php|deno|bun|osascript|powershell|pwsh|cmd|wscript|cscript|mshta|rundll32)[\d.]*(\.exe)?$").unwrap()
    });
    if delicate || command.contains([';', '&', '|', '`', '$', '(', ')', '<', '>', '\n', '\r']) {
        return false;
    }
    let words: Vec<&str> = command.split_whitespace().collect();
    let Some(first) = words.first().and_then(|w| w.rsplit(['/', '\\']).next()) else { return false };
    // Before its order, git takes settings that run programs: `-c alias.x='!…'`, `--exec-path`.
    if first.trim_end_matches(".exe") == "git" && words.get(1).is_some_and(|w| w.starts_with('-')) {
        return false;
    }
    if ["env", "xargs", "eval", "exec", "command", "nohup", "time", "sh", "bash", "zsh", "awk"].contains(&first)
        || words.iter().any(|w| ["-exec", "-execdir", "-ok", "-okdir"].contains(w))
    {
        return false;
    }
    !RUNS.is_match(&first.to_lowercase()) || words.len() > 1 && !words[1].starts_with(['-', '/'])
}
/// What a dangerous command would do, in plain words, so the user knows what the yes means.
pub fn consequence(command: &str) -> String {
    static RULES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"(^|[\s;&|])(sudo|runas|doas)(\s|$)", if cfg!(windows) { mark!("Se ejecuta como administrador: puede cambiar cualquier cosa del PC.") } else { mark!("Se ejecuta como administrador: puede cambiar cualquier cosa del Mac.") }),
            (r"\bgh\s+(api|\w+\s+(create|delete|merge|close|comment|edit|review|transfer|archive|rename|upload))\b", mark!("Cambia algo en GitHub, donde otros lo verán.")),
            (
                r"(^|[\s;&|\\])(rm|unlink|shred|srm|del|erase|rd|rmdir)(\s|$)|-delete\b|\bRemove-Item\b|\brmtree\b|\bos\.(remove|unlink)\b|\b(rm|unlink)Sync\b",
                mark!("Borra archivos para siempre: no pasan por la Papelera."),
            ),
            (r"\bgit\s+(.*\s)?push\b", mark!("Sube tus cambios al repositorio remoto, donde otros los verán.")),
            (r"\bgit\s+(.*\s)?(reset\s+--hard|clean)\b", mark!("Descarta cambios sin guardar en git. No se pueden recuperar.")),
            (r"(^|[\s;&|])(mkfs\w*|dd|diskutil|format|diskpart)(\s|$)", mark!("Toca discos o particiones. Un error puede borrar un disco entero.")),
            (r"(^|[\s;&|])(shutdown|reboot|halt)(\s|$)|\b(Stop|Restart)-Computer\b", if cfg!(windows) { mark!("Apaga o reinicia el PC.") } else { mark!("Apaga o reinicia el Mac.") }),
            (r"(^|[\s;&|])(killall|pkill|taskkill)(\s|$)|\bStop-Process\b", mark!("Cierra apps a la fuerza. Lo no guardado se pierde.")),
            (r#"\b(curl|wget|http)\b.*(\s-(d|F|T)|--data|--form|--upload-file|-X\s*['"]?(POST|PUT|PATCH|DELETE))"#, mark!("Envía datos a internet.")),
            (r"\|\s*(\S*/)?(ba|z|da|k)?sh\b|<\(\s*curl|\$\(\s*(curl|wget)|\b(iex|Invoke-Expression)\b", mark!("Descarga y ejecuta un script de internet sin que lo leas antes.")),
            (r"(^|[\s;&|])(ssh|scp|sftp|rsync|nc|ncat|telnet)(\s|$)", mark!("Se conecta a otra máquina.")),
            (r"(^|[\s;&|])(launchctl|crontab|schtasks)(\s|$)|LaunchAgents|LaunchDaemons|\b(New-Service|Register-ScheduledTask)\b", mark!("Deja algo funcionando solo en segundo plano, también tras reiniciar.")),
            (
                r"\bdefaults\s+(delete|write)|(^|[\s;&|])(systemsetup|nvram|csrutil|spctl|profiles|tccutil|reg|bcdedit|netsh)(\s|$)|\bSet-(ItemProperty|ExecutionPolicy)\b",
                mark!("Cambia ajustes del sistema."),
            ),
            (r"\b(publish|unpublish)\b", mark!("Publica un paquete para todo el mundo.")),
            (r"\b(uninstall)\b", mark!("Desinstala software.")),
            (r"\.ssh\b|\.aws\b|\.gnupg\b|\.netrc\b|Keychains|\bCookies\b|(^|[\s;&|])(security|cmdkey|vaultcmd)(\s|$)", mark!("Toca claves, contraseñas o sesiones guardadas.")),
            (r"\.(zshrc|zprofile|bash_profile|bashrc)\b|/etc/", mark!("Cambia la configuración de la terminal o del sistema.")),
            (r"(^|[\s;&|])osascript(\s|$)", mark!("Controla otras apps con AppleScript.")),
            (r"(^|[\s;&|])(chown|icacls|takeown)(\s|$)", mark!("Cambia de dueño archivos.")),
        ]
        .map(|(rule, told)| (Regex::new(&format!("(?i){rule}")).expect("the rule is written here"), told))
        .into()
    });
    let found: Vec<&str> = RULES.iter().filter(|(rule, _)| rule.is_match(command)).map(|(_, told)| bruh_lang::tr(*told)).take(2).collect();
    let between = if bruh_lang::now() == bruh_lang::Lang::Zh { "" } else { " " };
    if found.is_empty() { t!("Es un comando delicado. Revisa qué hace antes de permitirlo.").into() } else { found.join(between) }
}
