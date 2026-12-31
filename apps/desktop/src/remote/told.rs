//! What the computer has, in the words the phone reads.
use super::*;

/// The newest messages as the phone reads them: a reply is told apart from the words, whether the window wrote it inside them or
/// a model marked it.
/// The words of a message, without what they quoted.
pub(super) fn said(text: &str) -> String { Quote::unwrap(text).map_or_else(|| text.to_owned(), |(_, rest)| rest) }
/// What was said while it works and it has not read yet, with the id each will have in the conversation.
pub(super) fn coming(s: &bruh_core::desk::State, place: &str) -> Vec<words::Item> {
    let since = s.live.get(place).map(|l| l.started).or_else(|| s.crew.live.get(place.strip_prefix(ASKS)?).map(|r| r.started)).unwrap_or_default() as u64;
    // What tells that it was heard goes with it, and not as something answered apart.
    let heard = |id: &str| s.quick.get(place).into_iter().flatten().filter(|q| q.extra_id == id && !q.pending && !q.answer.trim().is_empty()).map(|q| words::Quick { question: String::new(), ..quick(&q.id, "", &q.answer, q.client, &q.model) }).collect();
    [&s.adding, &s.queue].iter().filter_map(|q| q.get(place)).flatten().map(|e| words::Item { id: e.id.clone(), mine: true, text: said(&e.text), at: since, waiting: true, quick: heard(&e.id), ..words::Item::default() }).collect()
}
/// What is answered apart while it works, as the window shows it: what already went into the task is among what waits.
pub(super) fn beside(s: &bruh_core::desk::State, place: &str) -> Vec<words::Quick> {
    let held = |id: &str| [&s.adding, &s.queue].iter().filter_map(|q| q.get(place)).flatten().any(|e| e.id == id);
    s.quick.get(place).into_iter().flatten().filter(|q| q.kind == QuickKind::Answer && !held(&q.extra_id)).map(|q| words::Quick { pending: q.pending, ..quick(&q.id, &q.question, &q.answer, q.client, &q.model) }).collect()
}
pub(super) fn quick(id: &str, question: &str, answer: &str, client: Option<Client>, model: &str) -> words::Quick {
    words::Quick { id: id.into(), question: said(question), answer: answer.into(), model: client.map(|c| model_name(c, model)).unwrap_or_default(), client: client.map(|c| c.command().to_owned()).unwrap_or_default(), pending: false }
}
/// The turn at work as one more message, and what it is writing apart from what it said between its steps.
pub(super) fn at_work(item: words::Item, turn: &str, steps: &[Step], draft: &str, whole: bool) -> (words::Item, Option<String>) {
    let sights = sights(steps, &[]);
    let (parts, rest) = strides::stretches(steps, &sights, crate::speech::split(steps, draft, true), Some(whole));
    (words::Item { id: format!("vivo-{turn}"), steps: steps.iter().map(|s| s.title.clone()).collect(), sights, parts, ..item }, rest)
}
pub(super) fn told(all: &[Item]) -> Vec<words::Item> {
    let start = all.len().saturating_sub(SHOWN);
    all[start..].iter().enumerate().map(|(n, i)| {
        let (text, reply) = match i.mine.then(|| Quote::unwrap(&i.text)).flatten() {
            Some((q, rest)) => {
                let to = reply::source(&all[..start + n], &q.text, |_| true).map(|f| f.1.id.clone()).unwrap_or_default();
                (rest, Some(words::Quote { to, author: q.name().to_owned(), text: brief(&q.text) }))
            }
            None => (if i.mine { i.text.clone() } else { bruh_core::ui::mapped(&i.text).into_owned() }, i.reply.as_ref().map(|r| words::Quote { to: r.to.clone(), author: r.author.clone(), text: brief(&r.text) })),
        };
        let model = if i.model.is_empty() { i.client.map(|c| c.name().to_owned()).unwrap_or_default() } else { bruh_core::model::nice(&i.model) };
        let handed = if i.mine || i.steps.iter().all(|s| s.pictures.is_empty()) { vec![] } else { bruh_core::outputs::produced(i) };
        let sights = sights(&i.steps, &handed);
        let (parts, rest) = if i.steps.is_empty() { (vec![], None) } else { strides::stretches(&i.steps, &sights, crate::speech::split_item(i), None) };
        // Which automation found it, as the window says over it. One with nothing to tell says it in its own words.
        let title = i.ran.as_ref().filter(|r| r.quiet == 0).map(|r| format!("**{}**\n\n", tf!("Corrí «{name}»", name = r.name))).unwrap_or_default();
        let (text, rest) = (format!("{title}{text}"), rest.map(|r| format!("{title}{r}")));
        words::Item {
            sights, parts, rest,
            id: i.id.clone(), mine: i.mine, text, model, client: i.client.map(|c| c.command().to_owned()).unwrap_or_default(), at: i.created as u64, steps: i.steps.iter().map(|s| s.title.clone()).collect(), changes: i.changes.as_ref().map(sum), failed: i.failed,
            agent: i.agent.clone(), reply, reactions: i.reactions.iter().map(|r| words::Reaction { by: r.by.clone(), emoji: r.emoji.clone() }).collect(),
            pictures: pictures(i).iter().map(|path| name_of(path)).collect(),
            files: attachments(i),
            waiting: false,
            quick: i.quick.iter().map(|q| quick(&q.id, &q.question, &q.answer, q.client, &q.model)).collect(),
        }
    }).collect()
}
/// What the user sent since then —how many messages, in how many conversations and the folder that got most— and the work
/// done about it. What Bruh wrote by himself is not theirs, but the answers to it were still work.
pub(super) fn day<'a>(talks: impl Iterator<Item = (&'a str, Option<&'a str>, &'a [Item])>, from: f64) -> Option<words::Day> {
    let mut all = words::Day::default();
    let mut projects: HashMap<&str, u32> = HashMap::new();
    let mut models: HashMap<(String, &str), u32> = HashMap::new();
    let mut seconds = 0.0;
    for (_, project, items) in talks {
        let mut sent = 0;
        for item in items.iter().rev().take_while(|i| i.created >= from) {
            if item.mine { sent += u32::from(!item.auto); continue; }
            seconds += item.seconds;
            // A turn cut in two by what the user added is one answer: its time and its model are on the end of it.
            let Some(client) = item.client.filter(|_| !item.part) else { continue };
            let model = if item.model.is_empty() { client.name().to_owned() } else { bruh_core::model::nice(&item.model) };
            *models.entry((model, client.command())).or_default() += 1;
        }
        if sent == 0 { continue; }
        all.sent += sent;
        all.talks += 1;
        if let Some(project) = project { *projects.entry(project).or_default() += sent; }
    }
    // Between two alike, always the same one.
    all.project = projects.into_iter().max_by_key(|(path, sent)| (*sent, *path)).map(|(path, _)| name_of(path)).unwrap_or_default();
    if let Some(((model, client), _)) = models.into_iter().max_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0))) { (all.model, all.client) = (model, client.into()); }
    all.seconds = f64::round(seconds) as u32;
    (all.sent > 0).then_some(all)
}
/// It works with a file that usually holds keys.
pub(super) fn hidden(step: &Step) -> bool { step.detail.split(|c: char| c.is_whitespace() || "\"'=<>|;()".contains(c)).any(|word| !word.is_empty() && review::secret(word)) }
/// The steps as the phone reads them, the last ones that fit, and how many stayed here.
pub(super) fn shown(all: &[Step]) -> (Vec<words::Step>, u32) {
    let mut room = SAID;
    let mut out: Vec<words::Step> = all.iter().rev().take(STEPS).map_while(|step| {
        // A file that usually holds keys: neither what was asked of it nor what it said leaves.
        let hidden = hidden(step);
        let detail: String = if hidden { String::new() } else { review::veiled(&step.detail).chars().take(DETAIL).collect() };
        let output = if hidden { String::new() } else { review::veiled(&plain(&step.output)) };
        room = room.checked_sub(detail.len() + output.len())?;
        let kind = json!(step.kind).as_str().unwrap_or("tool").to_owned();
        Some(words::Step { kind, title: review::veiled(&bruh_core::clients::said_title(&step.title)), detail, output, running: step.running, failed: step.failed, hidden })
    }).collect();
    out.reverse();
    let more = (all.len() - out.len()) as u32;
    (out, more)
}
/// Without the codes of colour a terminal writes, and each line as what was written over it left it.
pub(super) fn plain(said: &str) -> String {
    static CODES: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)?|[()].)").expect("a fixed pattern"));
    CODES.replace_all(said, "").split('\n').map(|line| line.trim_end_matches('\r').rsplit('\r').next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}
/// A file an answer handed over, if it may leave: it is there, it is not one that holds keys, and one the answer made in its
/// project stays inside it, also through a link.
pub(super) fn handed(item: &Item, path: &str) -> Result<(std::path::PathBuf, u64), String> {
    let gone = t!("Ese archivo ya no está en el ordenador.");
    let real = Path::new(path).canonicalize().map_err(|_| gone)?;
    if let Some(c) = item.changes.as_ref().filter(|c| !item.files.iter().any(|f| f == path) && !c.folder.is_empty()) {
        if !Path::new(&c.folder).canonicalize().is_ok_and(|folder| real.starts_with(folder)) { return Err(gone.into()); }
    }
    if review::secret(path) || review::secret(&real.to_string_lossy()) { return Err(t!("Aquí suele haber claves: míralo en el ordenador.").into()); }
    let about = std::fs::metadata(&real).map_err(|_| gone)?;
    if !about.is_file() { return Err(gone.into()); }
    Ok((real, about.len()))
}
/// Whether a path has an image extension that `pictures` sends directly.
pub(super) fn is_picture(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| ["png", "jpg", "jpeg", "gif", "webp", "heic"].contains(&e.to_string_lossy().to_lowercase().as_str()))
}
/// The pictures that go with a message and that a phone can draw: what the user attached, or what the answer hands over.
pub(super) fn pictures(item: &Item) -> Vec<String> {
    let all = if item.mine { item.files.clone() } else { bruh_core::outputs::produced(item) };
    all.into_iter().filter(|path| is_picture(path)).take(PICTURES).collect()
}
/// What the agent saw with its tools, each with a name that is the same while it works and once it has ended. What is handed over is
/// already seen with the answer: it is not told twice, as in the window.
fn seen<'a>(steps: &'a [Step], handed: &'a [String]) -> impl Iterator<Item = (String, usize, &'a bruh_core::pictures::Picture)> {
    steps.iter().enumerate().flat_map(move |(at, s)| s.pictures.iter().enumerate()
        .filter(move |(_, p)| s.tool != "show_files" || !handed.contains(&p.path)).map(move |(n, p)| (format!("{} {n}", s.id), at, p)))
}
/// The last ones: a turn of hours may have hundreds, and the list travels with every change of the conversation.
pub(super) fn sights(steps: &[Step], handed: &[String]) -> Vec<words::Sight> {
    let mut all: Vec<_> = seen(steps, handed).map(|(id, at, p)| words::Sight { id, wide: p.wide, high: p.high, step: at as u32 }).collect();
    all.drain(..all.len().saturating_sub(SIGHTS));
    all
}
/// Where the one with that name is.
pub(super) fn sighted(steps: &[Step], id: &str) -> Option<String> { seen(steps, &[]).find(|(name, ..)| name == id).map(|(.., p)| p.path.clone()) }
/// A picture no longer than `side`, or as it is when it is already small. What moves goes whole: smaller it would stand still.
pub(super) fn fitted(data: Vec<u8>, side: u32) -> Vec<u8> {
    if side == 0 || data.starts_with(b"GIF8") { return data; }
    let Some((w, h)) = image::ImageReader::new(std::io::Cursor::new(&data)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()) else { return data };
    if w.max(h) <= side && data.len() < 300_000 || w.max(h) > 16_384 { return data; }
    let Ok(whole) = image::load_from_memory(&data) else { return data };
    let small = if w.max(h) > side { whole.resize(side, side, image::imageops::FilterType::Triangle) } else { whole };
    let mut out = std::io::Cursor::new(Vec::new());
    // A capture has nothing to see through; what has, keeps it.
    let clear = small.color().has_alpha() && small.to_rgba8().pixels().any(|p| p[3] < 255);
    let made = if clear { small.write_to(&mut out, image::ImageFormat::Png).is_ok() }
        else { image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 84).encode_image(&small.to_rgb8()).is_ok() };
    let out = out.into_inner();
    if made && out.len() < data.len() { out } else { data }
}
/// How the phone should present a non-picture attachment: `video`, `audio` or `file`.
pub(super) fn media_kind(path: &str) -> &'static str {
    match crate::cards::files::kind(Path::new(path)) {
        crate::cards::files::Media::Video => "video",
        crate::cards::files::Media::Audio => "audio",
        _ => "file",
    }
}
/// Non-image files that go with a message (videos, audio and documents), validated before leaving the computer.
pub(super) fn attachments(item: &Item) -> Vec<words::Attachment> {
    let all = if item.mine { item.files.clone() } else { bruh_core::outputs::produced(item) };
    all.into_iter().enumerate().filter_map(|(index, path)| {
        if is_picture(&path) { return None; }
        let (_, size) = handed(item, &path).ok()?;
        let name = name_of(&path);
        if name.is_empty() { return None; }
        Some(words::Attachment { index: index as u32, name, size, kind: media_kind(&path).into() })
    }).take(ATTACHMENTS).collect()
}
/// Told by its first bytes, whatever its name says: nothing but a picture leaves this way.
pub(super) fn pictured(data: &[u8]) -> bool {
    data.starts_with(b"\x89PNG") || data.starts_with(&[0xff, 0xd8, 0xff]) || data.starts_with(b"GIF8")
        || data.len() > 12 && (&data[..4] == b"RIFF" && &data[8..12] == b"WEBP" || &data[4..8] == b"ftyp" && [b"heic", b"heix", b"mif1"].iter().any(|kind| &data[8..12] == *kind))
}
/// The lines of a patch as the phone draws them, up to what is worth sending.
pub(super) fn rows(patch: &str) -> words::Diff {
    let mut all = review::lines(patch);
    if all.is_empty() { return words::Diff { note: patch.to_owned(), ..words::Diff::default() }; }
    // Nothing is left out above the first line.
    if all.len() > 1 && all[0].kind == Kind::Gap && all[0].old.unwrap_or(0) <= 1 && all[0].new.unwrap_or(0) <= 1 { all.remove(0); }
    let (mut size, mut longer) = (0, false);
    let rows = all.into_iter().enumerate().take_while(|(n, line)| {
        size += line.shown.len();
        longer = *n >= ROWS || size > PATCH;
        !longer
    }).map(|(_, line)| words::Row {
        kind: match line.kind { Kind::Same => 0, Kind::Added => 1, Kind::Removed => 2, Kind::Gap => 3 },
        old: line.old.unwrap_or(0), new: line.new.unwrap_or(0),
        mark: line.mark.map(|(a, b)| vec![a as u32, b as u32]).unwrap_or_default(), text: line.shown,
    }).collect();
    words::Diff { rows, longer, note: String::new() }
}
/// The last tasks and what all of them spent, the one at work at the end.
pub(super) fn spending(spent: &[crew::Spent], live: Option<u64>) -> words::Spending {
    let all: Vec<u64> = spent.iter().map(crew::Spent::total).chain(live).collect();
    words::Spending { tasks: spent.len() as u32, total: all.iter().sum(), now: live.is_some(), bars: all[all.len().saturating_sub(TASKS)..].to_vec() }
}
pub(super) fn first_line(text: &str) -> String { text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(120).collect() }
/// The limits of a client: those of all its models first, then those of only some, such as the ones of Anthropic in Antigravity.
pub(super) fn spent(client: Client, windows: &[(String, f64, f64)], kept: Option<&(String, Vec<(String, f64, f64)>)>) -> Vec<words::Usage> {
    let (plan, apart) = kept.map(|(plan, apart)| (plan.as_str(), apart.as_slice())).unwrap_or_default();
    windows.iter().chain(apart).map(|(span, used, resets)| words::Usage {
        name: client.name().into(), span: span.clone(), used: *used as f32, resets: (*resets > 0.0).then_some(*resets as u64), plan: plan.into(), minutes: minutes(span),
    }).collect()
}
/// How long a window lasts, by its name: the clients say it in words.
pub(super) fn minutes(span: &str) -> u32 {
    let span = span.to_lowercase();
    if span.starts_with("semana") { return 7 * 24 * 60; }
    let mut words = span.split_whitespace();
    let count: u32 = words.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    match words.next() { Some(unit) if unit.starts_with('h') => count * 60, Some(unit) if unit.starts_with("día") => count * 24 * 60, _ => 0 }
}
/// What was chosen, as the phone reads it: nothing chosen is all empty.
pub(super) fn chosen(engine: &Engine) -> words::Engine { if engine.automatic() { words::Engine::default() } else { words::Engine { client: key_of(engine.client), model: engine.model.clone(), effort: engine.effort.clone() } } }
pub(super) fn key_of(client: Client) -> String { serde_json::to_value(client).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default() }
