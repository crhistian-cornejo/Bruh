//! The hands and the eyes of a model on an emulated Android, through `adb`. Everything waits, so never on the main thread.
use super::{Kit, Live, order, typed};
use bruh_core::{android::Door, phone::{self, Act, Screen}};
use std::{process::Stdio, time::Duration};

fn shell(kit: &Kit, serial: &str, line: &str) -> Result<String, String> {
    let out = order(&kit.adb, kit).args(["-s", serial, "exec-out", line]).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() { Ok(said) } else { Err(format!("{said}{}", String::from_utf8_lossy(&out.stderr)).trim().to_owned()) }
}
/// What is on the screen. While something moves without rest Android does not say it: then only the size is known.
pub fn look(kit: &Kit, serial: &str) -> Result<Screen, String> {
    // It waits for the screen to rest, which on a phone that has just started may never come.
    for most in [9, 6] {
        let xml = shell(kit, serial, &format!("timeout {most} uiautomator dump /dev/tty")).unwrap_or_default();
        let nodes = phone::android(&xml);
        if let Some(root) = nodes.first() { let size = (root.frame[0] + root.frame[2], root.frame[1] + root.frame[3]); return Ok(Screen::new(size, nodes)); }
    }
    let said = shell(kit, serial, "wm size")?;
    let size = said.lines().last().and_then(|l| l.rsplit(' ').next()).and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.trim().parse().ok()?))).unwrap_or((1080.0, 2400.0));
    Ok(Screen { size, nodes: vec![] })
}
pub fn act(kit: &Kit, door: &Door, act: &Act) -> Result<(), String> {
    let run = |line: String| shell(kit, &door.serial, &line).map(|_| ());
    match act {
        Act::Look => Ok(()),
        Act::Tap { x, y, long: false } => run(format!("input tap {x:.0} {y:.0}")),
        Act::Tap { x, y, .. } => run(format!("input swipe {x:.0} {y:.0} {x:.0} {y:.0} 900")),
        Act::Swipe { from, to } => run(format!("input swipe {:.0} {:.0} {:.0} {:.0} 380", from.0, from.1, to.0, to.1)),
        Act::Type { at, text, enter } => {
            if let Some((x, y)) = at { run(format!("input tap {x:.0} {y:.0}"))?; std::thread::sleep(Duration::from_millis(500)); }
            if text.chars().all(|c| (' '..='~').contains(&c)) { if !text.is_empty() { run(format!("input text {}", typed(text)))?; } } else {
                // Only the letters of an American keyboard can be typed: the rest goes by the clipboard, through the channel of the screen.
                let live = Live::open(door, (160, 320), |_| {});
                live.clip(text);
                std::thread::sleep(Duration::from_millis(400));
                run("input keyevent 279".into())?;
            }
            if *enter { run("input keyevent 66".into())?; }
            Ok(())
        }
        Act::Button(name) => match name.as_str() {
            "rotate" => { let out = order(&kit.adb, kit).args(["-s", &door.serial, "emu", "rotate"]).stdin(Stdio::null()).output().map_err(|e| e.to_string())?; if out.status.success() { Ok(()) } else { Err("No pude girarlo.".into()) } }
            other => run(format!("input keyevent {}", match other { "home" => 3, "back" => 4, "lock" => 26, "recents" => 187, _ => return Err("Ese botón no existe: home, back, recents, lock o rotate.".into()) })),
        },
    }
}
