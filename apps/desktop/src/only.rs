//! Only one Bruh for each folder of data: two of them would save over each other's conversations. The first holds a lock and
//! listens on this computer; one opened later asks it to show itself and leaves. All that can be asked of it is that.
use std::{fs::{File, OpenOptions}, io::Write, net::{Ipv4Addr, TcpListener, TcpStream}, path::Path, time::Duration};

pub struct Only { _lock: File, door: Option<TcpListener> }

/// Takes the folder, or tells whoever has it and gives nothing.
pub fn take(home: &Path) -> Option<Only> {
    let _ = std::fs::create_dir_all(home);
    // A folder that cannot be written has nothing to be lost: that is told elsewhere.
    let Ok(lock) = OpenOptions::new().create(true).truncate(false).write(true).open(home.join("abierto.lock")) else { return None };
    let at = home.join("abierto.port");
    // The one before may be closing: it gets a moment.
    for turn in 0..30 {
        if !matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
            let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
            if let Some(port) = door.as_ref().and_then(|d| d.local_addr().ok()) { let _ = std::fs::write(&at, port.port().to_string()); }
            return Some(Only { _lock: lock, door });
        }
        if turn % 5 == 0 && knock(&at) { return None; }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}
fn knock(at: &Path) -> bool {
    let Some(port) = std::fs::read_to_string(at).ok().and_then(|p| p.trim().parse::<u16>().ok()) else { return false };
    TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(200)).is_ok_and(|mut s| s.write_all(b"asoma").is_ok())
}
impl Only {
    /// Calls `asked` each time another one is opened. It waits without spending anything.
    pub fn listen(&mut self, asked: impl Fn() + Send + 'static) {
        let Some(door) = self.door.take() else { return };
        std::thread::spawn(move || for one in door.incoming() { if one.is_ok() { asked() } });
    }
}

#[cfg(test)]
mod tests {
    use super::take;
    #[test]
    fn the_second_one_asks_the_first_and_leaves() {
        let home = std::env::temp_dir().join(format!("bruh-only-{}", std::process::id()));
        let mut first = take(&home).unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        first.listen(move || { let _ = tell.send(()); });
        assert!(take(&home).is_none());
        assert!(told.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        drop(first);
        assert!(take(&home).is_some());
        let _ = std::fs::remove_dir_all(home);
    }
}
