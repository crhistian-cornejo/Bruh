//! Gathers and cleans the pictures of the home that is named, and says what it took: `tidy <casa> [carpeta]`. It is for a
//! copy of a real home, to see what a cleaning does before the app does it: the home is always given, never guessed. With
//! a folder it then takes a picture of it there, which reads the folder and writes nothing in it.
use bruh_core::snapshot::{self, Album};
use std::{path::PathBuf, time::Instant};

fn main() {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let Some(home) = args.next() else { return eprintln!("tidy <casa> [carpeta]") };
    let began = Instant::now();
    match snapshot::tidy(&home, &[]) {
        Ok(t) => println!("{}", serde_json::json!({"before": t.before, "after": t.after, "freed": t.freed(), "seconds": began.elapsed().as_secs_f64()})),
        Err(why) => return eprintln!("{why}"),
    }
    let Some(folder) = args.next() else { return };
    let began = Instant::now();
    let picture = Album::open(&home, &folder).and_then(|album| album.take());
    println!("{}", serde_json::json!({"picture": picture, "seconds": began.elapsed().as_secs_f64()}));
}
