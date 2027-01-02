//! Both ends, talking for real over the loopback.
use crate::{
    Ask, Desk, Host, Identity, Options, Origin, Page, Peer, State, Update,
    host::Invitation,
    invite::Code,
    phone::{self, Computer, Kind, Line},
    words::{Access, Approval, Capabilities, Device, DeviceKind, Health, Item, Letter, Project, Question, Reason, Reply, Sheet},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    time::Duration,
};
use tokio::{net::UdpSocket, sync::mpsc, time::{sleep, timeout}};

#[derive(Default)]
struct Table {
    done: Mutex<Vec<Value>>,
    kept: Mutex<Vec<Device>>,
    requested: Mutex<Vec<(String, Access, String)>>,
}
fn approval(id: &str, delicate: bool) -> Approval {
    Approval { id: id.into(), talk: "t".into(), title: "Ejecutar".into(), who: String::new(), detail: "ls".into(), delicate, questions: vec![], app: String::new(), yes: String::new() }
}
fn state() -> State {
    let mut asked = approval("asks", false);
    asked.questions = vec![Question { text: "¿Cuál?".into(), ..Question::default() }];
    State {
        projects: vec![Project { id: "p".into(), name: "Uno".into() }],
        approvals: vec![approval("easy", false), approval("hard", true), asked],
        ..State::default()
    }
}
fn page(draft: &str) -> Page {
    Page { id: "t".into(), items: vec![Item { id: "1".into(), text: "hola".into(), ..Item::default() }], draft: draft.into(), ..Page::default() }
}
impl Desk for Table {
    fn answer(&self, ask: Value) -> Result<Value, String> {
        match ask["op"].as_str().unwrap() {
            "state" => Ok(json!(state())),
            "page" => Ok(json!(page(""))),
            _ => {
                self.done.lock().unwrap().push(ask);
                Ok(json!({"talk": "new"}))
            }
        }
    }
    fn devices(&self, devices: &[Device]) {
        *self.kept.lock().unwrap() = devices.to_vec();
    }
    fn access_requested(&self, device: &Device, access: Access, reason: &str) {
        self.requested.lock().unwrap().push((device.id.clone(), access, reason.to_owned()));
    }
}

fn host() -> (Arc<Table>, Host) {
    let table = Arc::new(Table::default());
    (table.clone(), host_of(table))
}
fn host_of(desk: Arc<dyn Desk>) -> Host {
    let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
    let options = Options { name: "Mac de prueba".into(), port, address: Some("127.0.0.1".into()), relay: None };
    Host::start(Identity::new().unwrap(), vec![], options, desk).unwrap()
}
async fn paired(host: &Host) -> Line {
    let (identity, computer) = phone::pair(&host.invite().unwrap().code, "iPhone").await.unwrap();
    Line::new(identity, computer)
}
fn new(project: &str, text: &str) -> Ask {
    Ask::New { project: project.into(), text: text.into(), client: String::new(), model: String::new(), effort: String::new() }
}
fn send(text: &str) -> Ask {
    Ask::Send { talk: "t".into(), text: text.into(), reply: String::new(), claim_id: String::new() }
}

#[tokio::test]
async fn a_phone_pairs_once_and_then_uses_its_own_key() {
    let (table, host) = host();
    let Invitation { code, .. } = host.invite().unwrap();
    let (identity, computer) = phone::pair(&code, "iPhone\n de Ana").await.unwrap();
    assert_eq!(computer.name, "Mac de prueba");
    assert_eq!(table.kept.lock().unwrap()[0].name, "iPhone de Ana");
    assert_eq!(host.devices()[0].id, identity.fingerprint().unwrap());
    // The same code does not pair another one.
    let again = phone::pair(&code, "Otro").await.err().unwrap();
    assert_eq!((again.kind, host.devices().len()), (Kind::Refused, 1), "{}", again.error);

    let line = Line::new(identity, computer);
    let seen: State = serde_json::from_value(line.ask("1", Ask::State).await.unwrap()).unwrap();
    assert_eq!(seen.name, "Mac de prueba");
    assert!(!seen.addresses.is_empty());
    assert_eq!(seen.level, crate::words::LEVEL);
    line.ask("2", send("hola")).await.unwrap();
    assert_eq!(table.done.lock().unwrap().as_slice(), [json!({"op": "send", "talk": "t", "text": "hola"})]);
    assert!(host.connected(&host.devices()[0].id));
}

#[tokio::test]
async fn a_new_code_or_the_time_ends_the_old_one() {
    let (_, host) = host();
    let first = host.invite().unwrap();
    host.invite().unwrap();
    assert_eq!(phone::pair(&first.code, "x").await.err().unwrap().kind, Kind::Refused);
    // One that is over for the computer, whatever the phone's clock says.
    let over = host.invite_for(1).unwrap();
    let mut code = Code::read(&over.code).unwrap();
    code.until += 600;
    tokio::time::sleep(Duration::from_millis(2100)).await;
    assert_eq!(phone::pair(&code.write(), "x").await.err().unwrap().kind, Kind::Refused);
    assert!(host.devices().is_empty());
}

#[tokio::test]
async fn a_code_opens_nothing_but_the_pairing() {
    let (table, host) = host();
    let code = Code::read(&host.invite().unwrap().code).unwrap();
    let line = Line::new(Identity::from_secret(&code.secret).unwrap(), Computer { pin: code.pin(), addresses: vec![format!("127.0.0.1:{}", host.port())], ..Computer::default() });
    assert_eq!(line.ask("1", send("hola")).await.err().unwrap().kind, Kind::Refused);
    assert!(table.done.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_stranger_and_a_false_computer_get_nothing() {
    let (table, host) = host();
    let friend = paired(&host).await;
    let stranger = Line::new(Identity::new().unwrap(), friend.computer.clone());
    assert_eq!(stranger.ask("1", send("hola")).await.err().unwrap().kind, Kind::Stranger);
    let pin = Identity::new().unwrap().fingerprint().unwrap();
    let fooled = Line::new(Identity::new().unwrap(), Computer { pin, ..friend.computer.clone() });
    assert_eq!(fooled.ask("1", send("hola")).await.err().unwrap().kind, Kind::Away);
    assert!(table.done.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_removed_phone_is_cut_off_at_once() {
    let (table, host) = host();
    let line = paired(&host).await;
    let (tell, mut news) = mpsc::unbounded_channel();
    let looking = async { line.watch(None, |update| drop(tell.send(update))).await };
    let removing = async {
        timeout(Duration::from_secs(5), news.recv()).await.unwrap().unwrap();
        host.remove(&host.devices()[0].id).unwrap();
    };
    let (over, ()) = timeout(Duration::from_secs(5), async { tokio::join!(looking, removing) }).await.unwrap();
    assert_eq!(over.kind, Kind::Stranger);
    assert_eq!(line.ask("1", send("hola")).await.err().unwrap().kind, Kind::Stranger);
    assert!(table.done.lock().unwrap().is_empty() && table.kept.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_phone_allowed_to_answers_the_delicate_ones_too_and_a_stranger_answers_nothing() {
    let (table, host) = host();
    let line = paired(&host).await;
    let answer = |approval: &str, yes, choices: Vec<Vec<String>>| Ask::Answer { approval: approval.into(), yes, choices };
    let stranger = Line::new(Identity::new().unwrap(), line.computer.clone());
    assert_eq!(stranger.ask("0", answer("hard", true, vec![])).await.err().unwrap().kind, Kind::Stranger);
    assert!(table.done.lock().unwrap().is_empty());
    host.limit(&host.devices()[0].id, |phone| phone.access = Access::All).unwrap();
    line.ask("1", answer("hard", true, vec![])).await.unwrap();
    assert!(line.ask("2", answer("gone", true, vec![])).await.is_err());
    assert!(line.ask("3", answer("asks", true, vec![])).await.is_err());
    assert!(line.ask("4", new("/etc", "x")).await.is_err());
    assert!(line.ask("5", send("  ")).await.is_err());
    assert_eq!(table.done.lock().unwrap().len(), 1);
    line.ask("6", answer("easy", true, vec![])).await.unwrap();
    line.ask("7", answer("asks", true, vec![vec!["Esta".into()]])).await.unwrap();
    line.ask("8", new("p", "x")).await.unwrap();
    assert_eq!(table.done.lock().unwrap().len(), 4);
    // A reaction is an emoji or nothing, never words.
    let react = |emoji: &str| Ask::React { talk: "t".into(), item: "1".into(), emoji: emoji.into() };
    assert!(line.ask("9", react("borra todo")).await.is_err());
    line.ask("10", react("👍")).await.unwrap();
    line.ask("11", react("")).await.unwrap();
    assert_eq!(table.done.lock().unwrap().len(), 6);
    // An agent needs a name, a search has a measure and a file search is of a project that is there.
    assert!(line.ask("12", Ask::Save { agent: Sheet::default() }).await.is_err());
    assert!(line.ask("13", Ask::Files { talk: String::new(), project: "/etc".into(), query: String::new() }).await.is_err());
    assert!(line.ask("14", Ask::Files { talk: String::new(), project: "p".into(), query: "a".repeat(201) }).await.is_err());
    line.ask("15", Ask::Save { agent: Sheet { name: "Eva".into(), ..Sheet::default() } }).await.unwrap();
    line.ask("16", Ask::Setup).await.unwrap();
    assert_eq!(table.done.lock().unwrap().len(), 8);
}

/// One of each thing a phone can ask for, good enough for the made-up computer to do it, with the access it takes. The `match`
/// has no way out on purpose: a new `Ask` does not compile here until it has its line, and with it its level.
fn each() -> Vec<(Ask, Access)> {
    use Access::{All, View, Write};
    let (talk, item, id) = (|| String::from("t"), || String::from("1"), || String::from("x"));
    let all = vec![
        (Ask::State, View),
        (Ask::Page { talk: talk() }, View),
        (Ask::Seen { talk: talk() }, View),
        (Ask::Setup, View),
        (Ask::Sheet { id: id() }, View),
        (Ask::Changes { talk: talk(), item: item() }, View),
        (Ask::Diff { talk: talk(), item: item(), path: "a".into(), whole: false }, View),
        (Ask::Picture { talk: talk(), item: item(), index: 0 }, View),
        (Ask::Work { talk: talk(), item: item() }, View),
        (Ask::File { talk: talk(), item: item(), index: 0 }, View),
        (Ask::Sight { talk: talk(), item: item(), id: id(), side: 0 }, View),
        (Ask::Site { talk: talk(), site: "web.dev".into() }, View),
        (Ask::RequestAccess { access: All, reason: "aprobar".into() }, View),
        (Ask::Archived, View),
        (send("hola"), Write),
        (new("p", "hola"), Write),
        (Ask::Stop { talk: talk(), claim_id: String::new() }, Write),
        (Ask::React { talk: talk(), item: item(), emoji: "👍".into() }, Write),
        (Ask::Here { id: id(), lat: 1.0, lon: 1.0, accuracy: 1.0, refused: false }, Write),
        (Ask::Skills, Write),
        (Ask::Files { talk: talk(), project: "p".into(), query: String::new() }, Write),
        (Ask::Promote { talk: talk(), id: id() }, Write),
        (Ask::Claim { talk: talk(), captain: "cap".into(), captain_title: "Capitán".into(), claim_id: "c1".into() }, Write),
        (Ask::Release { talk: talk(), claim_id: "c1".into() }, Write),
        (Ask::Answer { approval: "easy".into(), yes: true, choices: vec![] }, All),
        (Ask::Engine { talk: talk(), client: String::new(), model: String::new(), effort: String::new() }, All),
        (Ask::Save { agent: Sheet { name: "Eva".into(), ..Sheet::default() } }, All),
        (Ask::Remove { id: id() }, All),
        (Ask::Erase { talk: talk(), force: false }, All),
        (Ask::Rename { talk: talk(), title: "x".into() }, All),
        (Ask::Close { talk: talk(), done: true }, All),
        (Ask::Unlink { project: "p".into(), name: "Uno".into(), erase: false, force: false }, All),
        (Ask::Archive { talk: talk(), force: false }, All),
        (Ask::Restore { id: id() }, All),
        (Ask::MintInvite { kind: DeviceKind::Computer, from_agent: false }, All),
    ];
    let mut places: Vec<usize> = all.iter().map(|(ask, _)| match ask {
        Ask::State => 0, Ask::Page { .. } => 1, Ask::Seen { .. } => 2, Ask::Setup => 3, Ask::Sheet { .. } => 4, Ask::Changes { .. } => 5, Ask::Diff { .. } => 6, Ask::Picture { .. } => 7, Ask::Work { .. } => 8, Ask::File { .. } => 9,
        Ask::Send { .. } => 10, Ask::New { .. } => 11, Ask::Stop { .. } => 12, Ask::React { .. } => 13, Ask::Here { .. } => 14, Ask::Skills => 15, Ask::Files { .. } => 16,
        Ask::Answer { .. } => 17, Ask::Engine { .. } => 18, Ask::Save { .. } => 19, Ask::Remove { .. } => 20, Ask::Erase { .. } => 21, Ask::Rename { .. } => 22, Ask::Close { .. } => 23, Ask::Unlink { .. } => 24,
        Ask::Archived => 25, Ask::Promote { .. } => 26, Ask::Archive { .. } => 27, Ask::Restore { .. } => 28, Ask::Sight { .. } => 29, Ask::Site { .. } => 30, Ask::RequestAccess { .. } => 31,
        Ask::Claim { .. } => 32, Ask::Release { .. } => 33, Ask::MintInvite { .. } => 34,
    }).collect();
    places.sort();
    places.dedup();
    assert_eq!(places.len(), 35);
    all
}

#[tokio::test]
async fn each_access_does_its_own_and_nothing_more() {
    let (table, host) = host();
    let line = paired(&host).await;
    let id = host.devices()[0].id.clone();
    assert_eq!((host.devices()[0].access, host.devices()[0].until), (Access::Write, None), "to approve is for the user to give");
    for access in Access::EACH {
        // On the line that is already open: nothing has to connect again.
        host.limit(&id, |phone| phone.access = access).unwrap();
        assert_eq!(table.kept.lock().unwrap()[0].access, access, "it is kept");
        for (n, (ask, needs)) in each().into_iter().enumerate() {
            let before = table.done.lock().unwrap().len();
            let told = line.ask(&format!("{}-{n}", access.key()), ask.clone()).await;
            if needs <= access {
                if matches!(ask, Ask::MintInvite { .. }) {
                    // Phones are never allowed to mint pairing codes even with Access::All.
                    let why = told.expect_err("phone cannot mint invite");
                    assert_eq!((why.kind, why.code), (Kind::Refused, Some(Reason::CapabilityDenied)));
                } else {
                    told.unwrap_or_else(|why| panic!("{access:?} {ask:?}: {}", why.error));
                }
            } else {
                let why = told.expect_err("refused");
                assert_eq!((why.kind, why.code, why.needed), (Kind::Refused, Some(Reason::LinkAccess), Some(needs)), "{access:?} {ask:?}");
                assert!(why.error.contains(if access == Access::View { "solo puede ver" } else { "no puede aprobar" }), "{}", why.error);
                assert_eq!(table.done.lock().unwrap().len(), before, "{access:?} {ask:?} reached the desk");
            }
        }
    }
}

#[tokio::test]
async fn a_new_phone_approves_only_once_the_user_lets_it() {
    let (table, host) = host();
    let line = paired(&host).await;
    let id = host.devices()[0].id.clone();
    let yes = || Ask::Answer { approval: "easy".into(), yes: true, choices: vec![] };
    line.ask("1", send("hola")).await.unwrap();
    let why = line.ask("2", yes()).await.unwrap_err();
    assert_eq!((why.kind, why.error.contains("no puede aprobar")), (Kind::Refused, true), "{}", why.error);
    assert_eq!(table.done.lock().unwrap().len(), 1, "it did not reach the desk");
    // Allowed on the computer, the same letter goes through without pairing again.
    host.limit(&id, |phone| phone.access = Access::All).unwrap();
    line.ask("2", yes()).await.unwrap();
    // The next one starts low again, and the one before keeps its own.
    paired(&host).await;
    assert_eq!(host.devices().iter().map(|phone| phone.access).collect::<Vec<_>>(), [Access::All, Access::Write]);
}

#[tokio::test]
async fn what_was_refused_can_be_asked_again_and_what_was_answered_is_not_told_twice() {
    let (table, host) = host();
    let line = paired(&host).await;
    let id = host.devices()[0].id.clone();
    host.limit(&id, |phone| phone.access = Access::View).unwrap();
    assert!(line.ask("1", send("hola")).await.is_err());
    host.limit(&id, |phone| phone.access = Access::Write).unwrap();
    line.ask("1", send("hola")).await.unwrap();
    // The answer to that letter is still remembered, but not for one that may no longer ask.
    host.limit(&id, |phone| phone.access = Access::View).unwrap();
    assert_eq!(line.ask("1", send("hola")).await.unwrap_err().kind, Kind::Refused);
    assert_eq!(table.done.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn one_that_runs_out_with_its_line_open_is_told_why_and_comes_back_when_renewed() {
    let (table, host) = host();
    let line = paired(&host).await;
    let id = host.devices()[0].id.clone();
    host.limit(&id, |phone| phone.lend(1)).unwrap();
    line.ask("1", send("hola")).await.unwrap();
    let ((list, news), (page, mut pages)) = (mpsc::unbounded_channel(), mpsc::unbounded_channel());
    let mut news = news;
    let looking = async { line.watch(None, |update| drop(list.send(update))).await };
    let reading = async { line.watch(Some("t".into()), |update| drop(page.send(update))).await };
    let ending = async {
        news.recv().await.unwrap();
        pages.recv().await.unwrap();
        // As if the day had gone by, and then something happens that it is not to see.
        host.limit(&id, |phone| phone.until = Some(crate::now())).unwrap();
        host.push(Update::Page(self::page("secreto")));
    };
    let (list, page, ()) = timeout(Duration::from_secs(5), async { tokio::join!(looking, reading, ending) }).await.expect("both end by themselves");
    for over in [list, page] { assert_eq!((over.kind, over.code, over.error.contains("caducó")), (Kind::Refused, Some(Reason::LinkExpired), true), "{}", over.error); }
    assert!(pages.try_recv().is_err() && news.try_recv().is_err(), "nothing was told after it ran out");
    // The line is still open and the phone is still known, but nothing is done for it, not even looking.
    assert!(host.connected(&id) && line.health().await.is_some());
    let done = table.done.lock().unwrap().len();
    for (n, (ask, _)) in each().into_iter().enumerate() {
        if matches!(ask, Ask::RequestAccess { .. }) {
            // An expired paired phone may still ask the computer to show the one-click renewal card.
            assert_eq!(line.ask(&format!("over-{n}"), ask).await.unwrap(), Value::Null);
            continue;
        }
        let why = line.ask(&format!("over-{n}"), ask).await.unwrap_err();
        assert_eq!((why.kind, why.code, why.error.contains("caducó")), (Kind::Refused, Some(Reason::LinkExpired), true), "{}", why.error);
    }
    let watch_over = line.watch(None, |_| panic!("news")).await;
    assert_eq!((watch_over.kind, watch_over.code), (Kind::Refused, Some(Reason::LinkExpired)));
    assert_eq!(table.done.lock().unwrap().len(), done);
    assert!(host.devices()[0].over(crate::now()), "requesting access never renews on its own");
    // Lent again, it goes on without pairing.
    host.limit(&id, |phone| phone.lend(7)).unwrap();
    line.ask("2", send("hola")).await.unwrap();
}

#[tokio::test]
async fn an_order_nobody_knows_is_refused_on_the_wire() {
    let (table, host) = host();
    let (identity, computer) = phone::pair(&host.invite().unwrap().code, "iPhone").await.unwrap();
    let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    endpoint.set_default_client_config(crate::tls::client(&identity, &computer.pin).unwrap());
    let line = endpoint.connect(format!("127.0.0.1:{}", host.port()).parse().unwrap(), crate::NAME).unwrap().await.unwrap();
    let say = async |letter: Value| {
        let (mut send, mut receive) = line.open_bi().await.unwrap();
        crate::wire::write(&mut send, &letter, crate::wire::ASK).await.unwrap();
        let _ = send.finish();
        crate::wire::read::<Reply<Value>>(&mut receive, crate::wire::REPLY).await.unwrap()
    };
    // The same road does work for one it knows, so what follows is refused for what it says.
    say(json!({"ask": {"id": "0", "ask": {"op": "send", "talk": "t", "text": "x"}}})).await.unwrap();
    for ask in [json!({"op": "permit", "access": "all"}), json!({"op": "send", "talk": "t", "text": "x", "access": "all"}), json!({})] {
        assert!(say(json!({"ask": {"id": "1", "ask": ask}})).await.is_err(), "{ask}");
    }
    assert!(say(json!({"limit": {"access": "all"}})).await.is_err());
    assert_eq!(table.done.lock().unwrap().len(), 1);
}

#[test]
fn what_is_in_no_list_is_refused_to_all_and_each_order_is_in_one() {
    for access in Access::EACH {
        assert!(Device { access, ..Device::default() }.may(None, 0).is_err());
    }
    for (ask, needs) in each() {
        assert_eq!(ask.needs(), Some(needs), "{ask:?}");
        assert_eq!(Letter::Ask { id: "1".into(), ask, typed: false }.needs(), Some(needs));
    }
    assert_eq!(Letter::Watch { talk: None, notices: None, typed: false }.needs(), Some(Access::View));
}

#[test]
fn a_phone_kept_before_there_were_levels_keeps_doing_everything() {
    let old: Device = serde_json::from_str(r#"{"id":"a","name":"iPhone","since":1,"seen":2}"#).unwrap();
    assert_eq!((old.access, old.until, old.days, old.name.as_str()), (Access::All, None, 0, "iPhone"));
    assert!(old.may(Some(Access::All), u64::MAX).is_ok());
    let mut lent = Device { access: Access::Write, ..old };
    lent.lend(7);
    let read: Device = serde_json::from_str(&serde_json::to_string(&lent).unwrap()).unwrap();
    assert_eq!(read, lent);
    let until = lent.until.unwrap();
    assert!(!lent.over(until - 1) && lent.over(until) && until.abs_diff(crate::now() + 7 * 86400) <= 1);
    lent.lend(0);
    assert_eq!((lent.until, lent.days), (None, 0));
    // A level of a later version does not lose the phone, and is not taken for more than it may be.
    assert_eq!(serde_json::from_str::<Device>(r#"{"id":"a","access":"approve"}"#).unwrap().access, Access::View);
}

#[tokio::test]
async fn a_code_for_this_computer_is_reached_by_the_loopback_and_stays_that_way() {
    let (_, host) = host();
    let code = host.invite_here().unwrap().code;
    assert_eq!(Code::read(&code).unwrap().addresses[0].to_string(), format!("127.0.0.1:{}", host.port()));
    let (_, computer) = phone::pair(&code, "Simulador").await.unwrap();
    assert_eq!(computer.addresses[0], format!("127.0.0.1:{}", host.port()));
    // The one for a real phone says nothing of the loopback.
    let other = Code::read(&host.invite().unwrap().code).unwrap();
    assert!(!other.addresses.iter().skip(1).any(|address| address.host == "127.0.0.1"));
}

#[tokio::test]
async fn an_open_line_says_how_it_goes() {
    let (_, host) = host();
    let line = paired(&host).await;
    assert!(line.health().await.is_none());
    line.ask("1", Ask::State).await.unwrap();
    let (via, ms) = line.health().await.unwrap();
    assert!(line.computer.addresses.contains(&via) && ms < 2000, "{via} {ms}");
}

#[tokio::test]
async fn a_message_that_arrives_twice_is_done_once() {
    let (table, host) = host();
    let line = paired(&host).await;
    let (one, two) = tokio::join!(line.ask("same", send("hola")), line.ask("same", send("hola")));
    assert_eq!(one.unwrap(), two.unwrap());
    line.hang_up().await;
    line.ask("same", send("hola")).await.unwrap();
    assert_eq!(table.done.lock().unwrap().len(), 1);
}

/// The network between both ends, which can be cut each way without either of them being told, as when a phone loses its cover.
#[derive(Default)]
struct Road {
    /// Nothing of the phone reaches the computer.
    there: AtomicBool,
    /// Nothing of the computer reaches the phone.
    back: AtomicBool,
}
impl Road {
    fn cut(&self, there: bool, back: bool) {
        self.there.store(there, Ordering::SeqCst);
        self.back.store(back, Ordering::SeqCst);
    }
    /// Passes packets to that port of this computer, and says by which one to come in.
    async fn open(self: &Arc<Self>, port: u16) -> u16 {
        let door = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let (road, at) = (self.clone(), door.local_addr().unwrap().port());
        tokio::spawn(async move {
            // Each connection of the phone comes from a port of its own, and so it reaches the computer from another one.
            let mut ways: HashMap<SocketAddr, Arc<UdpSocket>> = HashMap::new();
            let mut packet = vec![0; 65536];
            while let Ok((size, phone)) = door.recv_from(&mut packet).await {
                if !ways.contains_key(&phone) {
                    let way = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
                    way.connect(("127.0.0.1", port)).await.unwrap();
                    ways.insert(phone, way.clone());
                    let (road, door) = (road.clone(), door.clone());
                    tokio::spawn(async move {
                        let mut packet = vec![0; 65536];
                        while let Ok(size) = way.recv(&mut packet).await {
                            if !road.back.load(Ordering::SeqCst) { let _ = door.send_to(&packet[..size], phone).await; }
                        }
                    });
                }
                if !road.there.load(Ordering::SeqCst) { let _ = ways[&phone].send(&packet[..size]).await; }
            }
        });
        at
    }
}

/// A computer where one permission waits, and stops waiting once it is answered, as the real one does.
struct Waiting {
    pending: Mutex<Vec<Approval>>,
    /// Each decision that got as far as the desk.
    done: Mutex<Vec<Value>>,
    /// Runs once the decision is applied and before its answer can leave: the gap these tests are about.
    applied: Box<dyn Fn() + Send + Sync>,
}
impl Waiting {
    fn new(applied: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self { pending: Mutex::new(vec![approval("push", true)]), done: Mutex::default(), applied: Box::new(applied) })
    }
    fn count(&self) -> (usize, usize) {
        (self.done.lock().unwrap().len(), self.pending.lock().unwrap().len())
    }
    async fn until_done(&self) {
        timeout(Duration::from_secs(5), async { while self.count().0 == 0 { sleep(Duration::from_millis(5)).await } }).await.expect("the decision got there");
    }
}
impl Desk for Waiting {
    fn answer(&self, ask: Value) -> Result<Value, String> {
        if ask["op"] == "state" { return Ok(json!(State { approvals: self.pending.lock().unwrap().clone(), ..State::default() })); }
        assert_eq!((&ask["op"], &ask["approval"], &ask["yes"]), (&json!("answer"), &json!("push"), &json!(true)));
        self.pending.lock().unwrap().retain(|known| ask["approval"] != known.id);
        self.done.lock().unwrap().push(ask);
        (self.applied)();
        Ok(Value::Null)
    }
}
fn yes() -> Ask {
    Ask::Answer { approval: "push".into(), yes: true, choices: vec![] }
}
/// A phone that may approve.
async fn trusted(host: &Host) -> Line {
    let line = paired(host).await;
    host.limit(&host.devices()[0].id, |phone| phone.access = Access::All).unwrap();
    line
}
/// The same, with that road as its only way to the computer.
async fn along(host: &Host, road: &Arc<Road>) -> Line {
    let mut line = trusted(host).await;
    line.computer.addresses = vec![format!("127.0.0.1:{}", road.open(host.port()).await)];
    line
}
/// What the phone sees waiting.
async fn seen(line: &Line, id: &str) -> usize {
    serde_json::from_value::<State>(line.ask(id, Ask::State).await.unwrap()).unwrap().approvals.len()
}

#[tokio::test]
async fn a_yes_whose_answer_is_lost_is_done_once_when_the_phone_comes_back() {
    let road = Arc::new(Road::default());
    let cut = road.clone();
    // The network goes with the decision applied and its answer still in the computer.
    let desk = Waiting::new(move || cut.cut(true, true));
    let host = host_of(desk.clone());
    let line = along(&host, &road).await;
    assert_eq!(seen(&line, "look").await, 1);
    let losing = async {
        desk.until_done().await;
        // The phone notices that its network is gone. The computer does not: the goodbye is lost too.
        line.hang_up().await;
    };
    let (first, ()) = tokio::join!(line.ask("yes", yes()), losing);
    assert_eq!(first.unwrap_err().kind, Kind::Away, "the phone does not know whether it was done");
    assert_eq!(desk.count(), (1, 0));

    road.cut(false, false);
    assert_eq!(line.ask("yes", yes()).await.unwrap(), Value::Null, "it is told what the lost answer said");
    assert_eq!(line.ask("yes", yes()).await.unwrap(), Value::Null);
    assert_eq!((desk.count(), seen(&line, "look again").await), ((1, 0), 0));
    // Pressed again it is another letter, and there is nothing left for it to approve.
    let other = line.ask("another yes", yes()).await.unwrap_err();
    assert_eq!((other.kind, other.error.contains("ya no espera")), (Kind::Refused, true), "{}", other.error);
    assert_eq!(desk.count(), (1, 0));
}

#[tokio::test]
async fn a_yes_whose_answer_is_lost_is_done_once_when_the_line_tries_again_by_itself() {
    let road = Arc::new(Road::default());
    let cut = road.clone();
    let desk = Waiting::new(move || cut.cut(false, true));
    let host = host_of(desk.clone());
    let line = along(&host, &road).await;
    // Only a line that was already open tries again without being asked.
    assert_eq!(seen(&line, "look").await, 1);
    let losing = async {
        desk.until_done().await;
        line.hang_up().await;
        road.cut(false, false);
    };
    let (told, ()) = tokio::join!(line.ask("yes", yes()), losing);
    assert_eq!(told.unwrap(), Value::Null);
    assert_eq!((desk.count(), seen(&line, "look again").await), ((1, 0), 0));
}

#[tokio::test]
async fn a_yes_sent_again_while_the_first_is_still_being_done_waits_for_it() {
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let desk = Waiting::new(move || wait.lock().unwrap().recv_timeout(Duration::from_secs(10)).expect("let go"));
    let host = host_of(desk.clone());
    let line = trusted(&host).await;
    let losing = async {
        desk.until_done().await;
        line.hang_up().await;
    };
    let (first, ()) = tokio::join!(line.ask("yes", yes()), losing);
    assert_eq!(first.unwrap_err().kind, Kind::Away);
    let again = line.ask("yes", yes());
    tokio::pin!(again);
    // The first one is still held, so the second has no answer to give.
    assert!(timeout(Duration::from_millis(500), &mut again).await.is_err());
    assert_eq!(desk.count(), (1, 0));
    go.send(()).unwrap();
    assert_eq!(again.await.unwrap(), Value::Null);
    assert_eq!((desk.count(), seen(&line, "look").await), ((1, 0), 0));
}

#[tokio::test]
async fn a_yes_that_never_arrived_still_waits_and_is_done_once_when_the_phone_comes_back() {
    let road = Arc::new(Road::default());
    let desk = Waiting::new(|| ());
    let host = host_of(desk.clone());
    let line = along(&host, &road).await;
    assert_eq!(seen(&line, "look").await, 1);
    road.cut(true, true);
    let losing = async {
        // Long enough for it to have arrived, had there been a way.
        sleep(Duration::from_millis(500)).await;
        line.hang_up().await;
    };
    let (first, ()) = tokio::join!(line.ask("yes", yes()), losing);
    assert_eq!(first.unwrap_err().kind, Kind::Away);
    assert_eq!(desk.count(), (0, 1), "nothing was approved");

    road.cut(false, false);
    assert_eq!(seen(&line, "look again").await, 1);
    for _ in 0..2 { assert_eq!(line.ask("yes", yes()).await.unwrap(), Value::Null); }
    assert_eq!((desk.count(), seen(&line, "look at the end").await), ((1, 0), 0));
}

#[tokio::test]
async fn notices_are_optional_and_belong_to_the_paired_phone() {
    let (_, host) = host();
    let line = paired(&host).await;
    for notices in [Some(true), Some(false), None] {
        let (tell, mut news) = mpsc::unbounded_channel();
        let looking = line.watch_with_notices(None, notices, |update| drop(tell.send(update)));
        tokio::select! {
            over = looking => panic!("{over:?}"),
            result = timeout(Duration::from_secs(5), news.recv()) => assert!(matches!(result, Ok(Some(Update::State(_))))),
        }
        assert_eq!(host.devices()[0].notices, notices);
    }
    let legacy: Letter = serde_json::from_str(r#"{"watch":{"talk":null}}"#).unwrap();
    assert!(matches!(legacy, Letter::Watch { notices: None, .. }));
}

#[tokio::test]
async fn watching_a_page_tells_the_last_word_without_running() {
    let (_, host) = host();
    let line = paired(&host).await;
    let (tell, mut news) = mpsc::unbounded_channel();
    let looking = line.watch(Some("t".into()), |update| drop(tell.send(update)));
    let told = async {
        let mut next = async || match timeout(Duration::from_secs(5), news.recv()).await.unwrap().unwrap() {
            Update::Page(page) => page,
            Update::State(_) => panic!("a list"),
        };
        assert_eq!(next().await, page(""));
        assert_eq!(host.watching(), (false, vec!["t".to_string()]));
        // A page nobody looks at goes nowhere.
        host.push(Update::Page(Page { id: "other".into(), ..Page::default() }));
        let start = std::time::Instant::now();
        for n in 0..100 {
            host.push(Update::Page(page(&format!("{n}"))));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let mut count = 1;
        while next().await.draft != "99" {
            count += 1;
        }
        let most = start.elapsed().as_millis() / 200 + 2;
        assert!(count <= most as usize, "{count} in {:?}", start.elapsed());
    };
    tokio::select! { over = looking => panic!("{over:?}"), () = told => {} }
    // It stopped looking, so there is nobody to tell.
    timeout(Duration::from_secs(5), async { while !host.watching().1.is_empty() { tokio::time::sleep(Duration::from_millis(20)).await } }).await.unwrap();
}

#[tokio::test]
async fn a_computer_that_closes_says_goodbye() {
    let (_, host) = host();
    let line = paired(&host).await;
    let (tell, mut news) = mpsc::unbounded_channel();
    let looking = async { line.watch(None, |update| drop(tell.send(update))).await };
    let leaving = async {
        news.recv().await.unwrap();
        host.stop();
    };
    let (over, ()) = timeout(Duration::from_secs(3), async { tokio::join!(looking, leaving) }).await.unwrap();
    assert_eq!(over.kind, Kind::Away);
}

/// What `relay/worker.js` does, for one room: the packets of the phones go to the computer with their number before, and back.
/// The real one is tried with the example `relay`.
async fn server() -> u16 {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{accept_hdr_async, tungstenite::{Bytes, Message, handshake::server::{ErrorResponse, Request, Response}}};
    type Ends = Arc<Mutex<(Option<mpsc::UnboundedSender<Bytes>>, std::collections::HashMap<u32, mpsc::UnboundedSender<Bytes>>)>>;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let ends = Ends::default();
    tokio::spawn(async move {
        for number in 1u32.. {
            let Ok((stream, _)) = listener.accept().await else { return };
            let ends = ends.clone();
            tokio::spawn(async move {
                let mut host = false;
                #[allow(clippy::result_large_err)]
                let look = |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
                    host = request.uri().path().ends_with("/host");
                    Ok(response)
                };
                let (mut sink, mut stream) = accept_hdr_async(stream, look).await.unwrap().split();
                let (tell, mut told) = mpsc::unbounded_channel::<Bytes>();
                if host { ends.lock().unwrap().0 = Some(tell) } else { ends.lock().unwrap().1.insert(number, tell); }
                tokio::spawn(async move { while let Some(packet) = told.recv().await { if sink.send(Message::Binary(packet)).await.is_err() { return; } } });
                while let Some(Ok(message)) = stream.next().await {
                    let Message::Binary(packet) = message else { continue };
                    let ends = ends.lock().unwrap();
                    if host {
                        let phone = u32::from_be_bytes(packet[..4].try_into().unwrap());
                        if let Some(phone) = ends.1.get(&phone) { let _ = phone.send(packet.slice(4..)); }
                    } else if let Some(host) = &ends.0 {
                        let _ = host.send([&number.to_be_bytes()[..], &packet].concat().into());
                    }
                }
                if !host && let Some(host) = &ends.lock().unwrap().0 { let _ = host.send(number.to_be_bytes().to_vec().into()); }
            });
        }
    });
    port
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_on_another_network_goes_through_the_server() {
    let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
    let table = Arc::new(Table::default());
    let relay = Some(format!("127.0.0.1:{}", server().await));
    let host = Host::start(Identity::new().unwrap(), vec![], Options { name: "Mac".into(), port, address: None, relay }, table.clone()).unwrap();
    timeout(Duration::from_secs(5), async { while host.afar() != Some(true) { tokio::time::sleep(Duration::from_millis(20)).await; } }).await.expect("in its room");
    let far = |all: &[String]| all.iter().filter(|a| a.starts_with("r-")).cloned().collect::<Vec<_>>();
    let mut code = Code::read(&host.invite().unwrap().code).unwrap();
    // Nothing of its own network is within reach.
    code.addresses.retain(|a| a.host.starts_with("r-"));
    assert_eq!(code.addresses.len(), 1);
    let (identity, mut computer) = phone::pair(&code.write(), "iPhone").await.unwrap();
    computer.addresses = far(&computer.addresses);
    let line = Line::new(identity, computer.clone());
    // Longer than any packet, there and back.
    let long = "ñ".repeat(90_000);
    line.ask("1", send(&long)).await.unwrap();
    assert_eq!(table.done.lock().unwrap()[0]["text"], long);
    assert!(line.health().await.unwrap().0.starts_with("r-"));
    // Who knows the room and has no key of its own gets nothing.
    let stranger = Line::new(Identity::new().unwrap(), computer);
    assert_eq!(stranger.ask("2", Ask::State).await.unwrap_err().kind, Kind::Stranger);
}

#[test]
fn a_room_is_one_more_address() {
    use crate::relay::{Place, Room, room};
    let me = Identity::new().unwrap();
    let place = Place::new(" https://relevo.ejemplo.workers.dev/ ", &me.secret().unwrap()).unwrap();
    let text = place.room.address().to_string();
    assert_eq!(text, format!("r-{}.relevo.ejemplo.workers.dev:443", room(&me).unwrap()));
    assert_eq!(Room::of(&crate::invite::Address::parse(&text).unwrap()), Some(place.room));
    assert_eq!((crate::relay::clean("https://relevo.dev/").unwrap(), crate::relay::clean("relevo.dev:8443").unwrap(), crate::relay::clean(" ").unwrap()), ("relevo.dev".into(), "relevo.dev:8443".into(), String::new()));
    // A name that only looks like it is a name.
    for other in ["r-corto.casa.local", "relevo.workers.dev", "192.168.1.4"] { assert_eq!(Room::of(&crate::invite::Address::parse(other).unwrap()), None); }
    for bad in ["", "a b", "relevo.dev/otra", "user@relevo.dev"] { assert!(Place::new(bad, &me.secret().unwrap()).is_err(), "{bad}"); }
}

#[tokio::test]
async fn device_revisions_are_monotonic_and_persistence_errors_propagate() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct RecordingDesk {
        history: Mutex<Vec<(u64, Vec<Device>)>>,
        fail: AtomicBool,
        slow_non_empty: AtomicBool,
    }
    impl Desk for RecordingDesk {
        fn answer(&self, ask: Value) -> Result<Value, String> {
            match ask["op"].as_str().unwrap_or("") {
                "state" => Ok(json!(state())),
                "page" => Ok(json!(page(""))),
                _ => Ok(json!({})),
            }
        }
        fn devices_at(&self, revision: u64, devices: &[Device]) -> Result<(), String> {
            if self.slow_non_empty.load(Ordering::SeqCst) && !devices.is_empty() {
                std::thread::sleep(Duration::from_millis(60));
            }
            if self.fail.load(Ordering::SeqCst) {
                return Err("no pude guardar movil.json".into());
            }
            self.history.lock().unwrap().push((revision, devices.to_vec()));
            Ok(())
        }
    }

    let desk = Arc::new(RecordingDesk { history: Mutex::default(), fail: AtomicBool::new(false), slow_non_empty: AtomicBool::new(true) });
    let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
    let options = Options { name: "Mac".into(), port, address: Some("127.0.0.1".into()), relay: None };
    let host = Host::start(Identity::new().unwrap(), vec![], options, desk.clone()).unwrap();

    // Pair and connect so `saw()` runs while `remove()` races with it.
    let line = paired(&host).await;
    let id = host.devices()[0].id.clone();
    line.ask("1", Ask::State).await.unwrap();
    host.remove(&id).unwrap();
    // Give any closing connection handler a moment to finish.
    tokio::time::sleep(Duration::from_millis(120)).await;

    let history = desk.history.lock().unwrap().clone();
    assert!(history.len() >= 2, "expected pair + remove updates, got {history:?}");
    for pair in history.windows(2) {
        assert!(pair[0].0 < pair[1].0, "revisions must strictly increase: {history:?}");
    }
    assert!(history.last().unwrap().1.is_empty(), "revocation must remain final: {history:?}");

    // Persistence failures propagate out of limit and remove instead of being swallowed.
    desk.slow_non_empty.store(false, Ordering::SeqCst);
    let _line2 = paired(&host).await;
    let id2 = host.devices()[0].id.clone();
    desk.fail.store(true, Ordering::SeqCst);
    assert!(host.limit(&id2, |d| d.access = Access::View).is_err());
    assert!(host.remove(&id2).is_err());
}

#[tokio::test]
async fn state_reports_capabilities_and_permit_health_and_legacy_clients_still_get_plain_errors() {
    let (table, host) = host();
    let (identity, computer) = phone::pair(&host.invite().unwrap().code, "iPhone").await.unwrap();
    let id = host.devices()[0].id.clone();
    let line = Line::new(identity.clone(), computer.clone());

    let seen: State = serde_json::from_value(line.ask("s1", Ask::State).await.unwrap()).unwrap();
    assert_eq!(seen.capabilities, Capabilities::CURRENT);
    let permit = seen.permit.expect("permit filled for connected device");
    assert_eq!((permit.access, permit.until, permit.days, permit.health), (Access::Write, None, 0, Health::Online));

    // Near expiry switches health to Expiring; expired switches to Expired.
    let soon = crate::now() + 3600;
    host.limit(&id, |d| { d.days = 7; d.until = Some(soon); }).unwrap();
    let seen: State = serde_json::from_value(line.ask("s2", Ask::State).await.unwrap()).unwrap();
    assert_eq!(seen.permit.unwrap().health, Health::Expiring);
    assert_eq!(host.devices()[0].health(false, crate::now()), Health::Expiring);

    // Asking for access notifies the desk with sanitized text without mutating permissions.
    line.ask("req", Ask::RequestAccess { access: Access::All, reason: " aprobar\npermiso ".into() }).await.unwrap();
    assert_eq!(table.requested.lock().unwrap().as_slice(), [(id.clone(), Access::All, "aprobarpermiso".to_owned())]);
    assert_eq!(host.devices()[0].access, Access::Write);

    // A legacy client that does not set `typed: true` still receives a plain `Result<T, String>` error.
    host.limit(&id, |d| d.access = Access::View).unwrap();
    let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    endpoint.set_default_client_config(crate::tls::client(&identity, &computer.pin).unwrap());
    let raw = endpoint.connect(format!("127.0.0.1:{}", host.port()).parse().unwrap(), crate::NAME).unwrap().await.unwrap();
    let (mut send, mut receive) = raw.open_bi().await.unwrap();
    crate::wire::write(&mut send, &json!({"ask": {"id": "old", "ask": {"op": "send", "talk": "t", "text": "x"}}}), crate::wire::ASK).await.unwrap();
    let _ = send.finish();
    let plain: Reply<Value> = crate::wire::read(&mut receive, crate::wire::REPLY).await.unwrap();
    assert!(plain.unwrap_err().contains("solo puede ver"));

    // Revoking maps to `Kind::Stranger` + `Reason::LinkMissing`.
    host.remove(&id).unwrap();
    let gone = line.ask("s3", Ask::State).await.unwrap_err();
    assert_eq!((gone.kind, gone.code), (Kind::Stranger, Some(Reason::LinkMissing)));
}

#[tokio::test]
async fn peer_computer_pairs_mints_invites_and_enforces_fencing() {
    #[derive(Default)]
    struct FencedDesk {
        origins: Mutex<Vec<Origin>>,
        active_claim: Mutex<Option<String>>,
    }
    impl Desk for FencedDesk {
        fn answer(&self, _ask: Value) -> Result<Value, String> {
            Ok(json!(state()))
        }
        fn answer_from(&self, origin: &Origin, ask: Value) -> Result<Value, String> {
            self.origins.lock().unwrap().push(origin.clone());
            match ask["op"].as_str().unwrap_or("") {
                "state" => Ok(json!(state())),
                "claim" => {
                    let cid = ask["claim_id"].as_str().unwrap().to_owned();
                    *self.active_claim.lock().unwrap() = Some(cid.clone());
                    Ok(json!({"claim_id": cid}))
                }
                "send" | "stop" => {
                    let cid = ask["claim_id"].as_str().unwrap_or("");
                    if !cid.is_empty() && self.active_claim.lock().unwrap().as_deref() != Some(cid) {
                        return Err("claim_released: El hilo ya fue soltado.".into());
                    }
                    Ok(Value::Null)
                }
                "release" => {
                    let cid = ask["claim_id"].as_str().unwrap_or("");
                    let mut cur = self.active_claim.lock().unwrap();
                    if cur.as_deref() != Some(cid) {
                        return Err("claim_released: El hilo ya fue soltado.".into());
                    }
                    *cur = None;
                    Ok(Value::Null)
                }
                _ => Ok(Value::Null),
            }
        }
    }

    let desk = Arc::new(FencedDesk::default());
    let host = host_of(desk.clone());
    let (id_a, comp_a) = Peer::pair(&host.invite().unwrap().code, "Mac Studio").await.unwrap();
    let dev = host.devices()[0].clone();
    assert_eq!((dev.kind, dev.name.as_str(), dev.access), (DeviceKind::Computer, "Mac Studio", Access::Write));
    let peer = Peer::new(id_a, comp_a);

    // Capabilities advertise peer_link, captain_claims, link_fence and mint_invite.
    let s = peer.state().await.unwrap();
    assert!(s.capabilities.peer_link && s.capabilities.captain_claims && s.capabilities.link_fence && s.capabilities.mint_invite);

    // Desk receives a fenced Origin matching the peer device.
    let seen_origin = desk.origins.lock().unwrap().last().unwrap().clone();
    assert_eq!((seen_origin.kind, seen_origin.access, seen_origin.fenced), (DeviceKind::Computer, Access::Write, true));

    // Write access cannot mint a 1-click pairing invite (`link_access`).
    let err = peer.mint_invite(DeviceKind::Computer, false).await.unwrap_err();
    assert_eq!((err.code, err.needed), (Some(Reason::LinkAccess), Some(Access::All)));

    // Elevating to Access::All allows user-initiated 1-click mint_invite, but blocks agent-initiated (`capability_denied`).
    host.limit(&dev.id, |d| d.access = Access::All).unwrap();
    let err = peer.mint_invite(DeviceKind::Computer, true).await.unwrap_err();
    assert_eq!(err.code, Some(Reason::CapabilityDenied));

    let (minted_code, _until) = peer.mint_invite(DeviceKind::Computer, false).await.unwrap();
    let (_id_b, comp_b) = Peer::pair(&minted_code, "Mac Mini").await.unwrap();
    assert_eq!(comp_b.name, "Mac de prueba");
    assert_eq!(host.devices().len(), 2);

    // Remote claim + fenced send + local detach -> stale claim_id fails with Reason::ClaimReleased.
    peer.claim("t", "cap-1", "Capitán", "clm-99").await.unwrap();
    peer.send("t", "avanza", "clm-99").await.unwrap();
    *desk.active_claim.lock().unwrap() = None; // Simulate user clicking "Soltar" locally
    let send_err = peer.send("t", "otra cosa", "clm-99").await.unwrap_err();
    assert_eq!(send_err.code, Some(Reason::ClaimReleased));
    let stop_err = peer.stop("t", "clm-99").await.unwrap_err();
    assert_eq!(stop_err.code, Some(Reason::ClaimReleased));
}
