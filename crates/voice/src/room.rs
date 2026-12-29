//! Keeps the devices of a call open, and opens them again when the headphones or the speaker change.
use crate::line::Line;
use std::any::Any;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

/// Called when the sound goes to other devices.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// A microphone and a speaker. The tests bring one that makes no sound.
pub trait Device: Send + 'static {
    /// Asks for permission if it is needed and opens both. What it returns keeps them open, and closes them when dropped.
    fn open(&mut self, line: &Arc<Line>, changed: Changed) -> Result<Box<dyn Any>, String>;
}

enum Word {
    Changed,
    Stop,
}

pub(crate) struct Room {
    say: Sender<Word>,
    closed: Receiver<()>,
    line: Arc<Line>,
}

impl Room {
    /// `opened` says how the first attempt went and `lost` that later the sound could not go on. The devices live on this thread,
    /// because some of them cannot move to another.
    pub fn new(
        mut device: Box<dyn Device>,
        line: Arc<Line>,
        opened: impl FnOnce(Result<(), String>) + Send + 'static,
        lost: impl Fn(String) + Send + 'static,
    ) -> Self {
        let ((say, words), (close, closed)) = (channel(), channel());
        let (own, again) = (line.clone(), say.clone());
        let run = move || {
            let _close = close;
            let mut open = || {
                device.open(
                    &own,
                    Arc::new({
                        let again = again.clone();
                        move || drop(again.send(Word::Changed))
                    }),
                )
            };
            let mut held = match open() {
                Ok(held) => {
                    opened(Ok(()));
                    Some(held)
                }
                Err(why) => return opened(Err(why)),
            };
            while let Ok(Word::Changed) = words.recv() {
                // One change brings several notices.
                thread::sleep(Duration::from_millis(300));
                if words.try_iter().any(|word| matches!(word, Word::Stop)) {
                    break;
                }
                drop(held.take());
                match open() {
                    Ok(fresh) => held = Some(fresh),
                    Err(why) => return lost(why),
                }
            }
        };
        thread::Builder::new().name("bruh-audio".into()).spawn(run).expect("thread");
        Self { say, closed, line }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.line.close();
        let _ = self.say.send(Word::Stop);
        // The next call or the dictation may want the microphone at once. The dialog of the permission is not worth the wait.
        let _ = self.closed.recv_timeout(Duration::from_millis(600));
    }
}
