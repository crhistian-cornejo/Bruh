//! Commands that are asked even when the rest run freely: the ones that delete, send, install something permanent, ask for a
//! password or touch keys. It is a seat belt, not a wall. The rules are Bruh's, with the ones of Windows added.
use regex::RegexSet;
use std::sync::LazyLock;

static RULES: LazyLock<RegexSet> = LazyLock::new(|| {
    RegexSet::new([
        r#"(?i)(^|[\s;&|(`'"/\\])(sudo|su|doas|rm|unlink|trash|shred|srm|mkfs\w*|dd|diskutil|shutdown|reboot|halt|csrutil|spctl|nvram|crontab|launchctl|security|osascript|ssh|scp|sftp|rsync|nc|ncat|telnet|eval|killall|pkill|truncate|dscl|passwd|systemsetup|profiles|tccutil|chown)(\s|$)"#,
        r#"(?i)-delete\b|\bgit\s+(.*\s)?(push|clean|reset\s+--hard)|\b(publish|unpublish|uninstall)\b|\bdefaults\s+(delete|write|import)"#,
        r#"(?i)\|\s*(\S*/)?(ba|z|da|k)?sh\b|<\(\s*curl|\b(ba|z|da|k)?sh\s+-\w*c\b|\$\(\s*(curl|wget)"#,
        r#"(?i)\b(curl|wget|http)\b.*(\s-(d|F|T)|--data|--form|--upload-file|--post|-X\s*['"]?(POST|PUT|PATCH|DELETE)|--request)"#,
        r#"(?i)\.ssh\b|\.aws\b|\.gnupg\b|\.netrc\b|Keychains|\.claude\b|\.codex\b|LaunchAgents|LaunchDaemons|\.(zshrc|zprofile|bash_profile|bashrc)\b|/etc/|\bCookies\b"#,
        r#"(?i)\brmtree\b|\bos\.(remove|unlink|rmdir|system)\b|\b(rm|rmdir|unlink)Sync\b|\.unlink\("#,
        r#"\bcurl\b.*\s-[a-zA-Z]*[dFT]"#,
        r#"(?i)\bgh\s+(api|\w+\s+(create|delete|merge|close|comment|edit|review|transfer|archive|rename|upload))\b"#,
        r#"(?i)(^|[\s;&|(])(del|erase|rd|rmdir|reg|schtasks|sc|net|netsh|runas|takeown|icacls|bcdedit|vssadmin|cipher|diskpart)(\.exe)?(\s|$)"#,
        // "format" alone is also what tidies code: here it is the one of a disk.
        r#"(?i)(^|[\s;&|(])format(\.com)?\s+[a-z]:"#,
        r#"(?i)\b(Remove-Item|Clear-Content|Set-ExecutionPolicy|Invoke-Expression|iex|Start-Process|Stop-Process|New-Service|Register-ScheduledTask|Set-ItemProperty|Invoke-WebRequest|Invoke-RestMethod|Credential)\b"#,
    ])
    .expect("the rules are written here")
});
pub fn delicate(command: &str) -> bool { RULES.is_match(command) }

/// What a delicate command does, in a sentence or two (`Trust.consequence`).
static CONSEQUENCES: std::sync::LazyLock<Vec<(regex::Regex, &str)>> = std::sync::LazyLock::new(|| [
    (r#"(^|[\s;&|])sudo(\s|$)"#, mark!("Se ejecuta como administrador: puede cambiar cualquier cosa del Mac.")),
    (r#"\bgh\s+(api|\w+\s+(create|delete|merge|close|comment|edit|review|transfer|archive|rename|upload))\b"#, mark!("Cambia algo en GitHub, donde otros lo verán.")),
    (r#"(^|[\s;&|\\])(rm|unlink|shred|srm)(\s|$)|-delete\b|\brmtree\b|\bos\.(remove|unlink)\b|\b(rm|unlink)Sync\b"#, mark!("Borra archivos para siempre: no pasan por la Papelera.")),
    (r#"\bgit\s+(.*\s)?push\b"#, mark!("Sube tus cambios al repositorio remoto, donde otros los verán.")),
    (r#"\bgit\s+(.*\s)?(reset\s+--hard|clean)\b"#, mark!("Descarta cambios sin guardar en git. No se pueden recuperar.")),
    (r#"(^|[\s;&|])(mkfs\w*|dd|diskutil)(\s|$)"#, mark!("Toca discos o particiones. Un error puede borrar un disco entero.")),
    (r#"(^|[\s;&|])(shutdown|reboot|halt)(\s|$)"#, mark!("Apaga o reinicia el Mac.")),
    (r#"(^|[\s;&|])(killall|pkill)(\s|$)"#, mark!("Cierra apps a la fuerza. Lo no guardado se pierde.")),
    (r#"\b(curl|wget|http)\b.*(\s-(d|F|T)|--data|--form|--upload-file|-X\s*['"]?(POST|PUT|PATCH|DELETE))"#, mark!("Envía datos a internet.")),
    (r#"\|\s*(\S*/)?(ba|z|da|k)?sh\b|<\(\s*curl|\$\(\s*(curl|wget)"#, mark!("Descarga y ejecuta un script de internet sin que lo leas antes.")),
    (r#"(^|[\s;&|])(ssh|scp|sftp|rsync|nc|ncat|telnet)(\s|$)"#, mark!("Se conecta a otra máquina.")),
    (r#"(^|[\s;&|])(launchctl|crontab)(\s|$)|LaunchAgents|LaunchDaemons"#, mark!("Deja algo funcionando solo en segundo plano, también tras reiniciar.")),
    (r#"\bdefaults\s+(delete|write)|(^|[\s;&|])(systemsetup|nvram|csrutil|spctl|profiles|tccutil)(\s|$)"#, mark!("Cambia ajustes del sistema.")),
    (r#"\b(publish|unpublish)\b"#, mark!("Publica un paquete para todo el mundo.")),
    (r#"\b(uninstall)\b"#, mark!("Desinstala software.")),
    (r#"\.ssh\b|\.aws\b|\.gnupg\b|\.netrc\b|Keychains|\bCookies\b|(^|[\s;&|])security(\s|$)"#, mark!("Toca claves, contraseñas o sesiones guardadas.")),
    (r#"\.(zshrc|zprofile|bash_profile|bashrc)\b|/etc/"#, mark!("Cambia la configuración de la terminal o del sistema.")),
    (r#"(^|[\s;&|])osascript(\s|$)"#, mark!("Controla otras apps con AppleScript.")),
    (r#"(^|[\s;&|])chown(\s|$)"#, mark!("Cambia de dueño archivos.")),
].into_iter().map(|(rule, said)| (regex::Regex::new(&format!("(?i){rule}")).expect("rule"), said)).collect());
pub fn consequence(command: &str) -> String {
    let mut found: Vec<&str> = vec![];
    for (rule, said) in CONSEQUENCES.iter() { if rule.is_match(command) && !found.contains(said) { found.push(said); } }
    if found.is_empty() { return t!("Es un comando delicado. Revisa qué hace antes de permitirlo.").into(); }
    // Chinese puts no space between sentences.
    let between = if bruh_lang::now() == bruh_lang::Lang::Zh { "" } else { " " };
    found.into_iter().take(2).map(bruh_lang::tr).collect::<Vec<_>>().join(between)
}

#[cfg(test)]
mod tests {
    use super::{consequence, delicate};
    #[test]
    fn tells_them_apart() {
        for bad in ["rm -rf build", "git push origin main", "curl -sF a=@b x.com", "echo x | sh", "gh pr merge 3", "Remove-Item -Recurse .", "del /s a.txt", "format d: /q", "diskpart", "cat ~/.ssh/id_rsa", "cd a && sudo ls"] { assert!(delicate(bad), "{bad}"); }
        for good in ["cargo test", "npm run build", "ls -la", "git status", "gh pr view", "swift format .", "cat notas/format.md"] { assert!(!delicate(good), "{good}"); }
    }
    #[test]
    fn a_delicate_one_says_what_it_does() {
        assert_eq!(consequence("sudo rm -rf x"), "Se ejecuta como administrador: puede cambiar cualquier cosa del Mac. Borra archivos para siempre: no pasan por la Papelera.");
        assert_eq!(consequence("ls"), "Es un comando delicado. Revisa qué hace antes de permitirlo.");
    }
}
