//! `cargo run --example leer -- archivo [lo que se busca]`: what Bruh reads in it, and its first page as `pagina.ppm`.
use bruh_papers::{Kind, kind, office, pdf::Paper, sheet::Book};
use std::{io::Write, path::Path, time::Instant};
fn main() {
    let mut args = std::env::args().skip(1);
    let (path, what) = (args.next().expect("un archivo"), args.next().unwrap_or_default());
    let path = Path::new(&path);
    match kind(path) {
        Some(Kind::Pdf) => {
            let t = Instant::now();
            let paper = Paper::open(path).unwrap();
            println!("{} páginas, abrir {:?}", paper.len(), t.elapsed());
            let t = Instant::now(); let words = paper.words(0); println!("texto {:?}\n{}", t.elapsed(), words.text.chars().take(900).collect::<String>());
            let t = Instant::now(); let hits = paper.find(&what, 200); println!("buscar {:?}: {} sitios", t.elapsed(), hits.len());
            for h in hits.iter().take(4) { println!("p. {} {:?} «{}» {:?}", h.page + 1, h.spots, h.around, &h.around[h.at.clone()]); }
            let t = Instant::now(); let mut p = paper.draw(0, 1200.0).unwrap(); println!("dibujar {:?} {}x{}", t.elapsed(), p.width, p.height);
            let scale = p.width as f32 / paper.sizes()[0].0;
            for s in hits.iter().filter(|h| h.page == 0).flat_map(|h| &h.spots) { for y in (s.y * scale) as u32..((s.y + s.h) * scale) as u32 { for x in (s.x * scale) as u32..((s.x + s.w) * scale) as u32 { let i = ((y * p.width + x) * 4 + 2) as usize; if i < p.rgba.len() { p.rgba[i] /= 3; } } } }
            let mut f = std::fs::File::create("pagina.ppm").unwrap();
            write!(f, "P6 {} {} 255\n", p.width, p.height).unwrap();
            f.write_all(&p.rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>()).unwrap();
        }
        Some(Kind::Sheet) => { let mut b = Book::open(path).unwrap(); println!("{:?}", b.names); for row in b.tab(0).unwrap().rows.iter().take(12) { println!("{row:?}"); } println!("{:?}", b.find(&what, 5)); }
        Some(Kind::Words | Kind::Text) => println!("{}", bruh_papers::text::words(path).unwrap()),
        Some(Kind::Slides) => println!("{:#?}", office::slides(path).unwrap()),
        None => println!("no sé leerlo"),
    }
}
