//! `cargo run -p bruh_papers --example scholar -- "lo que se busca" [carpeta]`: who answers, what they give and how it is
//! cited; with a folder, the first free copy that hands over its PDF is kept there and read. `--free`, `--years 2020-2026`.
use bruh_papers::{pdf::Paper, scholar::*};
use std::{path::Path, time::Instant};
fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let only_free = args.iter().any(|a| a == "--free");
    args.retain(|a| a != "--free");
    let years = args.iter().position(|a| a == "--years").and_then(|at| {
        let span = args.drain(at..(at + 2).min(args.len())).nth(1)?;
        let (a, b) = span.split_once('-')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    });
    let mut args = args.into_iter();
    let (query, folder) = (args.next().expect("qué buscar"), args.next());
    let start = Instant::now();
    let found = match search(&query, 8, only_free, years) { Ok(f) => f, Err(why) => return println!("{why}") };
    println!("«{query}»: {} resultados en {} ms", found.works.len(), start.elapsed().as_millis());
    for a in &found.answered { println!("  {} respondió: {} en {} ms", a.source, a.count, a.ms); }
    for (source, why) in &found.failed { println!("  {source} falló: {why}"); }
    for (n, w) in found.works.iter().enumerate() {
        println!("{:2}. {}{} ({}) {:?} · {} · cit. {} · {}{}", n + 1, if w.retracted { "[RETRACTADO] " } else { "" }, w.title,
            w.year.map_or("s. f.".into(), |y| y.to_string()), w.kind, w.authors.iter().take(3).map(|a| a.family.as_str()).collect::<Vec<_>>().join(", "),
            w.cited.map_or("?".into(), |c| c.to_string()), w.sources.join("+"), w.free.as_ref().map_or(String::new(), |f| format!("\n      gratis: {} {} {}", f.url, f.version, f.licence)));
    }
    let Some(folder) = folder else { return };
    let mut kept = None;
    for work in found.works.iter().filter(|w| w.free.is_some()) {
        let start = Instant::now();
        match download(work, Path::new(&folder)) {
            Ok(path) => {
                match Paper::open(&path) {
                    Ok(paper) => println!("\nDescargado en {} ms: {}\n  {} páginas, {} letras en la primera", start.elapsed().as_millis(), path.display(), paper.len(), paper.words(0).text.chars().count()),
                    Err(why) => println!("\nDescargado pero no se abre: {} ({why})", path.display()),
                }
                kept = Some(work);
                break;
            }
            Err(why) => println!("\n{}: {why}", work.title),
        }
    }
    let Some(work) = kept.or(found.works.first()) else { return };
    for style in Style::ALL {
        println!("\n== {} ==\n{}\n   en el texto: {}", style.name(), reference(work, style, bruh_lang::Lang::Es), in_text(work, style, Some("5"), bruh_lang::Lang::Es));
    }
}
