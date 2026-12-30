//! What a design is taken away as: a project of React with Tailwind that runs as it is, a picture, or a document.
use super::{*, shot::{self, Take}};
use crate::room::Room;
use bruh_core::board::{Piece, design, store as boards};
use serde_json::json;
use std::{collections::BTreeMap, path::{Path, PathBuf}};

/// The address where the pictures of the canvas are inside the project.
const MEDIA: &str = "media";

/// The name of a project as npm takes it.
fn slug(name: &str) -> String {
    let id = design::identifier(name);
    let mut out = String::new();
    for (i, c) in id.chars().enumerate() { if c.is_ascii_uppercase() && i > 0 && !out.ends_with('-') { out.push('-'); } out.push(c.to_ascii_lowercase()); }
    out
}
/// What every project has around its pages.
fn around(name: &str) -> [(&'static str, String); 5] {
    [("package.json", format!("{{\n  \"name\": \"{}\",\n  \"private\": true,\n  \"version\": \"0.1.0\",\n  \"type\": \"module\",\n  \"scripts\": {{\n    \"dev\": \"vite\",\n    \"build\": \"tsc --noEmit && vite build\",\n    \"preview\": \"vite preview\"\n  }},\n  \"dependencies\": {{\n    \"react\": \"^19.3.0\",\n    \"react-dom\": \"^19.3.0\"\n  }},\n  \"devDependencies\": {{\n    \"@tailwindcss/vite\": \"^4.3.0\",\n    \"@types/react\": \"^19.3.0\",\n    \"@types/react-dom\": \"^19.3.0\",\n    \"@vitejs/plugin-react\": \"^6.4.0\",\n    \"tailwindcss\": \"^4.3.0\",\n    \"typescript\": \"^5.9.0\",\n    \"vite\": \"^8.4.0\"\n  }}\n}}\n", slug(name))),
        ("vite.config.ts", "import { defineConfig } from 'vite'\nimport react from '@vitejs/plugin-react'\nimport tailwindcss from '@tailwindcss/vite'\n\nexport default defineConfig({ plugins: [react(), tailwindcss()] })\n".into()),
        ("tsconfig.json", "{\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"lib\": [\"ES2022\", \"DOM\", \"DOM.Iterable\"],\n    \"module\": \"ESNext\",\n    \"moduleResolution\": \"bundler\",\n    \"jsx\": \"react-jsx\",\n    \"strict\": true,\n    \"noEmit\": true,\n    \"skipLibCheck\": true,\n    \"types\": [\"vite/client\"]\n  },\n  \"include\": [\"src\"]\n}\n".into()),
        (".gitignore", "node_modules\ndist\n".into()),
        ("README.md", format!("# {name}\n\n```bash\nnpm install\nnpm run dev\n```\n"))]
}
/// Writes the project in a folder of its own, with the pictures it uses. It never writes over what is there.
fn write(home: &Path, name: &str, files: BTreeMap<String, String>, to: &Path) -> Result<(), String> {
    if to.exists() { return Err(t!("Ya hay algo con ese nombre").into()); }
    let said = |e: std::io::Error| e.to_string();
    let found = regex::Regex::new(&format!(r"{}://media/[A-Za-z0-9./-]+", boards::SCHEME)).unwrap();
    let put = |path: &str, text: &str| -> Result<(), String> {
        // The names come from the design: none of them leaves the folder.
        if path.starts_with('/') || path.split('/').any(|p| p == "..") { return Err(path.into()); }
        let file = to.join(path);
        std::fs::create_dir_all(file.parent().unwrap_or(to)).and_then(|_| std::fs::write(file, text)).map_err(said)
    };
    for (path, text) in around(name) { put(path, &text)?; }
    for (path, text) in &files {
        let mut page = text.clone();
        for address in found.find_iter(text).map(|m| m.as_str()) {
            let Some(file) = boards::find(home, address).filter(|f| f.is_file()) else { continue };
            let Some(own) = file.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            let folder = to.join("public").join(MEDIA);
            std::fs::create_dir_all(&folder).map_err(said)?;
            if !folder.join(&own).exists() { std::fs::copy(&file, folder.join(&own)).map_err(said)?; }
            page = page.replace(address, &format!("/{MEDIA}/{own}"));
        }
        put(path, &page)?;
    }
    Ok(())
}

fn of(room: &Room, id: &str) -> Option<Piece> { room.parts.canvas.studio.as_ref()?.board.piece(id).filter(|p| !p.html.is_empty()).cloned() }
/// Where it was left. A picture of the app opens nothing on the screen of who takes it.
fn show(to: &Path, cx: &App) { if !cfg!(feature = "puppet") { cx.reveal_path(to) } }
fn notice(room: &mut Room, words: String, cx: &mut Context<Room>) { if let Some(s) = &mut room.parts.canvas.studio { s.notice = words; } cx.notify(); }
/// Asks where, starting in the downloads.
fn ask(name: String, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, PathBuf, &mut Context<Room>) + 'static) {
    let chosen = cx.prompt_for_new_path(&bruh_core::process::home().join("Downloads"), Some(&name));
    cx.spawn(async move |this, cx| { if let Ok(Ok(Some(path))) = chosen.await { let _ = this.update(cx, |room, cx| then(room, path, cx)); } }).detach();
}

/// The project in that folder. The page that looks at the designs is what turns the source into its files.
pub fn react_to(room: &mut Room, id: &str, to: PathBuf, cx: &mut Context<Room>) {
    let Some(piece) = of(room, id) else { return };
    let home = room.desk.home.clone();
    shot::call(room, format!("project({},{})", json!(piece.html), json!(piece.name)), cx, move |room, text, cx| {
        let Ok(files) = serde_json::from_str::<BTreeMap<String, String>>(&text) else { return notice(room, t!("No se pudo crear el proyecto").into(), cx) };
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn({ let to = to.clone(); async move { write(&home, &piece.name, files, &to) } }).await;
            let _ = this.update(cx, |room, cx| match done { Ok(()) => show(&to, cx), Err(why) => notice(room, tf!("No se pudo guardar: {why}", why = why), cx) });
        }).detach();
    });
}
pub fn react(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(piece) = of(room, id) else { return };
    let id = id.to_owned();
    ask(slug(&piece.name), cx, move |room, path, cx| react_to(room, &id, path, cx));
}
/// The whole design at its own width, twice as fine as it is on a plain screen, or as a document of one page.
pub fn still_to(room: &mut Room, id: &str, take: Take, to: PathBuf, cx: &mut Context<Room>) {
    let Some(piece) = of(room, id) else { return };
    let said = shot::look(room, piece.html, piece.w, take);
    cx.notify();
    cx.spawn(async move |this, cx| {
        let done = match said.await {
            Ok(Some(data)) => cx.background_executor().spawn({ let to = to.clone(); async move { std::fs::write(to, data).map_err(|e| e.to_string()) } }).await,
            _ => Err(t!("la foto no salió").into()),
        };
        let _ = this.update(cx, |room, cx| match done { Ok(()) => show(&to, cx), Err(why) => notice(room, tf!("No se pudo guardar: {why}", why = why), cx) });
    }).detach();
}
pub fn still(room: &mut Room, id: &str, take: Take, cx: &mut Context<Room>) {
    let Some(piece) = of(room, id) else { return };
    let id = id.to_owned();
    ask(format!("{}.{}", piece.name.replace(['/', '\\', ':'], "-"), if take == Take::Pdf { "pdf" } else { "png" }), cx, move |room, path, cx| still_to(room, &id, take, path, cx));
}

#[cfg(test)]
mod tests {
    use super::{boards, write};
    use std::collections::BTreeMap;
    #[test]
    fn a_project_is_written_whole_and_never_over_another() {
        let id = bruh_core::model::id();
        let home = std::env::temp_dir().join(format!("bruh-carry-{id}"));
        let folder = boards::folder(&home, &id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("foto.png"), b"png").unwrap();
        let address = boards::address("foto.png", &id);
        let files = BTreeMap::from([("src/App.tsx".to_owned(), format!("<img src=\"{address}\" />"))]);
        let to = home.join("salida");
        write(&home, "Café del Río", files.clone(), &to).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("src/App.tsx")).unwrap(), "<img src=\"/media/foto.png\" />");
        assert_eq!(std::fs::read(to.join("public/media/foto.png")).unwrap(), b"png");
        let package: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(to.join("package.json")).unwrap()).unwrap();
        assert_eq!(package["name"], "cafe-del-rio");
        assert!(write(&home, "Otro", files, &to).is_err());
        assert!(write(&home, "Malo", BTreeMap::from([("../fuera.txt".to_owned(), String::new())]), &home.join("otra")).is_err());
        assert!(!home.join("fuera.txt").exists());
        let _ = std::fs::remove_dir_all(home);
    }
}
