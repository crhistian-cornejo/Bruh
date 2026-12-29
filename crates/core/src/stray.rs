//! A phone that an agent opens by itself, with a window on the desktop instead of in the panel of Bruh: how its command is known.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stray { Android, Iphone }

/// What every model is told, together with the tool that does it.
pub const RULE: &str = "Regla de Bruh: el emulador de Android y el simulador de iPhone se ven siempre en el panel de Bruh. Para encender uno usa phone_open; nunca lances «emulator» ni abras Simulator.app ni Android Studio para eso. Cada conversación y cada agente tiene el suyo. Instala y abre la app con adb o «xcrun simctl», y compruébala tú: phone_look la enseña con sus referencias, y phone_tap, phone_type, phone_swipe y phone_button la usan.";

/// Whether what the user asks for is about a phone, so that a session from before the rule learns it.
pub fn about(asked: &str) -> bool {
    asked.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ["simulad", "simulat", "emulad", "emulat", "android", "iphone", "ipad"].iter().any(|s| w.starts_with(s)) || matches!(w, "ios" | "avd" | "apk"))
}
/// Whether a command turns on a phone with a window of its own.
pub fn opens(command: &str) -> Option<Stray> {
    command.split(['\n', ';', '&', '|', '(', ')']).find_map(|part| {
        let words: Vec<&str> = part.split_whitespace().map(|w| w.trim_matches(['"', '\'', '`'])).collect();
        let name = |w: &str| w.rsplit(['/', '\\']).next().unwrap_or(w).trim_end_matches(".exe").to_owned();
        if let Some(at) = words.iter().position(|w| name(w) == "emulator") {
            let rest = &words[at + 1..];
            if rest.iter().any(|w| *w == "-avd" || w.starts_with('@')) && !rest.contains(&"-no-window") { return Some(Stray::Android); }
        }
        let at = words.iter().position(|w| name(w) == "open")?;
        words[at + 1..].iter().any(|w| name(w.trim_end_matches('/')).trim_end_matches(".app") == "Simulator" || *w == "com.apple.iphonesimulator").then_some(Stray::Iphone)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_commands_that_open_a_window_are_known() {
        for c in ["emulator -avd Pixel_10", "nohup $ANDROID_HOME/emulator/emulator -avd Pixel_10 -no-snapshot > /tmp/e.log 2>&1 &", "cd x && \"/opt/sdk/emulator/emulator\" @Pixel_10 &", r"C:\Sdk\emulator\emulator.exe -avd Pixel_10"] { assert_eq!(opens(c), Some(Stray::Android), "{c}"); }
        for c in ["open -a Simulator", "xcrun simctl boot X; open -a \"Simulator\"", "open /Applications/Xcode.app/Contents/Developer/Applications/Simulator.app", "open -b com.apple.iphonesimulator"] { assert_eq!(opens(c), Some(Stray::Iphone), "{c}"); }
        for c in ["emulator -list-avds", "emulator -avd Pixel_10 -no-window", "adb -s emulator-5554 install app.apk", "xcrun simctl boot X", "open README.md", "grep -rn Simulator .", "ls emulator"] { assert_eq!(opens(c), None, "{c}"); }
    }
    #[test]
    fn what_is_asked_about_a_phone_is_known() {
        for a in ["Abre el simulador", "mejora la app de iOS", "prueba en Android", "el emulador"] { assert!(about(a), "{a}"); }
        for a in ["revisa los usuarios", "haz los cambios", "servicios"] { assert!(!about(a), "{a}"); }
    }
}
