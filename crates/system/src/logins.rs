//! The passwords of the user for the browser. Each one is in the keychain of the system under `clave:<id>`; the file keeps only
//! whose it is and whether an agent may sign in with it. A password goes out of here only to fill a page: no model ever reads one.
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex}};

use serde::{Deserialize, Serialize};

use crate::{Done, secrets::Secrets};

/// What an export of thousands of logins takes, with room to spare. More than this is not one.
const MOST_BYTES: u64 = 5 << 20;
const MOST_ROWS: usize = 5_000;
/// Windows keeps 2560 bytes in a credential.
const LONGEST: usize = 2_000;
/// One change of the file at a time, whoever makes it: the window, an import or a tool.
static WRITING: Mutex<()> = Mutex::new(());

/// A password on its way. It cannot be printed nor written down.
pub struct Secret(String);
impl Secret { pub fn reveal(&self) -> &str { &self.0 } }

/// Whether an agent may sign in with a login.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Leave { #[default] Never, Ask, Always }

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Login {
    pub id: String,
    /// The host, with its port when it is not the usual one.
    pub site: String,
    pub user: String, pub title: String, pub agents: Leave,
    /// Seconds since 1970.
    pub created: i64, pub used: Option<i64>,
    /// Who signed in with it last.
    pub by: String,
}

/// How an import went.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Import { pub added: usize, pub updated: usize, pub skipped: usize }

pub struct Logins {
    /// `None` keeps them in memory, for tests and photos.
    file: Option<PathBuf>, kept: Mutex<Vec<Login>>, secrets: Arc<dyn Secrets>,
}
impl Logins {
    pub fn at(folder: impl Into<PathBuf>, secrets: Arc<dyn Secrets>) -> Logins { Logins { file: Some(folder.into().join("accesos.json")), kept: Mutex::default(), secrets } }
    pub fn pretend(rows: Vec<Login>) -> Logins {
        let secrets = Arc::new(crate::secrets::Pretend::default());
        for row in &rows { let _ = secrets.save(&key(&row.id), Some("inventada")); }
        Logins { file: None, kept: Mutex::new(rows), secrets }
    }
    /// All of them, by site and user.
    pub fn all(&self) -> Vec<Login> {
        let mut all = match &self.file { Some(path) => read(path).unwrap_or_default(), None => self.kept.lock().unwrap().clone() };
        all.sort_by(|a, b| (bare(&a.site), &a.user).cmp(&(bare(&b.site), &b.user)));
        all
    }
    /// The ones of that page. Empty when the page is not one where a password may go.
    pub fn of(&self, page: &str) -> Vec<Login> {
        let Some(site) = site_of(page) else { return vec![] };
        self.all().into_iter().filter(|l| same(&l.site, &site)).collect()
    }
    /// What an agent may hear of in that page: those of «Nunca» are not even named.
    pub fn lent(&self, page: &str) -> Vec<Login> { self.of(page).into_iter().filter(|l| l.agents != Leave::Never).collect() }
    /// The password. The system may ask the user, so it is called away from the thread that draws.
    pub fn secret(&self, id: &str) -> Option<Secret> { self.secrets.read(&key(id)).map(Secret) }
    fn change<T>(&self, work: impl FnOnce(&mut Vec<Login>) -> T) -> Done<T> {
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let Some(path) = &self.file else { return Ok(work(&mut self.kept.lock().unwrap())) };
        let mut all = read(path)?;
        let out = work(&mut all);
        bruh_core::store::keep(path, &all)?;
        Ok(out)
    }
    pub fn allow(&self, id: &str, leave: Leave) -> Done<()> { self.change(|all| if let Some(l) = all.iter_mut().find(|l| l.id == id) { l.agents = leave; }) }
    pub fn used(&self, id: &str, who: &str) -> Done<()> { self.change(|all| if let Some(l) = all.iter_mut().find(|l| l.id == id) { (l.used, l.by) = (Some(now()), who.into()); }) }
    pub fn remove(&self, id: &str) -> Done<()> {
        // The password first: if the keychain refuses, the row stays and it can be tried again.
        self.secrets.save(&key(id), None)?;
        self.change(|all| all.retain(|l| l.id != id))
    }
    /// Brings the logins of an exported CSV. One already here, by site and user, gets the new password and keeps its leave.
    pub fn import(&self, path: &std::path::Path) -> Done<Import> {
        let size = std::fs::metadata(path).map_err(|_| t!("No pude abrir ese archivo."))?.len();
        if size > MOST_BYTES { return Err(t!("Ese archivo es demasiado grande para ser una exportación de contraseñas.").into()); }
        let bytes = std::fs::read(path).map_err(|_| t!("No pude abrir ese archivo."))?;
        let text = String::from_utf8(bytes).map_err(|_| t!("Ese archivo no es un CSV en UTF-8."))?;
        let (rows, mut skipped) = entries(&text)?;
        let mut done = Import::default();
        let mut failed = None;
        self.change(|all| {
            let mut at: HashMap<(String, String), usize> = all.iter().enumerate().map(|(n, l)| ((bare(&l.site).to_owned(), l.user.clone()), n)).collect();
            for row in rows {
                let place = (bare(&row.site).to_owned(), row.user.clone());
                let there = at.get(&place).copied();
                let id = there.map_or_else(bruh_core::model::id, |n| all[n].id.clone());
                if let Err(why) = self.secrets.save(&key(&id), Some(row.password.reveal())) { skipped += 1; failed = Some(why); continue; }
                match there {
                    Some(n) => { if all[n].title.is_empty() { all[n].title = row.title; } done.updated += 1; }
                    None => { at.insert(place, all.len()); all.push(Login { id, site: row.site, user: row.user, title: row.title, created: now(), ..Login::default() }); done.added += 1; }
                }
            }
        })?;
        done.skipped = skipped;
        // Nothing at all came in: the keychain says why.
        match failed { Some(why) if done.added + done.updated == 0 => Err(why), _ => Ok(done) }
    }
}

/// To the trash of the system, from where it can be taken back. An export holds every password with nothing over it.
pub fn to_trash(path: &std::path::Path) -> Done<()> {
    let why = || t!("No pude llevarlo a la papelera.").to_owned();
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str().ok_or_else(why)?));
        NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).map_err(|_| why())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::{Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW}, core::PCWSTR};
        // The list of files ends with one more nothing.
        let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
        let mut work = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16, ..Default::default() };
        // SAFETY: both live until the call returns, and the list ends as it asks.
        if unsafe { SHFileOperationW(&mut work) } == 0 && !work.fAnyOperationsAborted.as_bool() { Ok(()) } else { Err(why()) }
    }
}
fn key(id: &str) -> String { format!("clave:{id}") }
fn now() -> i64 { chrono::Utc::now().timestamp() }
/// A file that is not there holds nothing; one that cannot be read is an error, so it is never written over.
fn read(path: &std::path::Path) -> Done<Vec<Login>> {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(t!("No pude leer la lista de contraseñas.").into()),
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| t!("No entiendo el archivo de contraseñas. No lo he cambiado.").into()),
    }
}

// MARK: Which site is which

fn home(url: &url::Url) -> bool { url.host_str().is_some_and(|h| h == "localhost" || h.ends_with(".localhost") || h == "127.0.0.1" || h == "[::1]") }
/// The site of a page where a password may be written: https, or this computer. With a name before the `@` it is no page of anyone.
pub fn site_of(page: &str) -> Option<String> {
    let url = url::Url::parse(page).ok()?;
    if !(url.scheme() == "https" || url.scheme() == "http" && home(&url)) || !url.username().is_empty() || url.password().is_some() { return None; }
    place(&url)
}
fn place(url: &url::Url) -> Option<String> {
    let host = url.host_str().filter(|h| !h.is_empty())?;
    Some(url.port().map_or_else(|| host.to_owned(), |port| format!("{host}:{port}")))
}
/// The site of an address as an export writes it, often without its scheme. Those of apps (`android://`) are of no page.
fn written(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.contains(char::is_whitespace) { return None; }
    let url = url::Url::parse(&if raw.contains("://") { raw.to_owned() } else { format!("https://{raw}") }).ok()?;
    if !matches!(url.scheme(), "http" | "https") || !url.host_str().is_some_and(|h| h.contains('.') || h.starts_with('[') || home(&url)) { return None; }
    place(&url)
}
/// Without its `www.`, which is the same place.
pub fn bare(site: &str) -> &str { site.strip_prefix("www.").filter(|rest| rest.contains('.')).unwrap_or(site) }
/// The very same host and port, with or without `www.`. Never by how it ends: `evil-github.com` is not `github.com`.
pub fn same(a: &str, b: &str) -> bool { bare(a) == bare(b) || matches!((here(a), here(b)), (Some(a), Some(b)) if a == b) }
/// The port of a site of this computer, by its name or by its number: it is the same place.
fn here(site: &str) -> Option<&str> { ["localhost", "127.0.0.1", "[::1]"].iter().find_map(|h| site.strip_prefix(h)).filter(|p| p.is_empty() || p.starts_with(':')) }

// MARK: The files of other keepers

struct Row { site: String, user: String, title: String, password: Secret }

/// The rows of a CSV. A field in quotes holds commas, line breaks and doubled quotes.
fn csv(text: &str) -> Done<Vec<Vec<String>>> {
    let mut rows = vec![];
    let (mut row, mut field, mut quoted) = (vec![], String::new(), false);
    let mut chars = text.strip_prefix('\u{feff}').unwrap_or(text).chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => { chars.next(); field.push('"'); }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' | '\r' if !quoted => {
                row.push(std::mem::take(&mut field));
                // An empty line is no row.
                if row.len() > 1 || !row[0].is_empty() { rows.push(std::mem::take(&mut row)); } else { row.clear(); }
                if rows.len() > MOST_ROWS + 1 { return Err(t!("Ese archivo tiene demasiadas filas.").into()); }
            }
            c => field.push(c),
        }
    }
    if quoted { return Err(t!("Ese CSV está cortado: unas comillas no se cierran.").into()); }
    if !field.is_empty() || !row.is_empty() { row.push(field); rows.push(row); }
    if rows.len() > MOST_ROWS + 1 { return Err(t!("Ese archivo tiene demasiadas filas.").into()); }
    Ok(rows)
}
/// The logins of an export of NordPass, 1Password, Apple Passwords, Chrome or Bitwarden, known by the names of its columns, and
/// how many rows were not one: cards, notes, identities, what has no password and what is of no web page.
fn entries(text: &str) -> Done<(Vec<Row>, usize)> {
    let mut rows = csv(text)?.into_iter();
    let head: Vec<String> = rows.next().unwrap_or_default().iter().map(|h| h.trim().to_lowercase()).collect();
    let column = |names: &[&str]| names.iter().find_map(|name| head.iter().position(|h| h == name));
    let (Some(url), Some(user), Some(password)) = (column(&["url", "login_uri", "website"]), column(&["username", "login_username"]), column(&["password", "login_password"])) else {
        return Err(t!("No reconozco ese archivo. Exporta un CSV desde Contraseñas de Apple, 1Password, NordPass, Chrome o Bitwarden.").into());
    };
    let (title, kind, archived, many) = (column(&["name", "title"]), column(&["type"]), column(&["archived"]), head[url] == "login_uri");
    let (mut out, mut skipped) = (vec![], 0);
    for row in rows {
        let at = |n: Option<usize>| n.and_then(|n| row.get(n)).map_or("", |v| v.as_str());
        let (name, secret) = (at(Some(user)).trim(), at(Some(password)));
        // An archived one is old, and would write over the one in use.
        let login = matches!(at(kind).trim().to_lowercase().as_str(), "" | "login" | "password") && !at(archived).trim().eq_ignore_ascii_case("true");
        // Bitwarden writes all the addresses of a login in one field.
        let site = if many { at(Some(url)).split(',').find_map(written) } else { written(at(Some(url))) };
        match site.filter(|_| login && !secret.is_empty() && secret.len() <= LONGEST && name.len() <= 320) {
            Some(site) => out.push(Row { site, user: name.to_owned(), title: at(title).trim().chars().take(120).collect(), password: Secret(secret.to_owned()) }),
            None => skipped += 1,
        }
    }
    Ok((out, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::Pretend;

    fn folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("bruh-accesos-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }
    fn file(folder: &std::path::Path, text: &str) -> PathBuf {
        let path = folder.join(format!("{}.csv", uuid::Uuid::new_v4().simple()));
        std::fs::write(&path, text).unwrap();
        path
    }
    fn read_all(text: &str) -> (Vec<(String, String, String, String)>, usize) {
        let (rows, skipped) = entries(text).ok().unwrap();
        (rows.into_iter().map(|r| (r.site, r.user, r.password.0, r.title)).collect(), skipped)
    }
    fn one(site: &str, user: &str, password: &str, title: &str) -> (String, String, String, String) { (site.into(), user.into(), password.into(), title.into()) }

    #[test]
    fn a_password_only_goes_to_its_very_host() {
        let saved = written("https://github.com/login").unwrap();
        for good in ["https://github.com/", "https://GitHub.com/login?a=1#b", "https://www.github.com/x", "https://github.com:443/"] {
            assert!(site_of(good).is_some_and(|s| same(&saved, &s)), "{good}");
        }
        for bad in ["http://github.com/", "https://evil-github.com/", "https://github.com.evil.com/", "https://github.com@evil.com/", "https://evil.com@github.com/",
            "https://gist.github.com/", "https://api.github.com/", "https://g\u{456}thub.com/", "https://xn--gthub-cua.com/", "https://github.com:8443/", "https://github.com./",
            "https://evil.com/?u=https://github.com", "https://evil.com\\@github.com/", "https://github.co/", "data:text/html,github.com", "about:blank", "file:///github.com", ""] {
            assert!(!site_of(bad).is_some_and(|s| same(&saved, &s)), "{bad}");
        }
        assert!(same("www.example.com", "example.com") && !same("www.com", "com") && !same("wwwexample.com", "example.com"));
    }
    #[test]
    fn this_computer_needs_no_https_and_each_port_is_its_own_site() {
        assert_eq!(site_of("http://localhost:3000/a").as_deref(), Some("localhost:3000"));
        assert_eq!(site_of("http://127.0.0.1/").as_deref(), Some("127.0.0.1"));
        assert_eq!(site_of("http://app.localhost:1/").as_deref(), Some("app.localhost:1"));
        assert!(!same(&site_of("http://localhost:3000/").unwrap(), &site_of("http://localhost:3001/").unwrap()));
        assert!(same("localhost:3000", "127.0.0.1:3000") && !same("localhost:3000", "127.0.0.1:3001") && !same("localhost:3000", "127.0.0.1.evil.com:3000"));
        for bad in ["http://localhost.evil.com/", "http://127.0.0.1.evil.com/", "http://192.168.1.1/"] { assert!(site_of(bad).is_none(), "{bad}"); }
        assert_eq!((written("github.com"), written("http://Example.com:80/x"), written("localhost:5173")), (Some("github.com".into()), Some("example.com".into()), Some("localhost:5173".into())));
        for bad in ["", "android://hash@com.app/", "hola", "mi banco", "ftp://example.com", "javascript:alert(1)"] { assert_eq!(written(bad), None, "{bad}"); }
    }
    #[test]
    fn a_field_in_quotes_holds_commas_lines_and_quotes() {
        let all = csv("\u{feff}a,b,c\r\n\"x,y\",\"dos\nlíneas\",\"di \"\"hola\"\"\"\r\n\r\n,,fin").unwrap();
        assert_eq!(all, vec![vec!["a", "b", "c"], vec!["x,y", "dos\nlíneas", "di \"hola\""], vec!["", "", "fin"]]);
        assert!(csv("a,b\n\"sin cerrar,1\n").is_err());
        assert!(csv(&"x\n".repeat(MOST_ROWS + 5)).is_err());
    }
    #[test]
    fn each_keeper_is_known_by_its_columns_and_only_logins_come_in() {
        let nord = "name,url,username,password,note,cardholdername,cardnumber,cvc,expirydate,zipcode,folder,full_name,phone_number,email,address1,address2,city,country,state,type\n\
            Uno,https://uno.test/in,ana,\"cla,ve\",,,,,,,,,,,,,,,,password\nTarjeta,,,,,Ana,4111,000,,,,,,,,,,,,credit_card\nNota,https://uno.test,x,y,texto,,,,,,,,,,,,,,,note\nVacía,https://dos.test,ana,,,,,,,,,,,,,,,,,password";
        assert_eq!(read_all(nord), (vec![one("uno.test", "ana", "cla,ve", "Uno")], 3));
        let onep = "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\nDos,dos.test,bo,p2,,false,false,,\nVieja,dos.test,bo,antigua,,false,true,,\nApp,android://x@com.y/,bo,p,,false,false,,";
        assert_eq!(read_all(onep), (vec![one("dos.test", "bo", "p2", "Dos")], 2));
        let apple = "Title,URL,Username,Password,Notes,OTPAuth\n\"tres.test (cy)\",https://www.tres.test/,cy,\"p\"\"3\",\"una nota\nlarga\",";
        assert_eq!(read_all(apple), (vec![one("www.tres.test", "cy", "p\"3", "tres.test (cy)")], 0));
        let chrome = "NAME,URL,UserName,PASSWORD,note\ncuatro,http://localhost:3000/,dé,ñ 4,";
        assert_eq!(read_all(chrome), (vec![one("localhost:3000", "dé", "ñ 4", "cuatro")], 0));
        let warden = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n,,login,Cinco,,,0,\"androidapp://x,https://cinco.test/a\",eva,p5,\n,,note,Secreto,esto,,0,,,,";
        assert_eq!(read_all(warden), (vec![one("cinco.test", "eva", "p5", "Cinco")], 1));
        for bad in ["", "a,b,c\n1,2,3", "url,username\nx.test,a"] { assert!(entries(bad).is_err(), "{bad}"); }
    }
    #[test]
    fn what_is_already_here_gets_the_new_password_and_keeps_its_leave() {
        let folder = folder();
        let secrets = Arc::new(Pretend::default());
        let all = Logins::at(&folder, secrets.clone());
        let first = file(&folder, "name,url,username,password,note\nUno,https://uno.test,ana,primera,\nDos,dos.test,bo,distinta,\nMal,,x,y,");
        assert_eq!(all.import(&first).unwrap(), Import { added: 2, updated: 0, skipped: 1 });
        let uno = all.of("https://uno.test/")[0].clone();
        assert_eq!((uno.agents, uno.used), (Leave::Never, None));
        assert!(all.lent("https://uno.test/").is_empty());
        all.allow(&uno.id, Leave::Ask).unwrap();
        all.used(&uno.id, "Vera").unwrap();
        let again = file(&folder, "name,url,username,password,note\nUno,https://www.uno.test/x,ana,segunda,\nUno,https://uno.test,ana,tercera,\nUno,https://uno.test,otra,p,");
        assert_eq!(all.import(&again).unwrap(), Import { added: 1, updated: 2, skipped: 0 });
        let kept = all.lent("https://uno.test/");
        assert_eq!((kept.len(), kept[0].id.clone(), kept[0].agents, kept[0].by.as_str()), (1, uno.id.clone(), Leave::Ask, "Vera"));
        assert_eq!(all.secret(&uno.id).unwrap().reveal(), "tercera");
        // Nothing of a password is in the file, and only this user reads it.
        let written = std::fs::read_to_string(folder.join("accesos.json")).unwrap();
        for password in ["primera", "segunda", "tercera", "distinta"] { assert!(!written.contains(password), "{password}"); }
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(folder.join("accesos.json")).unwrap().permissions().mode() & 0o777, 0o600); }
        all.remove(&uno.id).unwrap();
        assert!(all.secret(&uno.id).is_none() && !secrets.has(&format!("clave:{}", uno.id)) && all.all().len() == 2);
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn a_list_that_is_not_understood_is_never_written_over() {
        let folder = folder();
        std::fs::write(folder.join("accesos.json"), "roto").unwrap();
        let all = Logins::at(&folder, Arc::new(Pretend::default()));
        assert!(all.all().is_empty() && all.allow("x", Leave::Always).is_err());
        assert!(all.import(&file(&folder, "name,url,username,password\na,a.test,b,c")).is_err());
        assert_eq!(std::fs::read_to_string(folder.join("accesos.json")).unwrap(), "roto");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
