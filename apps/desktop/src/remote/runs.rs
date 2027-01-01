//! Run metadata for a phone which may have slept through both the start and the answer.
//! Never include the instructions or the answer itself in a lock-screen notification.
use bruh_core::{crew::ASKS, desk::State};
use bruh_link::words::AutomationRun;

pub(super) fn recent(s: &State, now: f64) -> Vec<AutomationRun> {
    if s.routines.is_empty() { return vec![]; }
    let mut runs = vec![];
    let since = now - 86_400.0;
    for (who, run) in &s.crew.live {
        let Some(key) = &run.task.routine else { continue };
        let Some(r) = s.routines.iter().find(|r| r.id == *key) else { continue };
        if r.quiet { continue; }
        runs.push(AutomationRun { id: run.turn.clone(), routine: key.clone(), talk: format!("{ASKS}{}", bruh_core::crew::owner(who)), at: run.started, working: true, failed: false });
    }
    for m in &s.crew.members {
        // Held answers aren't readable in the agent's chat until it has finished its other turn.
        for item in m.items.iter().rev() {
            let Some(ran) = &item.ran else { continue };
            if item.created < since || item.stopped || ran.quiet > 0 { continue; }
            runs.push(AutomationRun { id: item.id.clone(), routine: ran.id.clone(), talk: format!("{ASKS}{}", m.profile.id), at: item.created, working: false, failed: item.failed });
        }
    }
    for chat in s.talks() {
        let Some(key) = &chat.automation else { continue };
        let Some(r) = s.routines.iter().find(|r| r.id == *key) else { continue };
        // Later manual follow-ups in this conversation are not new runs.
        let answer = chat.items.iter().find(|i| !i.mine && !i.auto && !i.part);
        let at = if let Some(item) = answer {
            if item.created < since || item.stopped || (r.quiet && !item.failed && bruh_core::routine::nothing(&item.text)) { continue; }
            item.created
        } else {
            if r.quiet || !s.live.contains_key(&chat.id) { continue; }
            chat.created
        };
        runs.push(AutomationRun { id: chat.id.clone(), routine: key.clone(), talk: chat.id.clone(), at, working: answer.is_none(), failed: answer.is_some_and(|i| i.failed) });
    }
    runs.sort_by(|a, b| b.working.cmp(&a.working).then_with(|| b.at.total_cmp(&a.at)).then_with(|| a.id.cmp(&b.id)));
    runs.truncate(32);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use bruh_core::{crew::{self, Member, Profile, Run, Task}, desk::Live, model::{Chat, Item, Ran}, routine::Routine};

    #[test]
    fn an_agent_reports_in_its_chat_without_sending_the_report() {
        let mut s = State::default();
        s.routines.push(Routine { id: "daily".into(), agent: "ana".into(), ..Default::default() });
        let mut agent = Member { profile: Profile { id: "ana".into(), ..Default::default() }, ..Default::default() };
        let task = Task { routine: Some("daily".into()), ..Default::default() };
        s.crew.live.insert(crew::spot("ana","daily"), Run::pretend(task, "", vec![]));
        let start = recent(&s, 123.);
        assert_eq!(start.len(), 1);
        assert!(start[0].working);
        assert_eq!(start[0].talk, "agente:ana");
        s.routines[0].quiet = true;
        assert!(recent(&s, 123.).is_empty());
        s.crew.live.clear();
        let answer = Item { id: "one".into(), created: 120., text: "summary".into(), ran: Some(Ran { id: "daily".into(), name: "Daily".into(), quiet: 0 }), ..Default::default() };
        agent.items.push(answer);
        s.crew.members.push(agent);
        let reports = recent(&s, 123.);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].talk, start[0].talk);
        assert!(!reports[0].failed && !reports[0].working);
        assert!(!serde_json::to_string(&reports).unwrap().contains("summary"));
        assert!(recent(&s, 90_000.).is_empty());
        s.crew.members[0].items[0].ran.as_mut().unwrap().quiet = 1;
        assert!(recent(&s, 123.).is_empty());
    }

    #[test]
    fn only_the_first_whole_answer_is_the_result() {
        let mut s = State::default();
        s.routines.push(Routine { id: "daily".into(), ..Default::default() });
        s.chats.push(Chat { id: "talk".into(), automation: Some("daily".into()), items: vec![Item::mine("test"), Item { part: true, ..Default::default() }], ..Default::default() });
        s.live.insert("talk".into(), Live::pretend("", vec![]));
        assert!(recent(&s, 123.)[0].working);
        s.live.clear();
        s.chats[0].items.push(Item { created: 121., failed: true, ..Default::default() });
        s.chats[0].items.push(Item::note("later", false));
        let runs = recent(&s, 123.);
        assert_eq!(runs.len(), 1);
        assert!(runs[0].failed && !runs[0].working);
        assert_eq!(runs[0].at, 121.);
    }
}
