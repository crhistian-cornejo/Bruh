//! The screen of the computer, live: the little that is needed of RFB 3.8, the language of VNC, over the line of the machine.
use crate::{Done, machine::Machine};
use std::{io::{self, Read, Write}, process::Child, sync::{Arc, Mutex, atomic::{AtomicU8, Ordering}}, time::Duration};

/// Between two pictures. Nothing travels while the screen does not change.
const CALM: Duration = Duration::from_millis(40);
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News { Picture, Gone }
#[derive(Clone, Default)]
pub struct Frame { pub width: u32, pub height: u32, /** Blue, green, red and opaque. */ pub pixels: Vec<u8> }
type Out = Arc<Mutex<Box<dyn Write + Send>>>;
pub struct Screen { frame: Arc<Mutex<Frame>>, out: Out, buttons: AtomicU8, child: Option<Child> }

fn wrong(why: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, why.to_owned()) }
fn bytes<const N: usize>(from: &mut dyn Read) -> io::Result<[u8; N]> { let mut b = [0; N]; from.read_exact(&mut b)?; Ok(b) }
fn two(from: &mut dyn Read) -> io::Result<u16> { bytes(from).map(u16::from_be_bytes) }
fn four(from: &mut dyn Read) -> io::Result<u32> { bytes(from).map(u32::from_be_bytes) }
fn say(out: &Out, what: &[u8]) -> io::Result<()> { let mut out = out.lock().unwrap(); out.write_all(what)?; out.flush() }
fn blank(width: u32, height: u32) -> io::Result<Frame> {
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) { return Err(wrong("size")); }
    Ok(Frame { width, height, pixels: [0x1e, 0x1c, 0x1c, 0xff].repeat((width * height) as usize) })
}

fn greet(from: &mut dyn Read, out: &Out) -> io::Result<Frame> {
    if !bytes::<12>(from)?.starts_with(b"RFB 003.") { return Err(wrong("version")); }
    say(out, b"RFB 003.008\n")?;
    let mut kinds = vec![0; bytes::<1>(from)?[0] as usize];
    from.read_exact(&mut kinds)?;
    if !kinds.contains(&1) { return Err(wrong("security")); }
    say(out, &[1])?;
    if four(from)? != 0 { return Err(wrong("refused")); }
    // Shared with nobody else, but a second line while the first one closes must not be cut.
    say(out, &[1])?;
    let (width, height) = (two(from)?, two(from)?);
    bytes::<16>(from)?;
    let name = four(from)?;
    io::copy(&mut from.take(name.into()), &mut io::sink())?;
    // As the window paints it, so that nothing is converted: 32 bits, blue first.
    say(out, &[0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0])?;
    // Copies, plain pixels, and a screen that changes its size.
    say(out, &[&[2, 0, 0, 3][..], &1i32.to_be_bytes(), &0i32.to_be_bytes(), &(-223i32).to_be_bytes()].concat())?;
    blank(width.into(), height.into())
}
fn ask(out: &Out, new: bool, (w, h): (u32, u32)) -> io::Result<()> {
    let ([a, b], [c, d]) = ((w as u16).to_be_bytes(), (h as u16).to_be_bytes());
    say(out, &[3, u8::from(new), 0, 0, 0, 0, a, b, c, d])
}
/// One message. Whether the picture changed.
fn hear(from: &mut dyn Read, frame: &Mutex<Frame>) -> io::Result<bool> {
    match bytes::<1>(from)?[0] {
        0 => {
            bytes::<1>(from)?;
            for _ in 0..two(from)? {
                let [x, y, w, h] = [two(from)?, two(from)?, two(from)?, two(from)?].map(usize::from);
                let kind = four(from)? as i32;
                if kind == -223 { *frame.lock().unwrap() = blank(w as u32, h as u32)?; continue; }
                let wide = { let f = frame.lock().unwrap(); if x + w > f.width as usize || y + h > f.height as usize { return Err(wrong("outside")); } f.width as usize };
                match kind {
                    0 => {
                        let mut some = vec![0; w * h * 4];
                        from.read_exact(&mut some)?;
                        for p in some.chunks_exact_mut(4) { p[3] = 255; }
                        let mut f = frame.lock().unwrap();
                        if w > 0 { for (n, row) in some.chunks_exact(w * 4).enumerate() { let at = ((y + n) * wide + x) * 4; f.pixels[at..at + w * 4].copy_from_slice(row); } }
                    }
                    1 => {
                        let (fx, fy) = (two(from)? as usize, two(from)? as usize);
                        let mut f = frame.lock().unwrap();
                        if fx + w > wide || fy + h > f.height as usize { return Err(wrong("outside")); }
                        // From the end that is not written over yet.
                        let rows: Box<dyn Iterator<Item = usize>> = if fy < y { Box::new((0..h).rev()) } else { Box::new(0..h) };
                        for n in rows { let a = ((fy + n) * wide + fx) * 4; f.pixels.copy_within(a..a + w * 4, ((y + n) * wide + x) * 4); }
                    }
                    _ => return Err(wrong("encoding")),
                }
            }
            Ok(true)
        }
        1 => { bytes::<3>(from)?; let n = two(from)?; io::copy(&mut from.take(u64::from(n) * 6), &mut io::sink())?; Ok(false) }
        2 => Ok(false),
        // What is copied in there stays there.
        3 => { bytes::<3>(from)?; let n = four(from)?; io::copy(&mut from.take(n.into()), &mut io::sink())?; Ok(false) }
        _ => Err(wrong("message")),
    }
}

impl Screen {
    pub fn open(machine: &Machine, tell: impl Fn(News) + Send + 'static) -> Done<Screen> {
        let mut child = machine.line()?;
        let (from, to) = (child.stdout.take().ok_or("Sin línea")?, child.stdin.take().ok_or("Sin línea")?);
        let mut screen = Screen::over(io::BufReader::with_capacity(1 << 18, from), to, tell);
        screen.child = Some(child);
        Ok(screen)
    }
    fn over(mut from: impl Read + Send + 'static, to: impl Write + Send + 'static, tell: impl Fn(News) + Send + 'static) -> Screen {
        let (frame, out): (Arc<Mutex<Frame>>, Out) = (Arc::default(), Arc::new(Mutex::new(Box::new(to))));
        let (kept, back) = (frame.clone(), out.clone());
        std::thread::spawn(move || {
            let mut go = || -> io::Result<()> {
                *kept.lock().unwrap() = greet(&mut from, &back)?;
                let size = || { let f = kept.lock().unwrap(); (f.width, f.height) };
                ask(&back, false, size())?;
                loop { if hear(&mut from, &kept)? { tell(News::Picture); std::thread::sleep(CALM); ask(&back, true, size())?; } }
            };
            let _ = go();
            tell(News::Gone);
        });
        Screen { frame, out, buttons: AtomicU8::new(0), child: None }
    }
    /// The last picture. Nothing until the first one is there.
    pub fn frame(&self) -> Option<Frame> { Some(self.frame.lock().unwrap().clone()).filter(|f| f.width > 0) }
    /// The pointer, with the buttons that are down: 1 left, 2 middle, 4 right, 8 and 16 the wheel.
    pub fn point(&self, x: u32, y: u32, buttons: u8) {
        self.buttons.store(buttons, Ordering::Relaxed);
        let ([a, b], [c, d]) = ((x.min(65535) as u16).to_be_bytes(), (y.min(65535) as u16).to_be_bytes());
        let _ = say(&self.out, &[5, buttons, a, b, c, d]);
    }
    pub fn wheel(&self, x: u32, y: u32, down: bool) { let held = self.buttons.load(Ordering::Relaxed); self.point(x, y, held | if down { 16 } else { 8 }); self.point(x, y, held); }
    pub fn key(&self, sym: u32, down: bool) { let _ = say(&self.out, &[&[4, u8::from(down), 0, 0][..], &sym.to_be_bytes()].concat()); }
    pub fn press(&self, sym: u32) { self.key(sym, true); self.key(sym, false); }
    pub fn write(&self, words: &str) { for c in words.chars() { self.press(sym(c)); } }
}
impl Drop for Screen { fn drop(&mut self) { if let Some(mut child) = self.child.take() { let _ = child.kill(); std::thread::spawn(move || child.wait()); } } }

/// The number of a letter for the keyboard of X.
pub fn sym(c: char) -> u32 { match c { '\n' | '\r' => 0xff0d, '\t' => 0xff09, _ if (c as u32) < 0x100 => c as u32, _ => 0x0100_0000 | c as u32 } }
/// The keys that have a name.
pub fn named(key: &str) -> Option<u32> {
    Some(match key {
        "enter" => 0xff0d, "backspace" => 0xff08, "delete" => 0xffff, "tab" => 0xff09, "escape" => 0xff1b, "left" => 0xff51, "up" => 0xff52, "right" => 0xff53, "down" => 0xff54,
        "home" => 0xff50, "end" => 0xff57, "pageup" => 0xff55, "pagedown" => 0xff56, "space" => 0x20, _ => return None,
    })
}
pub const CONTROL: u32 = 0xffe3; pub const SHIFT: u32 = 0xffe1; pub const ALT: u32 = 0xffe9;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl Write for Sink { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.0.lock().unwrap().extend(b); Ok(b.len()) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }
    fn hello(w: u16, h: u16) -> Vec<u8> { [b"RFB 003.008\n".as_slice(), &[1, 1], &[0; 4], &w.to_be_bytes(), &h.to_be_bytes(), &[0; 16], &2u32.to_be_bytes(), b":1"].concat() }
    fn part(x: u16, y: u16, w: u16, h: u16, kind: i32, data: &[u8]) -> Vec<u8> { [&x.to_be_bytes()[..], &y.to_be_bytes(), &w.to_be_bytes(), &h.to_be_bytes(), &kind.to_be_bytes(), data].concat() }
    fn play(said: Vec<u8>) -> (Screen, Vec<News>, Sink) {
        let (sink, (say, hear)) = (Sink::default(), channel());
        let screen = Screen::over(io::Cursor::new(said), sink.clone(), move |n| { let _ = say.send(n); });
        let mut all = vec![];
        while let Ok(n) = hear.recv() { all.push(n); if n == News::Gone { break; } }
        (screen, all, sink)
    }
    #[test]
    fn it_paints_and_copies() {
        let raw = part(0, 0, 2, 1, 0, &[1, 2, 3, 0, 4, 5, 6, 0]);
        let copy = part(0, 1, 2, 1, 1, &[0, 0, 0, 0]);
        let (screen, news, sink) = play([hello(2, 2), vec![0, 0, 0, 2], raw, copy].concat());
        assert_eq!(news, [News::Picture, News::Gone]);
        assert_eq!(screen.frame().unwrap().pixels, [1, 2, 3, 255, 4, 5, 6, 255, 1, 2, 3, 255, 4, 5, 6, 255]);
        screen.point(258, 3, 1);
        assert!(sink.0.lock().unwrap().ends_with(&[5, 1, 1, 2, 0, 3]));
        screen.key(0xff0d, true);
        assert!(sink.0.lock().unwrap().ends_with(&[4, 1, 0, 0, 0, 0, 0xff, 0x0d]));
    }
    #[test]
    fn what_goes_out_of_the_screen_ends_the_line() {
        for bad in [part(1, 0, 2, 1, 0, &[0; 8]), part(0, 0, 1, 1, 1, &[0, 9, 0, 0]), part(0, 0, 1, 1, 7, &[])] { assert_eq!(play([hello(2, 2), vec![0, 0, 0, 1], bad].concat()).1, [News::Gone]); }
        assert_eq!(play(hello(0, 9000)).1, [News::Gone]);
        // With a password it is not the screen of Bruh.
        assert_eq!(play([b"RFB 003.008\n".as_slice(), &[1, 2]].concat()).1, [News::Gone]);
    }
    #[test]
    fn letters() { assert_eq!([sym('a'), sym('ñ'), sym('€'), sym('\n')], [0x61, 0xf1, 0x0100_20ac, 0xff0d]); }
}
