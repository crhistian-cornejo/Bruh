//! Says at once when a database is written, without asking every so often: the system wakes this thread, which otherwise sleeps.
//! What changed is for whoever listens to find out.
use std::{ffi::CString, os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::ffi::OsStrExt}, path::{Path, PathBuf}, sync::Arc};

/// It looks while it is kept.
pub struct Eye { path: PathBuf, queue: Arc<OwnedFd> }

/// The event that ends the thread.
const END: usize = 1;

fn event(ident: usize, filter: i16, flags: u16, fflags: u32) -> libc::kevent { libc::kevent { ident, filter, flags, fflags, data: 0, udata: std::ptr::null_mut() } }
fn tell(queue: &OwnedFd, change: libc::kevent) -> bool {
    // SAFETY: one change is read and nothing is written back.
    unsafe { libc::kevent(queue.as_raw_fd(), &change, 1, std::ptr::null_mut(), 0, std::ptr::null()) >= 0 }
}
/// Only to be told of it: neither its words are read nor its disk kept busy.
fn open(path: &Path) -> Option<OwnedFd> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: a path that ends in zero; what comes back is ours alone.
    let fd = unsafe { libc::open(path.as_ptr(), libc::O_EVTONLY | libc::O_CLOEXEC) };
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
}

impl Eye {
    /// `run` is called from its own thread each time the database at `path` or its log are written.
    pub fn on(path: &Path, run: impl Fn() + Send + 'static) -> Option<Eye> {
        // SAFETY: a new descriptor of ours, or a negative number.
        let queue = unsafe { let fd = libc::kqueue(); if fd < 0 { return None } OwnedFd::from_raw_fd(fd) };
        let queue = Arc::new(queue);
        if !tell(&queue, event(END, libc::EVFILT_USER, libc::EV_ADD | libc::EV_CLEAR, 0)) { return None }
        // The folder too: SQLite takes its log away and makes another.
        let all = [path.to_path_buf(), PathBuf::from(format!("{}-wal", path.display())), path.parent()?.to_path_buf()];
        let look = |queue: &OwnedFd, path: &Path| -> Option<OwnedFd> {
            let file = open(path)?;
            let what = libc::NOTE_WRITE | libc::NOTE_EXTEND | libc::NOTE_DELETE | libc::NOTE_RENAME;
            tell(queue, event(file.as_raw_fd() as usize, libc::EVFILT_VNODE, libc::EV_ADD | libc::EV_CLEAR, what)).then_some(file)
        };
        let mut open: Vec<Option<OwnedFd>> = all.iter().map(|p| look(&queue, p)).collect();
        open[0].as_ref()?;
        let mine = queue.clone();
        std::thread::Builder::new().name("bruh-mirada".into()).spawn(move || loop {
            let mut said = event(0, 0, 0, 0);
            // SAFETY: room for one event, and it waits as long as it takes.
            let count = unsafe { libc::kevent(mine.as_raw_fd(), std::ptr::null(), 0, &mut said, 1, std::ptr::null()) };
            if count < 0 { if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue } return }
            if count == 0 { continue }
            if said.filter == libc::EVFILT_USER { return }
            // One that went is looked for again, and so is one that was not there when the folder changes.
            for (file, path) in open.iter_mut().zip(&all) {
                let gone = said.fflags & (libc::NOTE_DELETE | libc::NOTE_RENAME) != 0 && file.as_ref().is_some_and(|f| f.as_raw_fd() as usize == said.ident);
                if gone { *file = None }
                if file.is_none() { *file = look(&mine, path) }
            }
            run();
        }).ok()?;
        Some(Eye { path: path.to_path_buf(), queue })
    }
    pub fn path(&self) -> &Path { &self.path }
}
impl Drop for Eye { fn drop(&mut self) { tell(&self.queue, event(END, libc::EVFILT_USER, 0, libc::NOTE_TRIGGER)); } }

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use super::*;

    #[test]
    fn it_says_so_when_it_is_written() {
        let folder = std::env::temp_dir().join(format!("bruh-mirada-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let (path, log) = (folder.join("a.db"), folder.join("a.db-wal"));
        std::fs::write(&path, b"x").unwrap();
        let (tell, told) = mpsc::channel();
        let eye = Eye::on(&path, move || { let _ = tell.send(()); }).unwrap();
        let heard = || { let first = told.recv_timeout(Duration::from_secs(3)).is_ok(); while told.recv_timeout(Duration::from_millis(80)).is_ok() {} first };
        // Its log is made later, written, taken away and made again.
        std::fs::write(&log, b"1").unwrap();
        assert!(heard());
        let add = || { use std::io::Write; std::fs::OpenOptions::new().append(true).open(&log).unwrap().write_all(b"2").unwrap() };
        add();
        assert!(heard());
        std::fs::remove_file(&log).unwrap();
        assert!(heard());
        std::fs::write(&log, b"1").unwrap();
        assert!(heard());
        add();
        assert!(heard());
        // Nothing written, nothing said; and let go of, it ends.
        assert!(told.recv_timeout(Duration::from_millis(150)).is_err());
        drop(eye);
        assert_eq!(told.recv_timeout(Duration::from_secs(3)), Err(mpsc::RecvTimeoutError::Disconnected));
        assert!(Eye::on(&folder.join("no.db"), || {}).is_none());
        let _ = std::fs::remove_dir_all(folder);
    }
}
