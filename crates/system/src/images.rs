//! Free photos from the internet, without a key: Openverse first and then Wikimedia Commons. Only the words travel.
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use serde_json::Value;

use crate::{Done, net::{Ask, Net}, words::address};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found { pub image: String, pub page: String, pub title: String, pub author: String, pub license: String }

fn get(net: &dyn Net, url: &str, most: usize) -> Option<Vec<u8>> {
    if !url.starts_with("https://") { return None }
    net.ask(Ask::get(url, 20.0).most(most).head("User-Agent", "Bruh/1")).ok().filter(|r| r.status == 200).map(|r| r.body)
}
fn text(value: &Value) -> String { value.as_str().unwrap_or("").into() }

pub fn openverse(data: &[u8]) -> Vec<Found> {
    let body: Value = serde_json::from_slice(data).unwrap_or_default();
    body["results"].as_array().into_iter().flatten().filter_map(|row| Some(Found {
        image: row["url"].as_str()?.into(), page: text(&row["foreign_landing_url"]), title: text(&row["title"]), author: text(&row["creator"]), license: format!("CC {}", text(&row["license"]).to_uppercase()),
    })).collect()
}
pub fn commons(data: &[u8]) -> Vec<Found> {
    let body: Value = serde_json::from_slice(data).unwrap_or_default();
    let mut pages: Vec<&Value> = body["query"]["pages"].as_object().into_iter().flat_map(|p| p.values()).collect();
    pages.sort_by_key(|p| p["index"].as_i64().unwrap_or(0));
    pages.into_iter().filter_map(|page| {
        let info = &page["imageinfo"][0];
        if !info["mime"].as_str()?.starts_with("image/") { return None }
        Some(Found {
            image: info["thumburl"].as_str()?.into(), page: text(&info["descriptionurl"]), title: text(&page["title"]).replace("File:", ""), author: String::new(),
            license: text(&info["extmetadata"]["LicenseShortName"]["value"]),
        })
    }).collect()
}

/// Files that are images for sure, each in a folder of its own inside `folder`, with who made them.
pub fn fetch(net: &dyn Net, query: &str, count: usize, folder: &Path) -> Done<Vec<(PathBuf, Found)>> {
    let count = count.clamp(1, 8);
    let size = (count + 6).min(20).to_string();
    let mut rows = get(net, &address("https://api.openverse.org/v1/images/", &[("q", query), ("page_size", &size), ("mature", "false")]), 4_000_000).map(|d| openverse(&d)).unwrap_or_default();
    if rows.len() < count {
        let (words, limit) = (format!("{query} filetype:bitmap"), (count + 4).to_string());
        let place = address("https://commons.wikimedia.org/w/api.php", &[("action", "query"), ("generator", "search"), ("gsrsearch", &words), ("gsrnamespace", "6"), ("gsrlimit", &limit),
            ("prop", "imageinfo"), ("iiprop", "url|mime|extmetadata"), ("iiurlwidth", "1280"), ("format", "json")]);
        rows.extend(get(net, &place, 4_000_000).map(|d| commons(&d)).unwrap_or_default());
    }
    if rows.is_empty() { return Err("No encontré imágenes libres con esas palabras. Prueba en inglés o con menos palabras.".into()) }
    rows.truncate(count + 4);
    let clean: Vec<_> = std::thread::scope(|scope| {
        let asked: Vec<_> = rows.iter().map(|row| scope.spawn(|| jpeg(&get(net, &row.image, 20_000_000)?))).collect();
        asked.into_iter().map(|one| one.join().ok().flatten()).collect()
    });
    let saved: Vec<_> = rows.into_iter().zip(clean).filter_map(|(row, data)| Some((row, data?))).take(count).filter_map(|(row, data)| {
        let place = folder.join(uuid::Uuid::new_v4().to_string());
        let words: String = row.title.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
        let name = words.split_whitespace().take(6).collect::<Vec<_>>().join(" ");
        let file = place.join(format!("{}.jpg", if name.is_empty() { "imagen" } else { &name }));
        std::fs::create_dir_all(&place).ok()?;
        std::fs::write(&file, data).ok()?;
        Some((file, row))
    }).collect();
    if saved.is_empty() { Err("Encontré imágenes, pero no se pudieron descargar.".into()) } else { Ok(saved) }
}
/// Written again as JPEG, so what is kept is a picture and nothing else.
fn jpeg(data: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(data).ok().filter(|p| p.width() > 200)?.into_rgb8();
    let mut out = vec![];
    JpegEncoder::new_with_quality(&mut out, 90).encode_image(&picture).ok()?;
    Some(out)
}

/// A picture for a model or a list: not taller or wider than `most`, as a JPEG with its size.
pub fn small(data: &[u8], most: u32) -> Option<(Vec<u8>, (u32, u32))> {
    let all = image::load_from_memory(data).ok()?;
    let all = if all.width().max(all.height()) > most { all.resize(most, most, image::imageops::FilterType::Triangle) } else { all }.to_rgb8();
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 82).encode_image(&all).ok()?;
    Some((out, all.dimensions()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Reply;

    struct Web(Vec<u8>);
    impl Net for Web {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            let body = if ask.url.starts_with("https://api.openverse.org/") {
                br#"{"results":[{"url":"https://x.y/a.png","title":"Un gato: negro/../x","license":"by"},{"url":"https://x.y/malo.png","title":"B"},{"url":"http://x.y/a.png"},{}]}"#.to_vec()
            } else if ask.url.starts_with("https://commons.") {
                br#"{"query":{"pages":{"1":{"index":2,"title":"File:Dos.png","imageinfo":[{"mime":"image/png","thumburl":"https://x.y/a.png"}]},"2":{"index":1,"imageinfo":[{"mime":"video/webm","thumburl":"https://x.y/v"}]}}}}"#.to_vec()
            } else if ask.url.ends_with("a.png") { self.0.clone() } else { b"<html>".to_vec() };
            Ok(Reply { status: 200, body })
        }
    }
    #[test]
    fn only_pictures() {
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbImage::new(300, 10).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let place = crate::prefs::place();
        let found = fetch(&Web(png.into_inner()), "gato", 5, &place).unwrap();
        assert_eq!(found.iter().map(|f| (f.0.file_name().unwrap().to_str().unwrap(), f.1.license.as_str())).collect::<Vec<_>>(), [("Un gato negro x.jpg", "CC BY"), ("Dos png.jpg", "")]);
        assert!(found.iter().all(|f| f.0.starts_with(&place) && image::open(&f.0).is_ok()));
        assert!(fetch(&crate::net::Offline, "gato", 1, &place).unwrap_err().contains("No encontré"));
        std::fs::remove_dir_all(place).unwrap();
    }
}
