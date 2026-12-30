//! The name of a conversation that has just got a shorter one: its letters go wild from left to right and settle into the new
//! words, wherever that name is drawn. A name the user writes changes at once, since they already know it.
use crate::feel::{ease_in_out, mix};
use gpui::{prelude::*, *};
use std::{collections::HashMap, ops::Range, sync::{LazyLock, Mutex}, time::{Duration, Instant}};

const LASTS: Duration = Duration::from_millis(950);
/// How long each letter keeps turning before the next one, and how long it turns in all, as a part of the whole.
const BEAT: f32 = 0.045;
const WILD: f32 = 0.38;
/// The start of a long first message is all that was in sight of it.
const SEEN: usize = 44;
/// Narrow and wide ones in turn, so that the line does not breathe.
const SIGNS: &str = "aecnosruvxzhkdbpqgy#%&/=+*<>023456789";

static TURNING: LazyLock<Mutex<HashMap<String, (String, Instant)>>> = LazyLock::new(Mutex::default);

/// That conversation was called `old` until now.
pub fn from(id: &str, old: &str) {
    let mut all = TURNING.lock().unwrap();
    all.retain(|_, (_, at)| at.elapsed() < LASTS);
    all.insert(id.into(), (old.into(), Instant::now()));
}

/// The name as it goes now. Once it has settled it is only its words, and nothing asks for another frame.
pub fn name(id: &str, new: impl Into<SharedString>) -> Name { Name { id: id.to_owned(), new: new.into() } }
#[derive(IntoElement)]
pub struct Name { id: String, new: SharedString }
impl RenderOnce for Name {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let turn = TURNING.lock().unwrap().get(&self.id).cloned().map(|(old, at)| (old, at.elapsed().as_secs_f32() / LASTS.as_secs_f32()));
        let Some((old, t)) = turn.filter(|(_, t)| *t < 1.0 && !cx.reduce_motion()) else { return self.new.into_any_element() };
        window.request_animation_frame();
        let (text, wild) = turning(&old, &self.new, t);
        let light = HighlightStyle { fade_out: Some(0.5), ..HighlightStyle::default() };
        StyledText::new(text).with_highlights(wild.into_iter().map(|r| (r, light))).into_any_element()
    }
}

/// A word inside a line that changes for another now and then, the same way. Its place goes from the width of one to the width of
/// the other, so that the words at its sides slide instead of shaking with every letter.
#[derive(IntoElement)]
pub struct Word { pub id: &'static str, pub new: SharedString, pub size: f32, pub weight: FontWeight }
impl RenderOnce for Word {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let turn = TURNING.lock().unwrap().get(self.id).cloned().map(|(old, at)| (old, at.elapsed().as_secs_f32() / LASTS.as_secs_f32()));
        let Some((old, t)) = turn.filter(|(_, t)| *t < 1.0 && !cx.reduce_motion()) else { return self.new.into_any_element() };
        // The button that measures the names of the models does it at 12.
        let long = |text: &str| crate::typing::picker::wide(text, self.weight, window, cx) * self.size / 12.0;
        // Never less than what it says at this moment, or it would touch the words at its sides.
        let wide = mix(long(&old), long(&self.new), ease_in_out(t)).max(long(&turning(&old, &self.new, t).0));
        div().w(px(wide)).flex_none().flex().justify_center().whitespace_nowrap().child(name(self.id, self.new)).into_any_element()
    }
}

/// Any number from two, always the same one.
fn chance(a: usize, b: usize) -> usize {
    let mut n = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    n ^= n >> 29;
    n = n.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (n ^ (n >> 32)) as usize
}
fn wide(c: char) -> bool { c as u32 >= 0x2E80 }

/// The line at a moment from 0 to 1, and which parts of it are not letters of a name yet.
fn turning(old: &str, new: &str, t: f32) -> (String, Vec<Range<usize>>) {
    if t >= 1.0 { return (new.into(), vec![]); }
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().take(SEEN).collect(), new.chars().collect());
    // A name in Chinese turns among its own signs: Latin letters in their place would halve the line.
    let pool: Vec<char> = if new.iter().any(|c| wide(*c)) { new.iter().chain(&old).copied().filter(|c| wide(*c)).collect() } else { SIGNS.chars().collect() };
    let beat = (t / BEAT) as usize;
    let long = mix(old.len() as f32, new.len() as f32, ease_in_out((t / 0.8).min(1.0))).round() as usize;
    let count = long.max(1) as f32;
    let (mut text, mut wild) = (String::new(), Vec::<Range<usize>>::new());
    for i in 0..long {
        // The wave goes from the first letter to the last, with a little disorder.
        let ends = WILD + (1.0 - WILD) * (i as f32 / count) * 0.9 + (chance(i, 7) % 100) as f32 / 100.0 * 0.05;
        let (was, will) = (old.get(i).copied(), new.get(i).copied());
        let sign = if t >= ends { will } else if t < ends - WILD { was } else { None };
        match sign {
            Some(c) => text.push(c),
            // The gaps between words stay where they will be: they are what makes it look like words.
            None if will == Some(' ') => text.push(' '),
            None => {
                let from = text.len();
                text.push(pool[chance(i, beat + 1) % pool.len()]);
                match wild.last_mut() { Some(last) if last.end == from => last.end = text.len(), _ => wild.push(from..text.len()) }
            }
        }
    }
    (text, wild)
}

#[cfg(test)]
mod tests {
    use super::turning;
    const OLD: &str = "quiero que me ayudes a montar la portada del sitio con tres columnas y un vídeo";
    #[test]
    fn it_goes_from_one_name_to_the_other() {
        let new = "Portada del sitio";
        // It starts as it was, but for the first letters.
        assert!(turning(OLD, new, 0.0).0.ends_with(&OLD.chars().take(super::SEEN).collect::<String>()[10..]));
        assert_eq!(turning(OLD, new, 1.0), (new.into(), vec![]));
        // In the middle there is something of the new one, something wild and no more letters than before.
        let (middle, wild) = turning(OLD, new, 0.6);
        assert!(middle.starts_with("Por") && !wild.is_empty(), "{middle}");
        let long: Vec<usize> = (0..=20).map(|n| turning(OLD, new, n as f32 / 20.0).0.chars().count()).collect();
        assert!(long.windows(2).all(|w| w[1] <= w[0]) && long[20] == new.chars().count(), "{long:?}");
    }
    #[test]
    fn what_is_wild_is_always_a_piece_of_the_line() {
        for (old, new) in [("", "Nuevo"), ("Hola", ""), ("ayúdame con la canción", "Canción de otoño"), ("帮我做一个网站首页", "网站首页"), ("Corto", "Un nombre bastante más largo que el anterior")] {
            for n in 0..=100 {
                let (text, wild) = turning(old, new, n as f32 / 100.0);
                assert!(wild.iter().all(|r| text.get(r.clone()).is_some()), "{text}");
            }
        }
    }
}
