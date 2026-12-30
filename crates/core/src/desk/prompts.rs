//! Ephemeral per-thread inline prompt suggestion lifecycle on `Desk`.
//! Runs fast text-only generation on a background thread using `Desk::fast_snapshot`, caches per `(chat, item_id)`,
//! and automatically cancels/invalidates whenever a turn starts, rewinds, archives or is removed.
use super::*;
use crate::prompts::{Context, ThreadPrompts};

impl Desk {
    /// Triggers contextual inline prompt generation for `chat` if idle and not already cached for its last answer.
    pub fn suggest_prompts(self: &Arc<Self>, chat: &str) {
        if self.closed.load(Ordering::SeqCst) || std::env::var_os("BRUH_SCRIPT").is_some() {
            return;
        }
        let prepared = self.change(|s| {
            if s.live.contains_key(chat)
                || s.between.contains(chat)
                || s.approvals.iter().any(|a| a.chat == chat)
                || s.queue.get(chat).is_some_and(|q| !q.is_empty())
            {
                return None;
            }
            let c = s.chat(chat)?;
            if c.aside.is_some() || c.automation.is_some() {
                return None;
            }
            let last = c.items.last()?;
            let item_id = last.id.clone();
            let ctx = Context::from_chat(c)?;

            let mut old_hand = None;
            if let Some(prev) = s.prompts.get(chat) {
                if prev.item_id == item_id {
                    // Already loaded, in-flight, or dismissed/consumed for this turn.
                    return None;
                }
                old_hand = prev.hand.clone();
            }

            let rev = s.prompts.get(chat).map_or(0, |p| p.rev).wrapping_add(1);
            let hand = Arc::new(Hand::default());
            s.prompts.insert(
                chat.into(),
                ThreadPrompts {
                    item_id: item_id.clone(),
                    text: None,
                    loading: true,
                    dismissed: false,
                    rev,
                    hand: Some(hand.clone()),
                },
            );
            Some((item_id, rev, hand, old_hand, ctx))
        });

        let Some((item_id, rev, hand, old_hand, ctx)) = prepared else {
            return;
        };
        if let Some(old) = old_hand {
            old.stop();
        }
        let (desk, chat) = (self.clone(), chat.to_owned());
        std::thread::spawn(move || {
            let prompt = ctx.build_prompt();
            let raw = desk
                .fast_snapshot(&prompt, &hand, &mut |_, _, _| {})
                .map(|(_, _, text)| text);
            if hand.stopped() || desk.leaving() {
                return;
            }
            let next = raw
                .as_deref()
                .and_then(crate::prompts::parse)
                .or_else(|| crate::prompts::fallback(&ctx));
            desk.change(|s| {
                let valid = !s.live.contains_key(&chat)
                    && s.chat(&chat)
                        .and_then(|c| c.items.last())
                        .is_some_and(|i| i.id == item_id);
                let Some(entry) = s.prompts.get_mut(&chat) else {
                    return;
                };
                if entry.rev != rev {
                    return;
                }
                entry.loading = false;
                entry.hand = None;
                if valid {
                    entry.text = next;
                }
            });
        });
    }

    /// Dismisses or consumes the inline suggestion for the current turn of `chat` and cancels any in-flight generation.
    pub fn dismiss_prompts(&self, chat: &str) {
        let stop = self.change(|s| {
            let item_id = s
                .chat(chat)
                .and_then(|c| c.items.last())
                .map(|i| i.id.clone())
                .unwrap_or_default();
            let entry = s.prompts.entry(chat.into()).or_default();
            let hand = entry.hand.take();
            entry.item_id = item_id;
            entry.text = None;
            entry.loading = false;
            entry.dismissed = true;
            entry.rev = entry.rev.wrapping_add(1);
            hand
        });
        if let Some(hand) = stop {
            hand.stop();
        }
    }

    /// Cancels and removes cached suggestions for `chat` (called when a new turn begins, rewinds, or closes).
    pub(crate) fn clear_prompts(&self, chat: &str) {
        let stop = self.change(|s| s.prompts.remove(chat).and_then(|p| p.hand));
        if let Some(hand) = stop {
            hand.stop();
        }
    }

    /// Directly populates an inline suggestion for `chat` (used by tests and `--features puppet` visual scripts).
    pub fn set_prompt(&self, chat: &str, item_id: String, text: Option<String>) {
        let stop = self.change(|s| {
            let old = s.prompts.get_mut(chat).and_then(|p| p.hand.take());
            let rev = s.prompts.get(chat).map_or(0, |p| p.rev).wrapping_add(1);
            s.prompts.insert(
                chat.into(),
                ThreadPrompts {
                    item_id,
                    text,
                    loading: false,
                    dismissed: false,
                    rev,
                    hand: None,
                },
            );
            old
        });
        if let Some(hand) = stop {
            hand.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_can_be_set_dismissed_and_cleared_on_rewind() {
        let dir = std::env::temp_dir().join(format!("bruh-prompts-{}", id()));
        let desk = Desk::open(dir.clone(), HashMap::new());
        let chat = desk.start(New { title: "Demo".into(), ..New::default() });
        let ask = Item::mine("Ayúdame con auth.rs");
        let reply = Item::note("Actualicé auth.rs.", false);
        let reply_id = reply.id.clone();
        let ask_id = ask.id.clone();
        desk.edit(&chat, |c| c.items.extend([ask, reply]));

        desk.set_prompt(
            &chat,
            reply_id.clone(),
            Some("Corre los tests de auth.rs y valida tokens expirados".into()),
        );
        assert_eq!(
            desk.read(|s| s.prompts.get(&chat).and_then(|p| p.text.clone())).as_deref(),
            Some("Corre los tests de auth.rs y valida tokens expirados")
        );

        desk.dismiss_prompts(&chat);
        assert_eq!(
            desk.read(|s| s.prompts.get(&chat).map(|p| (p.dismissed, p.text.is_none(), p.loading))),
            Some((true, true, false))
        );

        // Rewinding invalidates cached suggestions for the thread.
        desk.rewind(&chat, &ask_id, false).unwrap();
        assert!(desk.read(|s| !s.prompts.contains_key(&chat)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
