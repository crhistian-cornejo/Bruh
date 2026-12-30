use super::*;
use crate::pdf::{Paper, Picture};
use std::{fs, sync::atomic::AtomicU64};

/// A house and a folder of its own, gone when the test ends.
struct Place { base: PathBuf }
impl Place {
    fn new(name: &str) -> Place { let base = std::env::temp_dir().join(format!("bruh-library-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&base); fs::create_dir_all(base.join("docs")).unwrap(); Place { base } }
    fn home(&self) -> PathBuf { self.base.join("casa") }
    fn docs(&self) -> PathBuf { self.base.join("docs") }
    fn put(&self, name: &str, what: impl AsRef<[u8]>) -> PathBuf { let at = self.docs().join(name); fs::create_dir_all(at.parent().unwrap()).unwrap(); fs::write(&at, what).unwrap(); at }
    /// Another one each time, as when Bruh is opened again.
    fn open(&self) -> Arc<Library> { Arc::new(Library::new(Some(&self.home()), self.docs())) }
    fn kept(&self, end: &str) -> Vec<PathBuf> { let mut all: Vec<_> = fs::read_dir(self.home().join("biblioteca")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == end)).collect(); all.sort(); all }
}
impl Drop for Place { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.base); } }
const LONG: Duration = Duration::from_secs(100);
fn read(library: &Arc<Library>) { assert!(library.wait(library.renew(), LONG)); rest(library); }
/// Until it is not at anything, pictures too.
fn rest(library: &Library) { until(|| !library.progress().working); }
fn until(done: impl Fn() -> bool) { let start = Instant::now(); while !done() { assert!(start.elapsed() < LONG, "it never ended"); std::thread::sleep(Duration::from_millis(5)); } }
fn opened(library: &Library) -> usize { library.opened.load(Relaxed) }
fn state(library: &Library, name: &str) -> State { library.documents().into_iter().find(|d| d.name == name).unwrap_or_else(|| panic!("{name} is not there")).state }
fn first(library: &Library, what: &str) -> Vec<(String, How)> { library.search(what, 50).groups.iter().map(|g| (g.name.clone(), g.places.first().map_or(How::Phrase, |p| p.how))).collect() }

/// A page for each text; an empty one is a drawing.
fn pdf(pages: &[&str]) -> Vec<u8> {
    let mut parts = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned(), format!("<< /Type /Pages /Kids [{}] /Count {} >>", (0..pages.len()).map(|n| format!("{} 0 R ", 4 + n * 2)).collect::<String>(), pages.len()), "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into()];
    for (n, page) in pages.iter().enumerate() {
        parts.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>", 5 + n * 2));
        let lines: String = page.lines().map(|l| format!("({}) Tj 0 -14 Td ", l.chars().map(|c| if c.is_ascii() { c.to_string() } else { format!("\\{:03o}", c as u32) }).collect::<String>())).collect();
        let said = if page.is_empty() { "100 100 300 300 re f".into() } else { format!("BT /F1 11 Tf 60 740 Td {lines} ET") };
        parts.push(format!("<< /Length {} >>\nstream\n{said}\nendstream", said.len()));
    }
    let (mut out, mut at) = (String::from("%PDF-1.4\n"), vec![]);
    for (n, part) in parts.iter().enumerate() { at.push(out.len()); out += &format!("{} 0 obj\n{part}\nendobj\n", n + 1); }
    let start = out.len();
    out += &format!("xref\n0 {}\n0000000000 65535 f \n{}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF", at.len() + 1, at.iter().map(|a| format!("{a:010} 00000 n \n")).collect::<String>(), at.len() + 1);
    out.into_bytes()
}
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, text) in files { zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap(); zip.write_all(text.as_bytes()).unwrap(); }
    zip.finish().unwrap().into_inner()
}
/// Each row, with its cells: a number is one, and «#» before it gives it the format of thousands and two decimals.
fn xlsx(name: &str, rows: &[&[&str]]) -> Vec<u8> {
    let sheet: String = rows.iter().enumerate().map(|(r, row)| format!(r#"<row r="{}">{}</row>"#, r + 1, row.iter().enumerate().filter(|(_, v)| !v.is_empty()).map(|(c, v)| {
        let at = sheet::cell(r, c);
        match v.strip_prefix('#') { Some(n) => format!(r#"<c r="{at}" s="1"><v>{n}</v></c>"#), None if v.parse::<f64>().is_ok() => format!(r#"<c r="{at}"><v>{v}</v></c>"#), None => format!(r#"<c r="{at}" t="inlineStr"><is><t>{v}</t></is></c>"#) }
    }).collect::<String>())).collect();
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    zip(&[
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#),
        ("_rels/.rels", &format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
        ("xl/workbook.xml", &format!(r#"<workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets><sheet name="{name}" sheetId="1" r:id="r1"/></sheets></workbook>"#)),
        ("xl/_rels/workbook.xml.rels", &format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="{REL}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Type="{REL}/styles" Target="styles.xml"/></Relationships>"#)),
        ("xl/styles.xml", &format!(r#"<styleSheet xmlns="{MAIN}"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="4" applyNumberFormat="1"/></cellXfs></styleSheet>"#)),
        ("xl/worksheets/sheet1.xml", &format!(r#"<worksheet xmlns="{MAIN}"><sheetData>{sheet}</sheetData></worksheet>"#)),
    ])
}
fn slides(all: &[&str]) -> Vec<u8> { let named: Vec<_> = all.iter().enumerate().map(|(n, t)| (format!("ppt/slides/slide{}.xml", n + 1), format!("<p:sld><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sld>"))).collect(); zip(&named.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect::<Vec<_>>()) }
fn docx(paragraphs: &str) -> Vec<u8> { zip(&[("word/document.xml", &format!("<w:document><w:body>{paragraphs}</w:body></w:document>"))]) }

/// Says something of each page, and counts them.
struct Reader { said: fn(u64) -> Option<String>, pages: AtomicU64, wait: u64 }
impl Reader { fn new(wait: u64, said: fn(u64) -> Option<String>) -> Arc<Reader> { Arc::new(Reader { said, pages: AtomicU64::new(0), wait }) } fn count(&self) -> u64 { self.pages.load(Relaxed) } }
impl Eye for Reader { fn read(&self, p: &Picture) -> Option<String> { assert!(p.width > 1_000 && p.rgba.len() == (p.width * p.height * 4) as usize); std::thread::sleep(Duration::from_millis(self.wait)); (self.said)(self.pages.fetch_add(1, Relaxed) + 1) } }

#[test]
fn only_what_changed_is_read_again() {
    let place = Place::new("cambios");
    place.put("a.txt", "la renta de enero");
    place.put("sub/b.pdf", pdf(&["Contrato de alquiler", "La renta sube"]));
    let c = place.put("c.md", "# Notas\nnada");
    let library = place.open();
    read(&library);
    assert_eq!((opened(&library), library.progress()), (3, Progress { done: 3, total: 3, left: 0, working: false }));
    assert_eq!(state(&library, "b.pdf"), State::Ready { parts: 2, blank: 0, cut: false });
    read(&library);
    assert_eq!(opened(&library), 3);
    // One changes, one goes and one comes.
    fs::write(&c, "# Notas\nahora con renta").unwrap();
    fs::remove_file(place.docs().join("a.txt")).unwrap();
    place.put("d.txt", "otra renta");
    read(&library);
    assert_eq!(opened(&library), 5);
    let names: Vec<_> = library.documents().into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["c.md", "d.txt", "b.pdf"]);
    let found = library.search("renta", 50);
    assert_eq!((found.docs, found.total, found.unread), (3, 3, 0));
    // What is gone leaves nothing on the disk.
    assert_eq!(place.kept("texto").len(), 3);
    // The next time Bruh is opened, it is all there: first the list and then what they say.
    let again = place.open();
    assert_eq!(again.documents(), library.documents());
    assert_eq!(again.search("renta", 50), found);
    read(&again);
    assert_eq!((opened(&again), again.search("renta", 50)), (0, found));
    // A folder inside it shares what was read.
    let inside = Arc::new(Library::new(Some(&place.home()), place.docs().join("sub")));
    read(&inside);
    assert_eq!((opened(&inside), inside.search("renta", 50).docs), (0, 1));
}
#[test]
fn a_damaged_index_is_made_again() {
    let place = Place::new("indice");
    for n in 0..4 { place.put(&format!("{n}.txt"), format!("la renta número {n}")); }
    let library = place.open();
    read(&library);
    let good = library.search("renta", 50);
    let files = place.kept("texto");
    let whole = fs::read(&files[0]).unwrap();
    let mut bad = whole.clone();
    *bad.last_mut().unwrap() ^= 1;
    fs::write(&files[0], bad).unwrap();
    fs::write(&files[1], &whole[..whole.len() - 4]).unwrap();
    fs::write(&files[2], "no soy un índice").unwrap();
    let text = String::from_utf8(fs::read(&files[3]).unwrap()).unwrap();
    fs::write(&files[3], text.replacen("\"v\":1", "\"v\":999", 1)).unwrap();
    fs::write(&place.kept("carpeta")[0], "{").unwrap();
    let again = place.open();
    assert!(again.documents().is_empty());
    read(&again);
    assert_eq!((opened(&again), again.search("renta", 50)), (4, good.clone()));
    // Emptied while it is open: it is said, and the next look puts it back.
    let third = place.open();
    fs::remove_dir_all(place.home()).unwrap();
    assert_eq!(third.search("renta", 50).unread, 4);
    read(&third);
    assert_eq!(third.search("renta", 50), good);
    // Fields that are not known yet do not bother.
    let file = &place.kept("texto")[0];
    let text = String::from_utf8(fs::read(file).unwrap()).unwrap();
    fs::write(file, text.replacen("{\"stamp\"", "{\"nuevo\":[1],\"stamp\"", 1)).unwrap();
    let fourth = place.open();
    read(&fourth);
    assert_eq!(opened(&fourth), 0);
}
#[test]
fn what_is_gone_is_swept_and_the_rest_stays() {
    let place = Place::new("limpieza");
    place.put("a.txt", "uno"); place.put("b.txt", "dos");
    read(&place.open());
    fs::remove_file(place.docs().join("a.txt")).unwrap();
    fs::write(place.home().join("biblioteca/otro.dat"), "no es mío").unwrap();
    Store::new(Some(&place.home())).clean();
    assert_eq!((place.kept("texto").len(), place.kept("carpeta").len(), place.kept("dat").len()), (1, 1, 1));
    fs::remove_dir_all(place.docs()).unwrap();
    Store::new(Some(&place.home())).clean();
    assert_eq!((place.kept("texto").len(), place.kept("carpeta").len()), (0, 0));
    // One of a disk that is not plugged in is not gone.
    #[cfg(target_os = "macos")]
    assert!(!store::gone(Path::new("/Volumes/no existe este disco/a.pdf")));
}
#[cfg(unix)]
#[test]
fn what_is_kept_is_only_for_this_user() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("permisos");
    place.put("a.txt", "secreto");
    read(&place.open());
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&place.home().join("biblioteca")), 0o700);
    for file in place.kept("texto").iter().chain(&place.kept("carpeta")) { assert_eq!(mode(file), 0o600); }
}
#[test]
fn a_bad_document_does_not_stop_the_rest() {
    let place = Place::new("malos");
    place.put("roto.pdf", "%PDF-1.4 y nada más");
    place.put("roto.docx", "no soy un zip");
    place.put("vacio.txt", "");
    place.put("blanco.md", "  \n\n ");
    let mut locked = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    locked.extend([0; 600]);
    locked.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
    place.put("clave.docx", &locked);
    place.put("clave.xlsx", &locked);
    place.put("enorme.txt", "x ".repeat(10_100_000));
    place.put("bien.txt", "la renta");
    let library = place.open();
    read(&library);
    assert!(matches!(state(&library, "roto.pdf"), State::Broken(_)) && matches!(state(&library, "roto.docx"), State::Broken(_)));
    assert_eq!([state(&library, "vacio.txt"), state(&library, "blanco.md"), state(&library, "clave.docx"), state(&library, "clave.xlsx"), state(&library, "enorme.txt")], [State::Empty, State::Empty, State::Locked, State::Locked, State::Big]);
    assert_eq!(first(&library, "renta"), [("bien.txt".into(), How::Phrase)]);
    // They are known to be bad: they are not opened again until they change.
    let again = place.open();
    read(&again);
    assert_eq!((opened(&again), state(&again, "clave.docx")), (0, State::Locked));
}
#[cfg(unix)]
#[test]
fn what_cannot_be_opened_now_is_tried_again() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("cerrado");
    let at = place.put("a.txt", "la renta");
    fs::set_permissions(&at, fs::Permissions::from_mode(0)).unwrap();
    // The administrator opens everything.
    if fs::File::open(&at).is_ok() { return; }
    let library = place.open();
    read(&library);
    assert!(matches!(state(&library, "a.txt"), State::Broken(_)));
    fs::set_permissions(&at, fs::Permissions::from_mode(0o600)).unwrap();
    read(&library);
    assert_eq!(first(&library, "renta").len(), 1);
}
#[cfg(unix)]
#[test]
fn a_link_does_not_lead_out() {
    let place = Place::new("enlaces");
    let out = place.base.join("fuera");
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("ajeno.txt"), "renta ajena").unwrap();
    std::os::unix::fs::symlink(&out, place.docs().join("carpeta")).unwrap();
    std::os::unix::fs::symlink(out.join("ajeno.txt"), place.docs().join("enlace.txt")).unwrap();
    place.put(".oculto/x.txt", "renta oculta");
    place.put("~$abierto.docx", "renta abierta");
    place.put("propio.txt", "renta propia");
    let library = place.open();
    read(&library);
    assert_eq!(first(&library, "renta"), [("propio.txt".into(), How::Phrase)]);
}
#[test]
fn hundreds_of_documents_are_all_there() {
    let place = Place::new("muchos");
    for n in 0..650 { place.put(&format!("{}/{}/{}/{}/{}/{}/{n}.txt", n % 2, n % 3, n % 2, n % 3, n % 2, n % 5), format!("expediente {n} fin")); }
    let library = place.open();
    let ticks = Arc::new(Mutex::new(vec![]));
    let mine = ticks.clone();
    library.refresh(None, move || mine.lock().unwrap().push(Instant::now()));
    rest(&library);
    until(|| Arc::strong_count(&library) == 1);
    assert_eq!((library.documents().len(), library.reach()), (650, Reach::default()));
    let found = library.search("expediente", 40);
    assert_eq!((found.docs, found.total, found.groups.len(), found.groups.iter().map(|g| g.places.len()).sum::<usize>()), (650, 650, 40, 40));
    assert_eq!(first(&library, "expediente 649").len(), 1);
    // It tells that it ended, and never too often.
    let ticks = ticks.lock().unwrap();
    assert!(!ticks.is_empty() && ticks.windows(2).all(|w| w[1] - w[0] >= Duration::from_millis(199)), "{ticks:?}");
}
#[test]
fn a_scanned_paper_is_read_with_an_eye() {
    let place = Place::new("escaner");
    place.put("escaneado.pdf", pdf(&["", "", ""]));
    place.put("mixto.pdf", pdf(&["Este contrato se firma en Lima con fecha de hoy", ""]));
    let library = place.open();
    read(&library);
    assert_eq!((state(&library, "escaneado.pdf"), state(&library, "mixto.pdf")), (State::Scanned { pages: 3 }, State::Ready { parts: 2, blank: 1, cut: false }));
    assert!(library.search("factura", 9).groups.is_empty());
    // It cannot look now: everything stays as it was.
    let blind = Reader::new(0, |_| None);
    library.refresh(Some(blind.clone()), || ());
    rest(&library);
    assert_eq!((blind.count(), state(&library, "escaneado.pdf")), (2, State::Scanned { pages: 3 }));
    let eye = Reader::new(0, |n| Some(format!("Factura número {n}")));
    library.refresh(Some(eye.clone()), || ());
    rest(&library);
    assert_eq!((eye.count(), state(&library, "escaneado.pdf"), state(&library, "mixto.pdf")), (4, State::Seen { parts: 3, blank: 0, cut: false }, State::Seen { parts: 2, blank: 0, cut: false }));
    let found = library.search("factura numero", 9);
    assert_eq!((found.docs, found.total), (2, 4));
    // The viewer cannot mark what is only a picture: the link goes to the page.
    let all: Vec<_> = found.groups.iter().flat_map(|g| &g.places).collect();
    assert!(all.iter().all(|p| p.seen && !p.url.contains("find=") && p.url.contains(".pdf#page=")), "{all:?}");
    // Neither asked again nor lost the next time, with an eye or without one.
    library.refresh(Some(eye.clone()), || ());
    rest(&library);
    let again = place.open();
    read(&again);
    assert_eq!((eye.count(), opened(&again), again.search("factura numero", 9)), (4, 0, found));
}
#[test]
fn a_page_that_makes_the_eye_fail_is_only_that_page() {
    let place = Place::new("falla");
    place.put("a.pdf", pdf(&["", "", ""]));
    let library = place.open();
    let eye = Reader::new(0, |n| Some(if n == 2 { panic!("a page that makes it fail") } else { format!("Factura número {n}") }));
    for _ in 0..2 { library.refresh(Some(eye.clone()), || ()); rest(&library); }
    assert_eq!((eye.count(), library.search("factura", 9).total, state(&library, "a.pdf")), (3, 2, State::Seen { parts: 3, blank: 0, cut: false }));
}
#[test]
fn pictures_go_on_where_they_were_left() {
    let place = Place::new("reanudar");
    place.put("largo.pdf", pdf(&[""; 12]));
    let library = place.open();
    let eye = Reader::new(40, |n| Some(format!("hoja leída {n}")));
    library.refresh(Some(eye.clone()), || ());
    until(|| eye.count() >= 3);
    assert!(matches!(state(&library, "largo.pdf"), State::Reading { total: 12, .. }) && library.progress().left == 1);
    library.stop();
    rest(&library);
    let read = eye.count();
    assert!((3..12).contains(&read), "{read}");
    assert_eq!(state(&library, "largo.pdf"), State::Seen { parts: 12, blank: 12 - read as usize, cut: false });
    assert_eq!(library.search("hoja leida", 50).total, read as usize);
    // Who comes for the texts does not wait for the pictures, and these go on after.
    let again = place.open();
    again.refresh(Some(eye.clone()), || ());
    until(|| eye.count() > read);
    assert!(again.wait(again.renew(), LONG));
    rest(&again);
    assert_eq!((eye.count(), state(&again, "largo.pdf")), (12, State::Seen { parts: 12, blank: 0, cut: false }));
}
#[test]
fn it_stops_when_it_is_told_to_and_goes_on_later() {
    let place = Place::new("parar");
    for n in 0..60 { place.put(&format!("{n}.pdf"), pdf(&["Una página con su texto"; 12])); }
    let library = place.open();
    let ticket = library.renew();
    until(|| opened(&library) >= 3);
    library.stop();
    assert!(!library.wait(ticket, LONG));
    rest(&library);
    let read = opened(&library);
    assert!(read < 60 && library.progress().left >= 60 - read, "{read}");
    // Twice at once is only one, and what was read is not read again.
    library.renew();
    super::tests::read(&library);
    assert!(opened(&library) <= 60 + HANDS_AT_STOP && library.progress().left == 0);
    assert_eq!(library.search("su texto", 1).total, 720);
}
/// Those that were half read when it was stopped.
const HANDS_AT_STOP: usize = 2;
#[test]
fn one_that_hangs_is_left_behind() {
    static LET_GO: AtomicBool = AtomicBool::new(false);
    struct Asleep;
    impl Eye for Asleep { fn read(&self, _: &Picture) -> Option<String> { while !LET_GO.load(Relaxed) { std::thread::sleep(Duration::from_millis(5)); } Some("por fin".into()) } }
    let place = Place::new("colgado");
    place.put("a.pdf", pdf(&[""]));
    place.put("b.txt", "la renta");
    let library = place.open();
    *lock(&library.patience) = Duration::from_millis(400);
    library.refresh(Some(Arc::new(Asleep)), || ());
    rest(&library);
    assert_eq!((state(&library, "a.pdf"), library.search("renta", 5).docs), (State::Scanned { pages: 1 }, 1));
    // If it wakes up after all, what it read is good.
    LET_GO.store(true, Relaxed);
    until(|| library.search("por fin", 5).docs == 1);
}
#[test]
fn numbers_are_found_however_they_are_written() {
    let place = Place::new("cifras");
    for (name, text) in [("punto.txt", "Total: 37.840 €"), ("coma.txt", "Total: 37,840 $"), ("junto.txt", "Total: 37840"), ("espacio.txt", "Total: 37 840 soles"), ("otro.txt", "Total: 378.401 y 3,14159")] { place.put(name, text); }
    place.put("hoja.xlsx", xlsx("Ventas", &[&["Mes", "Total"], &["Enero", "#37840"], &["Febrero", "1350.5"]]));
    let library = place.open();
    read(&library);
    let names = |what: &str| { let mut n: Vec<_> = first(&library, what).into_iter().map(|f| f.0).collect(); n.sort(); n };
    let all = ["coma.txt", "espacio.txt", "hoja.xlsx", "junto.txt", "punto.txt"];
    for what in ["37840", "37.840", "37,840", "37 840"] { assert!(all.iter().all(|n| names(what).contains(&(*n).to_owned())), "{what}: {:?}", names(what)); }
    // Without its point, 378.401 starts like 37.840.
    assert_eq!((names("37.840"), names("378,401")), (all.map(str::to_owned).to_vec(), vec!["otro.txt".to_owned()]));
    // Who has not finished writing it, and what is not thousands.
    assert_eq!((names("37.84").contains(&"punto.txt".into()), names("3,141"), names("3,14159"), names("99.9")), (true, vec!["otro.txt".to_owned()], vec!["otro.txt".to_owned()], vec![]));
    let found = library.search("37840", 50);
    for g in &found.groups { for p in &g.places {
        let said: Vec<_> = p.marks.iter().map(|m| &p.around[m.clone()]).collect();
        assert!(said.iter().all(|s| s.contains("37") && s.contains("840")) || g.name == "otro.txt", "{} {said:?}", g.name);
    } }
    let cell = found.groups.iter().find(|g| g.name == "hoja.xlsx").unwrap();
    assert!(matches!(&cell.places[0].spot, Spot::Cell { tab, cell, value } if tab == "Ventas" && cell == "B2" && value.contains("840")) && cell.total == 1, "{cell:?}");
}
#[test]
fn the_phrase_goes_first_and_the_index_last() {
    let place = Place::new("orden");
    let far = "relleno que separa una cosa de la otra ".repeat(12);
    place.put("a lejos.txt", format!("La duración es de un año. {far} Se firmó el contrato."));
    place.put("b cerca.txt", "La duración pactada en este contrato es de un año.");
    place.put("c frase.txt", "Aquí se habla de la DURACION del Contrato y nada más.");
    place.put("d una.txt", "Aquí solo la duración.");
    let index: String = (1..8).map(|n| format!("Capítulo {n} ........ {}\n", n * 3)).collect();
    place.put("e libro.pdf", pdf(&[&format!("{index}Duración del contrato ........ 9"), "La duración del contrato será de un año"]));
    place.put("duracion_del-contrato.txt", "Otra cosa.");
    let library = place.open();
    read(&library);
    let order: Vec<_> = first(&library, "duración del contrato").into_iter().map(|f| f.0).collect();
    assert_eq!(order, ["duracion_del-contrato.txt", "e libro.pdf", "c frase.txt", "b cerca.txt", "a lejos.txt"]);
    let found = library.search("duración del contrato", 50);
    let book = &found.groups[1];
    assert_eq!(book.places.iter().map(|p| (p.spot.clone(), p.index)).collect::<Vec<_>>(), [(Spot::Page(2), false), (Spot::Page(1), true)]);
    assert!(found.groups[0].named && found.groups[0].places.is_empty());
    assert_eq!(found.groups[3].places[0].how, How::Near);
    let far = &found.groups[4].places[0];
    assert_eq!((far.how, far.marks.is_empty()), (How::Apart, false));
    // A word of the name and another of the page.
    assert_eq!(first(&library, "libro será")[0].0, "e libro.pdf");
    // Three places of each before more of any, and never more than what was asked for.
    assert_eq!(library.search("duración", 4).groups.iter().map(|g| g.places.len()).sum::<usize>(), 4);
    for nothing in ["", "   ", "\u{301}"] { assert_eq!(library.search(nothing, 9), Found::default()); }
}
/// What the viewers read in an address.
fn target(url: &str) -> (PathBuf, BTreeMap<String, String>) {
    let bare = |t: &str| { let b = t.as_bytes(); let (mut out, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' { out.push(u8::from_str_radix(&t[i + 1..i + 3], 16).unwrap()); i += 3; } else { out.push(b[i]); i += 1; } } String::from_utf8(out).unwrap() };
    let raw = url.strip_prefix("file://").unwrap();
    let raw = if cfg!(windows) { &raw[1..] } else { raw };
    let (file, anchor) = raw.split_once('#').unwrap_or((raw, ""));
    (bare(file).into(), anchor.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_owned(), bare(v))).collect())
}
#[test]
fn every_link_leads_to_what_it_says() {
    let place = Place::new("citas");
    place.put("año [1] #2.pdf", pdf(&["Portada", "La renta anual sube\nel tres por ciento y la infor-\nmación se entrega en enero"]));
    place.put("cifras (b).xlsx", xlsx("Año 2026", &[&["Mes", "Renta anual", "Notas"], &["", "", "la información de enero"], &["Enero", "#37840", "sube"]]));
    place.put("plan.pptx", slides(&["Portada", "La renta anual y la información de enero"]));
    place.put("carta.docx", docx(r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Condiciones</w:t></w:r></w:p><w:p><w:r><w:t xml:space="preserve">La renta </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>anual</w:t></w:r><w:r><w:t xml:space="preserve"> sube</w:t></w:r></w:p><w:p><w:r><w:t>La información llega en enero</w:t></w:r></w:p>"#));
    place.put("notas.md", "# Uno\n\nNada.\n\n## Dos\n\nLa **renta** anual, y la informa-\nción de `enero`.\n");
    let library = place.open();
    read(&library);
    let mut seen = BTreeMap::new();
    for what in ["renta anual", "RENTA", "sube renta", "informacion", "información enero", "37840", "anual enero"] {
        for g in library.search(what, 80).groups { for p in g.places {
            *seen.entry(g.name.clone()).or_insert(0) += 1;
            let (path, at) = target(&p.url);
            assert_eq!(path, g.path, "{}", p.url);
            assert!(!p.marks.is_empty() && p.marks.iter().all(|m| p.around.get(m.clone()).is_some_and(|t| !t.trim().is_empty())), "{what}: {p:?}");
            match &p.spot {
                Spot::Page(n) => { assert_eq!(at["page"], n.to_string()); assert!(Paper::open(&path).unwrap().find(&at["find"], 9).iter().any(|h| h.page + 1 == *n), "{what}: {}", p.url); }
                Spot::Cell { tab, cell, value } => { assert_eq!((&at["sheet"], &at["cell"]), (tab, cell)); let tab = sheet::Book::open(&path).unwrap().named(tab).unwrap(); let (Some(r), Some(c)) = sheet::place(cell).unwrap() else { panic!() }; assert_eq!(&tab.rows[r][c], value); }
                Spot::Slide(n) => { assert_eq!(*n, 2); assert!(!at["find"].is_empty()); }
                Spot::Part { section, .. } => {
                    // As the reader does: paragraph by paragraph and without its marks.
                    let all = crate::text::words(&path).unwrap().replace(['*', '`'], "");
                    assert!(all.split("\n\n").any(|part| !Folded::new(part).find(&Folded::new(&at["find"]).text).is_empty()), "{what}: {}", p.url);
                    assert_eq!(section.as_deref(), Some(if g.name == "notas.md" { "Dos" } else { "Condiciones" }));
                }
            }
        } }
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
}
use crate::{fold::Folded, sheet};
#[test]
fn a_row_is_a_place_and_a_cell_counts_once() {
    let place = Place::new("filas");
    place.put("h.xlsx", xlsx("H", &[&["Enero", "luz", "100"], &["Enero", "agua"], &["", "", "", "luz luz", "x"], &["Febrero", "luz"]]));
    let library = place.open();
    read(&library);
    let cells = |what: &str| library.search(what, 50).groups.iter().flat_map(|g| &g.places).map(|p| match &p.spot { Spot::Cell { cell, .. } => cell.clone(), _ => panic!() }).collect::<Vec<_>>();
    assert_eq!((cells("luz"), cells("enero luz"), cells("luz 100"), cells("agua luz")), (vec!["B1".into(), "D3".into(), "B4".into()], vec!["A1".to_owned()], vec!["C1".to_owned()], vec![]));
    let found = library.search("luz enero", 5);
    let place = &found.groups[0].places[0];
    assert_eq!((place.around.as_str(), place.marks.iter().map(|m| &place.around[m.clone()]).collect::<Vec<_>>()), ("Enero | luz | 100", vec!["Enero", "luz"]));
}
#[test]
fn a_long_sheet_is_gone_over_once() {
    let place = Place::new("larga");
    place.put("larga.csv", "x");
    let rows: Vec<Vec<String>> = (0..15_000).map(|n| vec![format!("Pago {n}"), "#37840".into(), "enero".into()]).collect();
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
    place.put("larga.xlsx", xlsx("P", &rows.iter().map(Vec::as_slice).collect::<Vec<_>>()));
    let library = place.open();
    read(&library);
    // A number has two ways of being written, and only one of them is there.
    let start = Instant::now();
    assert_eq!((library.search("37.840", 50).total, library.search("37.840 enero", 50).total), (15_000, 15_000));
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}
#[test]
fn the_texts_of_a_program_are_found_but_not_listed() {
    let place = Place::new("programa");
    place.put("package.json", "{}");
    place.put("index.html", "<p>la renta de la web</p>");
    place.put("README.md", "La renta del proyecto");
    let library = place.open();
    read(&library);
    assert_eq!((library.documents().len(), library.progress().total, first(&library, "renta").len()), (1, 1, 1));
    let all = library.look("renta", Ask { most: 9, each: 9, code: true });
    assert_eq!(all.groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["README.md", "index.html"]);
}
#[test]
fn everybody_gets_the_same_library_of_a_folder() {
    let place = Place::new("misma");
    let one = Library::open(&place.home(), &place.docs());
    assert!(Arc::ptr_eq(&one, &Library::open(&place.home(), &place.docs().join("."))));
    assert!(!Arc::ptr_eq(&one, &Library::open(&place.base, &place.docs())));
}
#[test]
fn without_a_place_on_the_disk_it_stays_in_memory() {
    let place = Place::new("sin-disco");
    place.put("a.txt", "la renta");
    // A file where the folder should go.
    fs::write(place.home(), "x").unwrap();
    for home in [None, Some(place.home())] {
        let library = Arc::new(Library::new(home.as_deref(), place.docs()));
        read(&library);
        assert_eq!(library.search("renta", 5).groups[0].places[0].around, "la renta");
    }
}
/// `cargo test --release -p bruh_papers -- --ignored --nocapture measured`
#[test]
#[ignore = "it measures"]
fn a_thousand_documents_measured() {
    let place = Place::new("medida");
    let words = ["contrato", "arrendamiento", "cláusula", "importe", "fianza", "inquilino", "vencimiento", "renovación", "obligación", "garantía", "suministro", "notificación", "domicilio", "plazo", "penalización"];
    for n in 0..1_000usize {
        let text: String = (0..3_300).map(|w| { let word = words[(n * 7 + w * w * 13 + w) % words.len()]; if w % 12 == 11 { format!("{word}.\n") } else { format!("{word} ") } }).collect();
        place.put(&format!("{}/{n}.txt", n % 20), format!("{text}\nExpediente {}.{:03} de la renta única {n}", n / 10 + 1, n));
    }
    let took = |what: &str, work: &mut dyn FnMut() -> String| { let start = Instant::now(); let said = work(); println!("{what}: {:?} {said}", start.elapsed()); };
    let library = place.open();
    took("read everything", &mut || { read(&library); format!("{} opened, {} KB of text in memory", opened(&library), lock(&library.inner).held / 1000) });
    took("look again", &mut || { read(&library); format!("{} opened", opened(&library)) });
    let queries = ["renta única 512", "arrendamiento", "fianza penalización domicilio", "no está en ninguno", "expediente 37840", "a"];
    for what in queries { took(what, &mut || { let f = library.search(what, 40); format!("{} in {}", f.total, f.docs) }); }
    drop(library);
    let mut again = place.open();
    took("the first search after opening", &mut || format!("{} found", again.search("renta única 512", 40).docs));
    took("open again", &mut || { again = place.open(); read(&again); format!("{} opened", opened(&again)) });
}
#[test]
#[ignore = "it measures"]
fn a_hundred_papers_measured() {
    let place = Place::new("medida-pdf");
    let page = "El inquilino paga la renta el primer día de cada mes, según la cláusula.\n".repeat(45);
    for n in 0..100 { place.put(&format!("{n}.pdf"), pdf(&[page.as_str(); 10])); }
    let library = place.open();
    let start = Instant::now();
    read(&library);
    println!("100 papers of 10 pages, read: {:?}", start.elapsed());
    let start = Instant::now();
    println!("{} places in {:?}", library.search("primer dia", 40).total, start.elapsed());
}
