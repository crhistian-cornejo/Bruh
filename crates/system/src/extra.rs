//! Brings one of Bruh's programs that does not come with the installer (`bruh_core::extra`): it is asked for once, it is checked
//! against the sum Bruh has written inside, and only then is it unpacked and allowed to run.
use crate::Done;
use bruh_core::extra::Extra;
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, path::{Path, PathBuf}, sync::Mutex, time::Duration};

/// More than any of them weighs: what does not end is not kept.
const MOST: u64 = 64 << 20;

/// It is here when this ends. It waits for the network, so it is called away from the thread that draws; `hear` is told the hundredths.
pub fn bring(extra: &Extra, home: &Path, hear: &dyn Fn(u64)) -> Done<PathBuf> { with(extra, home, hear, &internet) }

type Get<'a> = &'a dyn Fn(&str, &mut dyn FnMut(&[u8]) -> Done<()>) -> Done<()>;
fn with(extra: &Extra, home: &Path, hear: &dyn Fn(u64), get: Get) -> Done<PathBuf> {
    // Two who want it at once: the second finds it already here.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if extra.current(home) && let Some(here) = extra.here(home) { return Ok(here); }
    let (Some(url), Some(sum), Some(own)) = (extra.url.filter(|_| extra.can()), extra.sum, extra.own(home)) else { return Err(t!("Esta copia de Bruh no trae el programa de WhatsApp. Instala Bruh de nuevo.").into()) };
    let size = extra.size.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let mut why = String::new();
    for n in 0..3 {
        if n > 0 { std::thread::sleep(Duration::from_millis(if cfg!(test) { 1 } else { 1200 * n })); }
        let (mut packed, mut told) = (Vec::with_capacity(size.min(MOST) as usize), 0);
        hear(0);
        let got = get(url, &mut |part| {
            packed.extend_from_slice(part);
            if packed.len() as u64 > MOST { return Err(t!("La descarga no llegó bien. Prueba otra vez.").into()); }
            // The last hundredth is for checking it and opening it.
            let part = if size > 0 { (packed.len() as u64 * 100 / size).min(99) } else { 0 };
            if part > told { told = part; hear(part); }
            Ok(())
        });
        match got {
            Err(e) => { why = e; continue }
            Ok(()) if !format!("{:x}", Sha256::digest(&packed)).eq_ignore_ascii_case(sum) => { why = t!("La descarga no llegó bien. Prueba otra vez.").into(); continue }
            Ok(()) => {}
        }
        put(&packed, &own).map_err(|e| tf!("No pude guardar el programa de WhatsApp: {e}", e = e))?;
        // The one before may still be running: where that keeps it from going, it goes the next time.
        for old in extra.older(home) { let _ = std::fs::remove_file(old); }
        hear(100);
        return Ok(own);
    }
    Err(why)
}
/// Unpacked beside its place and put there whole: half a program is never taken for one.
fn put(packed: &[u8], own: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(own.parent().unwrap_or(Path::new(".")))?;
    let half = own.with_extension("mitad");
    let made = (|| {
        let mut file = std::fs::File::create(&half)?;
        std::io::copy(&mut flate2::read::GzDecoder::new(packed).take(MOST * 4), &mut file)?;
        file.flush()?;
        file.sync_all()?;
        #[cfg(unix)]
        std::fs::set_permissions(&half, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        drop(file);
        std::fs::rename(&half, own)
    })();
    if made.is_err() { let _ = std::fs::remove_file(&half); }
    made
}
fn internet(url: &str, take: &mut dyn FnMut(&[u8]) -> Done<()>) -> Done<()> {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(30))).timeout_recv_body(Some(Duration::from_secs(600)))
        .https_only(true).tls_config(tls).build().into();
    let lost = || t!("No hay conexión.").to_owned();
    let mut answer = agent.get(url).call().map_err(|e| match e { ureq::Error::StatusCode(n) => tf!("El programa de WhatsApp no está donde debía ({n}).", n = n), ureq::Error::Timeout(_) => t!("Se acabó el tiempo.").into(), _ => lost() })?;
    let (mut read, mut part) = (answer.body_mut().as_reader(), vec![0; 64 << 10]);
    loop { match read.read(&mut part) { Ok(0) => return Ok(()), Ok(n) => take(&part[..n])?, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => return Err(lost()) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    fn packed(words: &[u8]) -> Vec<u8> { let mut w = flate2::write::GzEncoder::new(vec![], flate2::Compression::best()); w.write_all(words).unwrap(); w.finish().unwrap() }
    fn made(name: &str, bytes: &[u8]) -> (Extra, PathBuf) {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        let extra = Extra { name: "linea", url: Some("https://ejemplo.test/linea.gz"), sum: Some(leak(format!("{:x}", Sha256::digest(bytes)))), size: Some(leak(bytes.len().to_string())) };
        (extra, std::env::temp_dir().join(format!("bruh-trae-{name}-{}", std::process::id())))
    }
    #[test]
    fn it_comes_whole_after_a_cut_and_is_not_asked_for_twice() {
        let good = packed(b"#!/bin/sh\necho hola\n");
        let (extra, home) = made("bien", &good);
        std::fs::create_dir_all(Extra::folder(&home)).unwrap();
        std::fs::write(Extra::folder(&home).join(format!("linea-ffffffffffffffff{}", std::env::consts::EXE_SUFFIX)), "vieja").unwrap();
        let (tries, heard) = (RefCell::new(0), RefCell::new(vec![]));
        let get = |_: &str, take: &mut dyn FnMut(&[u8]) -> Done<()>| { *tries.borrow_mut() += 1; let (a, b) = good.split_at(good.len() / 2); take(a)?; if *tries.borrow() == 1 { return Err("cortada".into()); } take(b) };
        let here = with(&extra, &home, &|n| heard.borrow_mut().push(n), &get).unwrap();
        assert_eq!(std::fs::read(&here).unwrap(), b"#!/bin/sh\necho hola\n");
        assert_eq!((*tries.borrow(), heard.borrow().last().copied(), extra.older(&home).len()), (2, Some(100), 0));
        #[cfg(unix)]
        assert_eq!(std::process::Command::new(&here).output().unwrap().stdout, b"hola\n");
        assert_eq!(with(&extra, &home, &|_| {}, &get).unwrap(), here);
        assert_eq!(*tries.borrow(), 2);
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn another_one_is_never_kept() {
        let (extra, home) = made("otro", &packed(b"el bueno"));
        let other = packed(b"el malo");
        assert!(with(&extra, &home, &|_| {}, &|_, take| take(&other)).unwrap_err().contains("no llegó bien"));
        assert!(with(&extra, &home, &|_| {}, &|_, _| Err("sin red".into())).unwrap_err().contains("sin red"));
        assert!(extra.here(&home).is_none() && std::fs::read_dir(Extra::folder(&home)).map_or(0, |d| d.count()) == 0);
        let _ = std::fs::remove_dir_all(home);
    }
}
