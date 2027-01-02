//! The copies a conversation works in, comparing them and putting them away.
use super::*;

impl Desk {
    /// The same message to several models, each in a copy of its own.
    pub fn compare(self: &Arc<Self>, project: &str, words: &str, engines: &[Engine], access: Access) -> Done<Vec<String>> {
        if engines.len() < 2 { return Err(t!("Elige al menos dos modelos.").into()); }
        if worktree::answer("can", &json!({"folder": project}))? != true { return Err(t!("Para comparar, el proyecto tiene que estar en git y tener una confirmación.").into()); }
        let group = id();
        let all: Vec<String> = engines.iter().map(|e| self.start(New { project: Some(project.into()), engine: e.clone(), access, apart: true, group: Some(group.clone()), title: title(words), ..New::default() })).collect();
        for chat in &all { self.begin(chat, words, false, false); }
        Ok(all)
    }
    /// Puts in the project what the copy changed, and takes the copy away: its folder and its branch. The conversation, if it
    /// goes on, does so in the folder of the project.
    pub fn bring(&self, chat: &str) -> Done<usize> {
        let c = self.still(chat)?;
        let copy = c.copy.clone().ok_or(t!("Esta conversación no trabaja en una copia."))?;
        let project = Path::new(&copy.project);
        let album = self.album(project);
        let before = album.as_ref().and_then(|a| a.take().ok());
        let mut ask = json!(copy);
        ask["op"] = json!("bring");
        let done = worktree::answer("bring", &ask)?;
        let files = done["files"].as_u64().unwrap_or(0) as usize;
        if files == 0 {
            let mut c = c;
            if let Some(copy) = &mut c.copy { copy.from = text(&done, "from").into(); }
            self.clear_copy(&c, done["joined"] == true)?;
            return Ok(0);
        }
        let changes = album.zip(before).and_then(|(a, before)| { let after = a.take().ok()?; let files = a.between(&before, &after).ok()?; Some(Changes { folder: copy.project.clone(), before, after, files, ..Changes::default() }) });
        self.edit(chat, |c| {
            if let Some(copy) = &mut c.copy { copy.from = text(&done, "from").into(); }
            let commits: String = done["commits"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|t| format!("\n- {t}")).collect();
            let note = Item { auto: true, changes, ..Item::note(&format!("{}{}{commits}", tf!("Traje {} al proyecto.", counted(files)), if commits.is_empty() { "" } else { "\n" }), false) };
            for s in &mut c.sessions { s.last = note.id.clone(); }
            c.items.push(note);
        });
        // What was brought is safe already: a copy that cannot go says why and stays.
        if let Some(c) = self.read(|s| s.chat(chat).cloned()) { if let Err(why) = self.clear_copy(&c, true) { self.edit(chat, |c| c.ship.problem = why); } }
        Ok(files)
    }
    /// Goes to a branch or a worktree of the project, or back to the folder of the user. Without a copy, it is the folder.
    pub fn reach(&self, project: &str, spot: &Spot) -> Done<Option<Copy>> {
        let switch = |name: &str, remote: bool| {
            self.idle(Path::new(project))?;
            git::answer("switch", &json!({"folder": project, "branch": name, "remote": remote})).map(|_| None)
        };
        let root = match spot { Spot::Folder => return Ok(None), Spot::Branch(name) => return switch(name, false), Spot::Remote(name) => return switch(name, true), Spot::Tree(root) => root };
        // Another conversation may know it: what it was given at its birth is only written there.
        let (used, left) = self.read(|s| {
            let of = |c: &&Copy| c.root == *root && c.project == project && Path::new(&c.path).is_dir();
            (s.chats.iter().filter_map(|c| c.copy.as_ref()).find(of).cloned(), s.chats.iter().flat_map(|c| &c.left).find(of).cloned())
        });
        if let Some(copy) = used { return Ok(Some(Copy { borrowed: true, ..copy })); }
        if let Some(copy) = left { return Ok(Some(copy)); }
        let made = worktree::answer("adopt", &json!({"folder": project, "root": root, "home": std::env::var("BRUH_NATIVE_COPIES").unwrap_or_default()}))?;
        serde_json::from_value(made).map(Some).map_err(|e| e.to_string())
    }
    /// Moves a conversation there. The copy it leaves goes away when nothing was done in it, and stays with its work otherwise.
    pub fn go(&self, chat: &str, spot: &Spot) -> Done<()> {
        let c = self.still(chat)?;
        let project = c.project.clone().ok_or(t!("Esta conversación no tiene un proyecto."))?;
        if let (Some(copy), Spot::Tree(root)) = (&c.copy, spot) { if copy.root == *root { return Ok(()); } }
        let next = self.reach(&project, spot)?;
        let mut kept = None;
        if let Some(old) = c.copy.clone().filter(|o| !o.borrowed) {
            if !self.shared(&old.root, chat) && worktree::untouched(&json!(old)) && worktree::answer("remove", &json!(old)).is_ok() { self.gone_copy(&old.root); }
            else { kept = Some(old); }
        }
        self.change(|s| {
            // Whoever works in it keeps it.
            if let Some(next) = &next {
                s.touched += 1;
                let mut touched_ids = Vec::new();
                for c in &mut s.chats {
                    let had = c.left.len();
                    c.left.retain(|l| l.root != next.root);
                    if c.left.len() != had {
                        s.dirty.insert(c.id.clone());
                        touched_ids.push(c.id.clone());
                    }
                }
                for id in touched_ids { s.bump_rev(&id); }
            }
            if let Some(c) = s.chat_mut(chat) {
                c.left.extend(kept);
                (c.copy, c.apart, c.base, c.ship) = (next, false, String::new(), Ship::default());
            }
        });
        Ok(())
    }
    /// Whether another conversation works in that copy too.
    pub(super) fn shared(&self, root: &str, chat: &str) -> bool { self.read(|s| s.chats.iter().any(|c| c.id != chat && c.copy.as_ref().is_some_and(|k| k.root == root))) }
    /// Takes away a copy that has nothing of its own left. Not the one of the conversation this one is beside, nor one in use.
    pub(super) fn clear_copy(&self, c: &Chat, brought: bool) -> Done<()> {
        let Some(copy) = &c.copy else { return Ok(()) };
        if c.aside.is_some() || copy.borrowed || self.busy(&copy.root) { return Ok(()); }
        let mut ask = json!(copy);
        ask["brought"] = json!(brought);
        worktree::answer("remove", &ask)?;
        self.gone_copy(&copy.root);
        Ok(())
    }
    /// The branch of a copy takes the name of its conversation, which a model gives it once it knows what it is about: the first words
    /// of a message seldom say it. Only at the end of its first turn, before anything goes by that name.
    pub fn christen(&self, chat: &str) {
        let Some((title, copy)) = self.read(|s| s.chat(chat).filter(|c| c.named && !s.live.contains_key(&c.id) && c.items.iter().filter(|i| i.mine && !i.steered).count() == 1).and_then(|c| Some((c.title.clone(), c.copy.clone()?)))) else { return };
        let Some(new) = worktree::rename(&json!(copy), &title) else { return };
        let all: Vec<String> = self.read(|s| s.chats.iter().filter(|c| c.copy.iter().chain(&c.left).any(|k| k.root == copy.root)).map(|c| c.id.clone()).collect());
        for id in all { self.edit(&id, |c| for k in c.copy.iter_mut().chain(&mut c.left).filter(|k| k.root == copy.root) { if k.was.is_empty() { k.was = std::mem::take(&mut k.branch); } k.branch = new.clone(); }); }
    }
    /// What a model that was told another name of its branch hears, once.
    pub(super) fn new_branch(&self, chat: &str) -> Option<String> {
        let k = self.read(|s| s.chat(chat).and_then(|c| c.copy.clone())).filter(|k| !k.was.is_empty())?;
        self.edit(chat, |c| if let Some(k) = &mut c.copy { k.was.clear(); });
        Some(format!("Tu rama se llama ahora {} (antes {}). La carpeta es la misma.", k.branch, k.was))
    }
    /// What a model that went back hears, once: its words are gone and its files are not.
    pub(super) fn left_behind(&self, chat: &str) -> Option<String> {
        const MOST: usize = 30;
        let all = self.read(|s| s.chat(chat).map(|c| c.stayed.clone())).filter(|all| !all.is_empty())?;
        self.edit(chat, |c| c.stayed.clear());
        let more = all.len().saturating_sub(MOST);
        Some(format!("El usuario volvió a un punto anterior de la conversación y dejó los archivos como estaban: siguen con los cambios que hiciste después de ese punto, aunque ya no los veas aquí. Míralos antes de editar. Son: {}{}.", all[..all.len().min(MOST)].join(", "), if more > 0 { format!(" y {more} más") } else { String::new() }))
    }
    /// Whether somebody is working in it right now: a conversation, or an agent that was called from one.
    pub(super) fn busy(&self, root: &str) -> bool {
        self.read(|s| s.chats.iter().any(|c| s.live.contains_key(&c.id) && c.copy.as_ref().is_some_and(|k| k.root == root)) || s.crew.live.values().any(|r| r.folder().starts_with(root)))
    }
    /// A copy that is not there any more: whoever worked in it goes on in the folder of the project. Another copy is only made when
    /// it is asked for, so no branch comes up by itself.
    pub(super) fn gone_copy(&self, root: &str) {
        let all: Vec<String> = self.read(|s| s.chats.iter().filter(|c| c.left.iter().chain(&c.copy).any(|k| k.root == root)).map(|c| c.id.clone()).collect());
        for id in all {
            self.edit(&id, |c| {
                c.left.retain(|k| k.root != root);
                if let Some(old) = c.copy.take_if(|k| k.root == root) { c.sessions.retain(|s| s.folder != old.path); (c.apart, c.ship) = (false, Ship::default()); }
            });
        }
    }
    /// The one the user prefers goes to the project, and the copies of the others go away. Their conversations stay.
    pub fn keep(&self, chat: &str) -> Done<usize> {
        let group = self.still(chat)?.group.ok_or(t!("No se está comparando."))?;
        let others: Vec<String> = self.read(|s| s.chats.iter().filter(|c| c.group.as_ref() == Some(&group) && c.id != chat).map(|c| c.id.clone()).collect());
        if self.read(|s| others.iter().any(|o| s.live.contains_key(o))) { return Err(t!("Todavía hay modelos trabajando. Espera o deténlos.").into()); }
        let files = self.bring(chat)?;
        for other in others { let _ = self.drop_copy(&other, true); }
        for id in self.read(|s| s.chats.iter().filter(|c| c.group.as_ref() == Some(&group)).map(|c| c.id.clone()).collect::<Vec<_>>()) { self.edit(&id, |c| c.group = None); }
        Ok(files)
    }
    /// Takes the copy away. Without `force` it refuses when there is work that is nowhere else.
    pub fn drop_copy(&self, chat: &str, force: bool) -> Done<()> {
        let c = self.still(chat)?;
        let Some(copy) = c.copy else { return Ok(()) };
        // One that is not its own is only left.
        if copy.borrowed { return self.go(chat, &Spot::Folder); }
        if self.busy(&copy.root) { return Err(t!("Otra conversación está trabajando en esa copia. Espera a que termine.").into()); }
        self.throw(&copy, force)
    }
    pub(super) fn throw(&self, copy: &Copy, force: bool) -> Done<()> {
        let mut ask = json!(copy);
        ask["force"] = json!(force);
        worktree::answer("remove", &ask)?;
        self.gone_copy(&copy.root);
        Ok(())
    }
    /// Whether it was not erased because it has work that is nowhere else, which takes being asked for twice.
    pub fn risky(why: &str) -> bool { why.contains("cambios") || why == bruh_lang::tr("La copia tiene cambios que no están en el proyecto.") }
    pub fn delete(&self, chat: &str, force: bool) -> Done<()> {
        let c = self.still(chat)?;
        clients::forget(&c.sessions);
        // A question beside another works in the copy of that one, which is not its own to take away.
        if c.aside.is_none() {
            self.drop_asides(chat)?;
            for copy in c.left.iter().chain(&c.copy).filter(|k| !k.borrowed) {
                // Another conversation that works in it stays with it.
                let heir = self.read(|s| s.chats.iter().find(|o| o.id != chat && o.copy.as_ref().is_some_and(|k| k.root == copy.root)).map(|o| o.id.clone()));
                match heir { Some(o) => self.edit(&o, |o| if let Some(k) = &mut o.copy { k.borrowed = false; }), None => self.throw(copy, force)? }
            }
        }
        self.drop_jobs(chat);
        self.cancel_quick(chat);
        self.clear_prompts(chat);
        self.drop_versions(chat);
        self.release_claims_of(chat);
        self.change(|s| { s.touched += 1; s.bump_rev(chat); s.chats.retain(|c| c.id != chat); s.crew.leave(chat); s.queue.remove(chat); s.adding.remove(chat); s.back.remove(chat); s.dirty.remove(chat); s.gone.push(chat.into()); });
        Ok(())
    }

    /// Optimizes and compresses a conversation into `archivadas/<id>.json.gz`, freeing memory and disk space while keeping it
    /// ready to restore cleanly with `unarchive`.
    pub fn archive(&self, chat: &str, force: bool) -> Done<Archived> {
        self.archive_inner(chat, force, false)
    }

    /// Automatically archives an idle conversation only if it has no live jobs, pending continuations, or unsaved worktree changes.
    pub fn auto_archive(&self, chat: &str) -> Done<Archived> {
        self.archive_inner(chat, false, true)
    }

    pub(super) fn archive_inner(&self, chat: &str, force: bool, auto: bool) -> Done<Archived> {
        let _turn = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        let (c, asides, aside_ids, chat_revs, owned_copies) = self.read(|s| -> Done<_> {
            if s.live.contains_key(chat) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
            let c = s.chat(chat).cloned().ok_or_else(|| t!("Esa conversación ya no está.").to_owned())?;
            if c.aside.is_some() { return Err(t!("No se puede archivar una pregunta al margen.").into()); }
            if auto && !s.can_auto_archive(chat) {
                return Err(t!("La conversación tiene actividad pendiente.").into());
            }
            let aside_ids: Vec<String> = s.asides(chat).map(|a| a.id.clone()).collect();
            let mut asides = Vec::with_capacity(aside_ids.len());
            for id in &aside_ids {
                if s.live.contains_key(id) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
                asides.push(s.chat(id).cloned().ok_or_else(|| t!("Esa conversación ya no está.").to_owned())?);
            }
            let mut revs = Vec::with_capacity(1 + aside_ids.len());
            revs.push((c.id.clone(), s.rev_of(&c.id)));
            for id in &aside_ids { revs.push((id.clone(), s.rev_of(id))); }
            let copies: Vec<Copy> = c.left.iter().chain(&c.copy).filter(|k| !k.borrowed).cloned().collect();
            Ok((c, asides, aside_ids, revs, copies))
        })?;

        // Non-destructive worktree preflight across all owned copies before packing or mutating anything.
        for copy in &owned_copies {
            let has_heir = self.read(|s| s.chats.iter().any(|o| o.id != chat && !aside_ids.contains(&o.id) && o.copy.as_ref().is_some_and(|k| k.root == copy.root)));
            if !has_heir {
                if self.busy(&copy.root) {
                    return Err(t!("Otra conversación está trabajando en esa copia. Espera a que termine.").into());
                }
                let mut ask = json!(copy);
                ask["force"] = json!(force);
                worktree::can_remove(&ask)?;
            }
        }

        // Prepare and validate the compressed `.json.gz` bundle BEFORE any destructive cleanup (`drop_jobs`, worktrees, `chats/*.json`).
        let mut c_clean = c;
        (c_clean.copy, c_clean.left) = (None, vec![]);
        // Put away it rests: opened again some day, it does not go to work by itself. What was not sent goes with it.
        c_clean.wake = None;
        if let Some(g) = c_clean.goal.as_mut().filter(|g| matches!(g.state, goal::State::Active | goal::State::Waiting)) { (g.state, g.until) = (goal::State::Paused, None); }
        c_clean.held = self.read(|s| [&s.adding, &s.queue, &s.back].into_iter().filter_map(|all| all.get(chat)).flatten().filter(|e| !e.id.is_empty()).cloned().collect());
        let mut asides_clean = asides;
        for a in &mut asides_clean { (a.copy, a.left) = (None, vec![]); }
        let expected_items = c_clean.items.len();
        let expected_aside_ids: Vec<String> = asides_clean.iter().map(|a| a.id.clone()).collect();
        let packed = archive::pack(&self.home, c_clean, asides_clean)?;
        let verified = archive::unpack(&self.home, &packed.id).and_then(|bundle| {
            if bundle.chat.id != chat || bundle.chat.items.len() != expected_items {
                return Err(t!("No pude verificar la conversación archivada.").into());
            }
            let got_asides: Vec<&str> = bundle.asides.iter().map(|a| a.id.as_str()).collect();
            if got_asides.len() != expected_aside_ids.len() || !expected_aside_ids.iter().zip(got_asides).all(|(a, b)| a == b) {
                return Err(t!("No pude verificar la conversación archivada.").into());
            }
            Ok(())
        });
        if let Err(why) = verified {
            let _ = archive::remove(&self.home, &packed.id);
            return Err(why);
        }

        // Re-verify under lock that the chat and its asides did not change while packing.
        let unchanged = self.read(|s| {
            if s.live.contains_key(chat) || s.chat(chat).is_none() { return false; }
            if auto && !s.can_auto_archive(chat) { return false; }
            let now_asides: Vec<String> = s.asides(chat).map(|a| a.id.clone()).collect();
            if now_asides != aside_ids { return false; }
            if aside_ids.iter().any(|id| s.live.contains_key(id)) { return false; }
            chat_revs.iter().all(|(id, rev)| s.rev_of(id) == *rev)
        });
        if !unchanged {
            let _ = archive::remove(&self.home, &packed.id);
            return Err(t!("La conversación cambió mientras se archivaba.").into());
        }

        // Now that `.json.gz` is safely written and validated, release or hand off worktrees.
        let mut heirs = Vec::new();
        let mut to_throw = Vec::new();
        for copy in &owned_copies {
            let heir = self.read(|s| s.chats.iter().find(|o| o.id != chat && !aside_ids.contains(&o.id) && o.copy.as_ref().is_some_and(|k| k.root == copy.root)).map(|o| o.id.clone()));
            match heir {
                Some(o) => heirs.push((o, copy.root.clone())),
                None => to_throw.push(copy.clone()),
            }
        }
        for copy in &to_throw {
            if self.busy(&copy.root) {
                let _ = archive::remove(&self.home, &packed.id);
                return Err(t!("Otra conversación está trabajando en esa copia. Espera a que termine.").into());
            }
            if let Err(why) = self.throw(copy, force) {
                let _ = archive::remove(&self.home, &packed.id);
                return Err(why);
            }
        }
        for (heir, root) in heirs {
            self.edit(&heir, |o| if let Some(k) = &mut o.copy { if k.root == root { k.borrowed = false; } });
        }

        self.drop_jobs(chat);
        self.cancel_quick(chat);
        self.clear_prompts(chat);
        self.release_claims_of(chat);
        for id in &aside_ids { self.drop_jobs(id); self.cancel_quick(id); self.clear_prompts(id); }

        let index = self.change(|s| {
            s.touched += 1;
            s.chats.retain(|x| x.id != chat && !aside_ids.contains(&x.id));
            for id in std::iter::once(chat).chain(aside_ids.iter().map(String::as_str)) {
                s.bump_rev(id);
                s.queue.remove(id);
                s.adding.remove(id);
                s.quick.remove(id);
                s.back.remove(id);
                s.dirty.remove(id);
                s.cuts.remove(id);
                s.todos.remove(id);
                s.handed.remove(id);
                s.offers.remove(id);
                s.compact_fails.remove(id);
                s.only_look.remove(id);
                s.said.remove(id);
                s.unready.remove(id);
                s.gone.retain(|g| g != id);
            }
            s.pace.wakes.retain(|w| w.who != chat);
            let archived = Arc::make_mut(&mut s.archived);
            archived.retain(|a| a.id != packed.id);
            archived.insert(0, packed.clone());
            archived.sort_by(|a, b| b.archived_at.total_cmp(&a.archived_at));
            s.archived_version = s.archived_version.wrapping_add(1);
            s.archived.clone()
        });
        // Persist index (with protected snapshot IDs) before deleting the uncompressed JSON files.
        let _ = archive::save_index(&self.home, &index);
        for id in std::iter::once(chat).chain(aside_ids.iter().map(String::as_str)) {
            if store::remove(&self.home.join("chats").join(format!("{id}.json"))).is_err() {
                self.quietly(|s| if !s.gone.iter().any(|g| g == id) { s.gone.push(id.to_owned()); });
            }
        }
        Ok(packed)
    }

    /// Restores an archived conversation back into `chats/` and active memory.
    pub fn unarchive(&self, id: &str) -> Done<String> {
        let _turn = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        let mut bundle = archive::unpack(&self.home, id)?;
        let chat_id = bundle.chat.id.clone();
        // Write restored JSON files first so a crash mid-unarchive never loses the conversation.
        let mut written = Vec::with_capacity(1 + bundle.asides.len());
        let main_path = self.home.join("chats").join(format!("{chat_id}.json"));
        store::keep(&main_path, &bundle.chat)?;
        written.push(main_path);
        for a in &bundle.asides {
            let path = self.home.join("chats").join(format!("{}.json", a.id));
            if let Err(why) = store::keep(&path, a) {
                for old in &written { let _ = store::remove(old); }
                return Err(why);
            }
            written.push(path);
        }
        if let Err(why) = archive::remove(&self.home, id) {
            for old in &written { let _ = store::remove(old); }
            return Err(why);
        }
        let aside_ids: Vec<String> = bundle.asides.iter().map(|a| a.id.clone()).collect();
        let index = self.change(|s| {
            s.touched += 1;
            s.chats.retain(|c| c.id != chat_id && !aside_ids.contains(&c.id));
            for restored in std::iter::once(chat_id.as_str()).chain(aside_ids.iter().map(String::as_str)) {
                s.bump_rev(restored);
                s.dirty.remove(restored);
                s.gone.retain(|g| g != restored);
            }
            // To the field, and not to the model: it was written for another moment.
            let held = std::mem::take(&mut bundle.chat.held);
            s.give_back(&chat_id, held);
            s.chats.push(bundle.chat);
            s.chats.extend(bundle.asides);
            s.chats.sort_by(|a, b| b.updated.total_cmp(&a.updated));
            Arc::make_mut(&mut s.archived).retain(|a| a.id != id);
            s.archived_version = s.archived_version.wrapping_add(1);
            s.archived.clone()
        });
        let _ = archive::save_index(&self.home, &index);
        Ok(chat_id)
    }

    /// Reads an archived conversation into memory without unarchiving it, for read-only previewing.
    pub fn read_archived(&self, id: &str) -> Done<Chat> {
        archive::unpack(&self.home, id).map(|b| b.chat)
    }

    /// Permanently deletes an archived conversation from disk and from the index.
    pub fn delete_archived(&self, id: &str) -> Done<()> {
        let _turn = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        archive::remove(&self.home, id)?;
        let index = self.change(|s| {
            s.persist_rev += 1;
            Arc::make_mut(&mut s.archived).retain(|a| a.id != id);
            s.archived_version = s.archived_version.wrapping_add(1);
            s.crew.leave(id);
            s.archived.clone()
        });
        archive::save_index(&self.home, &index)
    }

    /// Space and count summary across all archived conversations.
    pub fn archived_summary(&self) -> archive::Summary {
        self.read(|s| archive::Summary::of(&s.archived))
    }
}
