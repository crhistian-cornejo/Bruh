//! What Bruh never looks at, what never leaves the computer, and what is always asked.
use crate::sight::fold;
use regex::Regex;
use std::sync::LazyLock;

macro_rules! rule {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("the rule is written here"));
    };
}
/// Passwords, the permissions of the system and the screen that asks for them.
const SECRETS: [&str; 34] = [
    "com.1password.1password",
    "com.agilebits.onepassword7",
    "com.bitwarden.desktop",
    "org.keepassxc.keepassxc",
    "com.apple.keychainaccess",
    "com.apple.passwords",
    "com.lastpass.lastpass",
    "com.dashlane.dashlanephonefinal",
    "com.apple.systempreferences",
    "com.apple.securityagent",
    "com.apple.loginwindow",
    // Windows.
    "1password.exe",
    "bitwarden.exe",
    "keepassxc.exe",
    "keepass.exe",
    "lastpass.exe",
    "dashlane.exe",
    "protonpass.exe",
    "nordpass.exe",
    "credentialuibroker.exe",
    "credwiz.exe",
    "consent.exe",
    "logonui.exe",
    "lockapp.exe",
    "winlogon.exe",
    "systemsettings.exe",
    "systemsettingsadminflows.exe",
    "useraccountcontrolsettings.exe",
    "control.exe",
    "sechealthui.exe",
    "securityhealthsystray.exe",
    "regedit.exe",
    "mmc.exe",
    "certmgr.exe",
];
const PERSONAL: [&str; 34] = [
    "com.apple.mobilesms",
    "com.apple.mail",
    "net.whatsapp.whatsapp",
    "ru.keepcoder.telegram",
    "org.telegram.desktop",
    "org.whispersystems.signal-desktop",
    "com.microsoft.outlook",
    "com.readdle.smartemail-mac",
    "com.apple.notes",
    "com.apple.photos",
    "com.apple.facetime",
    "com.tinyspeck.slackmacgap",
    "com.hnc.discord",
    "com.microsoft.teams2",
    // Windows.
    "outlook.exe",
    "olk.exe",
    "hxoutlook.exe",
    "hxmail.exe",
    "thunderbird.exe",
    "whatsapp.exe",
    "whatsapp.root.exe",
    "telegram.exe",
    "signal.exe",
    "slack.exe",
    "discord.exe",
    "teams.exe",
    "ms-teams.exe",
    "phoneexperiencehost.exe",
    "messenger.exe",
    "skype.exe",
    "zoom.exe",
    "microsoft.notes.exe",
    "photos.exe",
    "microsoft.photos.exe",
];
/// Of the personal ones, those where Return is only a new line.
const QUIET: [&str; 5] = ["com.apple.notes", "com.apple.photos", "microsoft.notes.exe", "photos.exe", "microsoft.photos.exe"];
const COMMANDS: [&str; 35] = [
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "dev.warp.warp-stable",
    "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "io.alacritty",
    "com.github.wez.wezterm",
    "com.apple.scripteditor2",
    "com.apple.automator",
    "com.apple.shortcuts",
    // Windows.
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "powershell_ise.exe",
    "windowsterminal.exe",
    "wt.exe",
    "openconsole.exe",
    "conhost.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "wezterm.exe",
    "warp.exe",
    "kitty.exe",
    "putty.exe",
    "mintty.exe",
    "bash.exe",
    "git-bash.exe",
    "wsl.exe",
    "ubuntu.exe",
    "wscript.exe",
    "cscript.exe",
    "tabby.exe",
    "hyper.exe",
    "conemu64.exe",
];
rule!(
    TITLES,
    r"\b(incognito|inprivate|privad[oa]|private|contrasenas?|passwords?|iniciar sesion|log ?in|sign ?in|banco|banca|bank|bcp|bbva|interbank|scotiabank|paypal|tarjetas?|checkout|pago|nomina|historia clinica|gmail|outlook|whatsapp|telegram)\b"
);
rule!(
    HEAVY,
    r"\b(envi\w*|send|submit|publi\w+|post|tweet\w*|elimin\w*|borra\w*|delete|remove|quitar|vaci\w*|empty|erase|compra\w*|buy|purchase|paga\w*|pay|pedido|order|checkout|transfer\w*|confirm\w*|acept\w*|accept|agree|autoriz\w*|authori[sz]e|permiti\w*|permitir|allow|grant|instala\w*|install|desinstala\w*|uninstall|suscrib\w*|subscribe|cerrar sesion|log ?out|sign ?out|reset|restablec\w*|restaura\w*|formatea\w*|compartir|share|llamar|call|reembols\w*|refund|merge|deploy|firmar|sign)\b"
);
rule!(MONEY, r"\b(compra\w*|buy|purchase|paga\w*|pay|pago|pedido|order|checkout|transfer\w*|suscri\w*|subscribe|donar|donate|reservar|book)\b");
rule!(TALK, r"\b(mensaje|message|respon\w*|reply|coment\w*|comment\w*)");
rule!(ADDRESS, r"\b(direccion(es)?|address|url|omnibox)\b");
rule!(KEYS, r"\b(?:sk|pk|ghp|gho|xox[abp]|AKIA|AIza)[-_A-Za-z0-9]{12,}|\b(?:\d[ -]?){13,19}\b");

/// Bruh himself: the one of today and this one.
pub fn own(id: &str) -> bool {
    let id = id.to_lowercase();
    id == "pe.corx.bruh"
        || id.starts_with("pe.corx.bruh.")
        || id.starts_with("pe.corx.bruh-")
        || ["bruh.exe", "bruh-native.exe", "bruh-native"].contains(&id.as_str())
}
/// Apps where Bruh never presses nor writes, whoever asks: passwords, permissions of the computer and Bruh himself.
pub fn untouchable(id: &str) -> bool {
    SECRETS.contains(&id.to_lowercase().as_str()) || own(id)
}
/// Apps that run whatever is written in them.
pub fn commands(id: &str) -> bool {
    COMMANDS.contains(&id.to_lowercase().as_str())
}
/// Words of a button whose effect cannot be taken back or leaves the computer.
pub fn weighty(label: &str) -> bool {
    HEAVY.is_match(&fold(label))
}
/// Money does not come back, so it is asked with any access.
pub fn pays(label: &str) -> bool {
    MONEY.is_match(&fold(label))
}
/// Whether Return may send, buy or accept something there: a message, a form of a page, a command or a field nobody describes.
/// In a note, a document or an address bar it is only a key.
pub fn sends(id: &str, field: Option<&str>, browser: bool) -> bool {
    let Some(field) = field else { return true };
    if commands(id) || weighty(field) {
        return true;
    }
    let (id, words) = (id.to_lowercase(), fold(field));
    if TALK.is_match(&words) {
        return true;
    }
    if PERSONAL.contains(&id.as_str()) {
        return !QUIET.contains(&id.as_str());
    }
    browser && !ADDRESS.is_match(&words)
}
/// Whether that window may be looked at. `leaving`: what is seen goes out by itself, without the user having asked for it.
pub fn allows(id: &str, title: &str, leaving: bool) -> bool {
    !untouchable(id) && !TITLES.is_match(&fold(title)) && (!leaving || !PERSONAL.contains(&id.to_lowercase().as_str()))
}
/// Text that looks like a key or a card number stays out of the request.
pub fn clean(text: &str) -> String {
    KEYS.replace_all(text, "•••").into_owned()
}
