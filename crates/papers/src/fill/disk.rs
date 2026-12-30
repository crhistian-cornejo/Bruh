//! The file on the disk: its zip with some parts changed, the copy of before and the swap of one for the other.
use crate::{Done, figures::hash, sheet::{UNFOLDED, xml::text}};
use std::{collections::HashMap, fs, io::{Cursor, Read, Write}, path::{Path, PathBuf}};
use zip::{ZipArchive, ZipWriter};

/// The same zip, in the same order, with some parts written again, or taken away with `None`. The others are copied as they are, without opening them.
pub(super) fn build(from: &[u8], changes: &HashMap<String, Option<String>>) -> Done<Vec<u8>> {
    let odd = |e: String| tf!("No pude preparar el archivo: {}", e);
    let mut zip = ZipArchive::new(Cursor::new(from)).map_err(|e| odd(e.to_string()))?;
    let mut out = ZipWriter::new(Cursor::new(Vec::with_capacity(from.len() + 4096)));
    for at in 0..zip.len() {
        let entry = zip.by_index_raw(at).map_err(|e| odd(e.to_string()))?;
        let name = entry.name().map(|n| n.into_owned()).unwrap_or_default();
        match changes.get(&name) {
            Some(None) => {}
            Some(Some(new)) => { let options = entry.options(); out.start_file(name, options).map_err(|e| odd(e.to_string()))?; out.write_all(new.as_bytes()).map_err(|e| odd(e.to_string()))?; }
            None => out.raw_copy_file(entry).map_err(|e| odd(e.to_string()))?,
        }
    }
    out.set_raw_comment(zip.comment().into()).map_err(|e| odd(e.to_string()))?;
    out.finish().map(Cursor::into_inner).map_err(|e| odd(e.to_string()))
}
/// Whether the new zip has the changes, and all the rest as it was and where it was.
pub(super) fn intact(old: &[u8], new: &[u8], changes: &HashMap<String, Option<String>>) -> bool {
    let list = |bytes: &[u8], skip: bool| -> Option<Vec<(Vec<u8>, u32, u64, u64, bool)>> {
        let mut zip = ZipArchive::new(Cursor::new(bytes)).ok()?;
        let mut out = vec![];
        for at in 0..zip.len() {
            let e = zip.by_index_raw(at).ok()?;
            let name = e.name().map(|n| n.into_owned()).unwrap_or_default();
            match changes.get(&name) { Some(None) if skip => {} Some(_) => out.push((e.name_raw().to_vec(), 0, 0, 0, true)), None => out.push((e.name_raw().to_vec(), e.crc32(), e.size(), e.compressed_size(), false)) }
        }
        Some(out)
    };
    let part = |name: &str| { let mut zip = ZipArchive::new(Cursor::new(new)).ok()?; let mut out = vec![]; zip.by_name(name).ok()?.take(UNFOLDED).read_to_end(&mut out).ok()?; text(out) };
    matches!((list(old, true), list(new, false)), (Some(a), Some(b)) if a == b) && changes.iter().all(|(name, new)| new.is_none() || part(name) == *new)
}

/// The mark Excel or LibreOffice leave beside a file while they have it open.
pub(super) fn locked(path: &Path) -> Done<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if path.with_file_name(format!("~${name}")).exists() { return Err(t!("Está abierto en Excel: ciérralo y vuelve a aplicar.").into()); }
    if path.with_file_name(format!(".~lock.{name}#")).exists() { return Err(t!("Está abierto en LibreOffice: ciérralo y vuelve a aplicar.").into()); }
    if fs::metadata(path).map_err(|_| t!("El archivo ya no está donde estaba."))?.permissions().readonly() { return Err(t!("El archivo está protegido contra escritura.").into()); }
    Ok(())
}
/// Writes the new one beside, looks at it with `check` and puts it in the place of the old one, if that is still `old`.
pub(super) fn swap(path: &Path, old: &[u8], new: &[u8], check: impl FnOnce(&Path) -> Done<()>) -> Done<()> {
    let odd = |e: std::io::Error| tf!("No pude guardar el archivo: {}", e);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // It ends as the other, since that is how it is known what it is.
    let beside = path.with_file_name(format!(".bruh-{}-{name}", std::process::id()));
    let work = || -> Done<()> {
        // A copy brings the permissions, and in a Mac also its labels.
        fs::copy(path, &beside).map_err(odd)?;
        let mut file = fs::OpenOptions::new().write(true).truncate(true).open(&beside).map_err(odd)?;
        file.write_all(new).and_then(|()| file.sync_all()).map_err(odd)?;
        drop(file);
        check(&beside)?;
        locked(path)?;
        if fs::read(path).map_err(odd)? != old { return Err(t!("El archivo cambió mientras se preparaba. Vuelve a aplicar.").into()); }
        fs::rename(&beside, path).map_err(odd)
    };
    let out = work();
    if out.is_err() { let _ = fs::remove_file(&beside); }
    out
}

/// Leaves a copy of how it was. Its name says what it was and what it became, to know later whether it can go back.
pub(super) fn keep(path: &Path, old: &[u8], new: &Path, folder: &Path) -> Done<PathBuf> {
    let odd = |e: std::io::Error| tf!("No pude guardar la copia de antes: {}", e);
    let (stem, end) = (path.file_stem().unwrap_or_default().to_string_lossy(), path.extension().unwrap_or_default().to_string_lossy());
    let copy = folder.join(format!("{stem}.{}.{}.{end}", hash(path)?, hash(new)?));
    fs::create_dir_all(folder).and_then(|()| fs::write(&copy, old)).map_err(odd)?;
    Ok(copy)
}
pub(super) fn back(path: &Path, saved: &Path) -> Done<()> {
    let path = &fs::canonicalize(path).map_err(|_| t!("El archivo ya no está donde estaba."))?;
    let gone = || t!("Ya no está la copia de antes.");
    let name = saved.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut parts = name.rsplit('.');
    let (Some(after), Some(before)) = (parts.next(), parts.next()) else { return Err(gone().into()) };
    if !saved.is_file() || hash(saved)? != before { return Err(gone().into()); }
    locked(path)?;
    if hash(path)? != after { return Err(t!("El archivo cambió después de guardarlo: si se deshace, se pierde lo nuevo.").into()); }
    let (old, new) = (fs::read(path).map_err(|e| e.to_string())?, fs::read(saved).map_err(|e| e.to_string())?);
    swap(path, &old, &new, |_| Ok(()))
}
