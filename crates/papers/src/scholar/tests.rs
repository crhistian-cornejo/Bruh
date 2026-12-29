//! No test goes to the network: the answers are real ones, trimmed, in `tests/scholar/` (Semantic Scholar's follows its
//! documented shape, since its free pool was full).
use super::{cite::*, fetch::*, like::{rank, seed}, sources::*, *};
use bruh_lang::Lang::{En, Es, Zh};

const CROSSREF: &str = include_str!("../../tests/scholar/crossref.json");
const EUROPE: &str = include_str!("../../tests/scholar/europepmc.json");
const OPENALEX: &str = include_str!("../../tests/scholar/openalex.json");
const DOAJ: &str = include_str!("../../tests/scholar/doaj.json");
const ARXIV: &str = include_str!("../../tests/scholar/arxiv.xml");
const SEMANTIC_ONE: &str = r#"{"total":1,"data":[{"paperId":"204e3073","externalIds":{"ArXiv":"1706.03762","DBLP":"x"},"url":"https://www.semanticscholar.org/paper/204e3073","title":"Attention is All you Need","abstract":null,"venue":"Neural Information Processing Systems","year":2017,"citationCount":100000,"openAccessPdf":{"url":"","status":null},"publicationTypes":["JournalArticle","Conference"],"publicationDate":"2017-06-12","journal":{"pages":"5998-6008"},"authors":[{"authorId":"1","name":"Ashish Vaswani"},{"authorId":"2","name":"Noam M. Shazeer"}]}]}"#;

fn a(family: &str, given: &str) -> Author { Author { family: family.into(), given: given.into() } }
fn temp(name: &str) -> std::path::PathBuf { let f = std::env::temp_dir().join(format!("bruh-scholar-{name}-{}", std::process::id())); std::fs::create_dir_all(&f).unwrap(); f }

#[test]
fn crossref_says_what_is_retracted_and_what_is_a_chapter() {
    let w = crossref(CROSSREF).unwrap();
    assert_eq!(w.len(), 3);
    assert!(w[0].retracted && w[0].title.starts_with("Ileal-lymphoid") && w[0].free.is_none(), "{:?}", w[0]);
    assert_eq!((w[0].year, w[0].month, w[0].day, w[0].kind, w[0].pages.as_str(), w[0].authors[0].clone()), (Some(1998), Some(2), None, WorkKind::Article, "637-641", a("Wakefield", "AJ")));
    // A licence for mining text is not open access.
    assert!(!w[1].retracted && w[1].free.is_none() && w[1].cited == Some(1));
    assert_eq!((w[2].kind, w[2].venue.as_str(), w[2].publisher.as_str()), (WorkKind::Chapter, "Enhancing Learning through Formative Assessment and Feedback", "Routledge"));
    let open = CROSSREF.replace("https://www.springernature.com/gp/researchers/text-and-data-mining", "http://creativecommons.org/licenses/by/4.0/");
    assert_eq!(crossref(&open).unwrap()[1].free, Some(FreeCopy { url: "https://link.springer.com/content/pdf/10.1007/s10792-026-03966-3.pdf".into(), version: "publishedVersion".into(), licence: "cc-by".into() }));
    assert!(crossref("<html>").is_none() && crossref(r#"{"status":"failed"}"#).is_none());
}

#[test]
fn europe_pmc_gives_its_pdf() {
    let w = europe(EUROPE).unwrap();
    assert_eq!(w.len(), 2);
    assert_eq!((w[0].title.as_str(), w[0].pages.as_str(), w[0].year, w[0].venue.as_str(), w[0].kind), ("Systems of Assessment: Ensuring Contextual Relevance", "e70573", Some(2027), "The clinical teacher", WorkKind::Article));
    assert_eq!(w[0].free, Some(FreeCopy { url: "https://europepmc.org/articles/PMC13823436?pdf=render".into(), version: "publishedVersion".into(), licence: "cc-by-nc-nd".into() }));
    assert_eq!(w[1].authors.len(), 7);
    assert!(w[1].summary.starts_with("Background Timely"), "{}", w[1].summary);
    let retracted = EUROPE.replace("\"research-article\"", "\"Retracted Publication\"");
    assert!(europe(&retracted).unwrap()[1].retracted && !w[1].retracted);
}

#[test]
fn openalex_gives_the_open_copy_and_rebuilds_the_summary() {
    let w = openalex(OPENALEX).unwrap();
    assert_eq!((w[0].doi.as_str(), w[0].pages.as_str(), w[0].cited, w[0].authors.clone()), ("10.1007/s11092-008-9068-5", "5-31", Some(7239), vec![a("Black", "Paul"), a("Wiliam", "Dylan")]));
    assert!(w[0].free.as_ref().unwrap().url.ends_with("formative_assessment.pdf"));
    assert!(w[1].summary.starts_with("While many educators are"), "{}", w[1].summary);
    assert_eq!(w[1].free.as_ref().unwrap().licence, "cc-by-nc-nd");
}

#[test]
fn doaj_arxiv_and_semantic_scholar() {
    let d = doaj(DOAJ).unwrap();
    assert_eq!((d[0].doi.as_str(), d[0].pages.as_str(), d[0].year, d[0].month, d[0].authors[1].clone()), ("10.2196/88580", "e88580", Some(2026), Some(7), a("Al-Shamali", "Huda F")));
    assert!(d[1].free.is_some() && d[1].issue == "35");
    let x = arxiv(ARXIV).unwrap();
    assert_eq!(x.len(), 2);
    assert_eq!((x[0].arxiv.as_str(), x[0].doi.as_str(), x[0].year, x[0].month, x[0].day, x[0].kind), ("2209.15001", "10.48550/arXiv.2209.15001", Some(2022), Some(9), Some(29), WorkKind::Preprint));
    assert_eq!(x[0].authors, vec![a("Hassani", "Ali"), a("Shi", "Humphrey")]);
    assert_eq!(x[0].free.as_ref().unwrap().url, "https://arxiv.org/pdf/2209.15001");
    assert!(arxiv("<html><body>Rate exceeded</body></html>").is_none());
    let s = semantic(SEMANTIC_ONE).unwrap();
    assert_eq!((s[0].arxiv.as_str(), s[0].kind, s[0].pages.as_str(), s[0].free.clone()), ("1706.03762", WorkKind::Conference, "5998-6008", None));
    assert!(semantic(r#"{"total":0,"offset":0}"#).unwrap().is_empty() && semantic(r#"{"message":"no"}"#).is_none());
}

#[test]
fn texts_and_names_are_cleaned() {
    assert_eq!(clean("The <i>role</i> of H<sub>2</sub>O &amp; CO&#x2082; when p < 0.05 and n>3<jats:p>next</jats:p>"), "The role of H2O & CO₂ when p < 0.05 and n>3 next");
    assert_eq!(name("Ludwig van Beethoven"), a("van Beethoven", "Ludwig"));
    assert_eq!(name("World Health Organization"), a("World Health Organization", ""));
    assert_eq!(name("García López, María"), a("García López", "María"));
    assert_eq!(name("Aristotle"), a("Aristotle", ""));
    assert_eq!((arxiv_id("http://arxiv.org/abs/hep-th/9901001v12"), arxiv_id("2101.00001")), ("hep-th/9901001".into(), "2101.00001".into()));
    assert_eq!(doi("https://doi.org/10.1/AB"), "10.1/AB");
    assert!(copy("https://sci-hub.se/10.1/x", "", "").is_none() && copy("ftp://x.org/a.pdf", "", "").is_none());
    assert_eq!(copy("http://x.org/a.pdf", "", "").unwrap().url, "https://x.org/a.pdf");
}

fn work(title: &str, year: i32, family: &str, source: &str) -> Work { Work { title: title.into(), year: Some(year), authors: vec![a(family, "A")], sources: vec![source.into()], kind: WorkKind::Article, ..Work::default() } }

#[test]
fn the_same_work_is_one() {
    let mut cross = work("Formative assessment in schools", 2020, "Black", "Crossref");
    cross.doi = "10.1/ABC".into();
    cross.cited = Some(5);
    let mut open = work("Formative Assessment in Schools.", 2021, "Black", "OpenAlex");
    open.doi = "10.1/abc".into();
    open.cited = Some(9);
    open.volume = "3".into();
    open.free = copy("https://a.org/landing", "submittedVersion", "");
    let mut third = work("Formative assessment in schools", 2020, "Black", "DOAJ");
    third.retracted = true;
    third.free = copy("https://a.org/x.pdf", "publishedVersion", "");
    let all = gather("formative assessment", vec![vec![open], vec![third], vec![cross]], 10, false, None);
    assert_eq!(all.len(), 1, "{all:?}");
    let w = &all[0];
    assert_eq!((w.doi.as_str(), w.year, w.cited, w.volume.as_str(), w.retracted), ("10.1/ABC", Some(2020), Some(9), "3", true));
    assert_eq!(w.sources, ["Crossref", "OpenAlex", "DOAJ"]);
    // The PDF goes first, the page stays for later.
    assert_eq!((w.free.as_ref().unwrap().url.as_str(), w.others.len()), ("https://a.org/x.pdf", 1));
    // Two DOIs are two works, however alike; a preprint and what was published of it are one.
    let mut one = work("A very common title of a chapter", 2020, "Black", "Crossref");
    one.doi = "10.1/one".into();
    let mut two = one.clone();
    two.doi = "10.1/two".into();
    assert_eq!(gather("title", vec![vec![one.clone(), two]], 10, false, None).len(), 2);
    let mut draft = work("A very common title of a chapter", 2020, "Black", "arXiv");
    (draft.doi, draft.arxiv, draft.kind, draft.venue) = ("10.48550/arXiv.1".into(), "1".into(), WorkKind::Preprint, "arXiv".into());
    one.venue = "Journal".into();
    let all = gather("title", vec![vec![draft], vec![one]], 10, false, None);
    assert_eq!((all.len(), all[0].kind, all[0].venue.as_str(), all[0].arxiv.as_str()), (1, WorkKind::Article, "Journal", "1"));
    // Short titles never join on their own.
    assert_eq!(gather("x", vec![vec![work("Editorial", 2020, "A", "DOAJ"), work("Editorial", 2020, "A", "Crossref")]], 10, false, None).len(), 2);
}

#[test]
fn the_best_answer_goes_first() {
    let mut off = work("Something about rivers", 2020, "A", "Crossref");
    off.cited = Some(50);
    let on = work("Formative assessment and feedback", 2020, "B", "Crossref");
    let mut cited = work("Feedback in formative assessments", 2019, "C", "Crossref");
    cited.cited = Some(3000);
    let mut bad = work("Formative assessment feedback retracted study", 2020, "D", "Crossref");
    bad.retracted = true;
    let list = vec![vec![off, on.clone(), cited, bad]];
    let titles: Vec<_> = gather("formative assessment feedback", list.clone(), 10, false, None).into_iter().map(|w| w.authors[0].family.clone()).collect();
    assert_eq!(titles, ["C", "B", "D", "A"]);
    assert_eq!(gather("formative", list.clone(), 2, false, None).len(), 2);
    assert_eq!(gather("formative", list.clone(), 10, false, Some((2019, 2019))).len(), 1);
    assert!(gather("formative", list, 10, true, None).is_empty());
    assert_eq!(keywords("La evaluación formativa en la escuela"), ["evaluacion", "formativa", "escuela"]);
}

#[test]
fn file_names_are_good_on_both_systems() {
    let mut w = work("What is it? A \"test\": of/names <with> | everything*.", 2020, "Peña", "x");
    assert_eq!(file_name(&w), "Peña (2020) - What is it A test of-names with - everything.pdf");
    w.title = "長".repeat(300);
    assert!(file_name(&w).len() <= 200 && file_name(&w).starts_with("Peña (2020) - 長"));
    w.title = "a".repeat(300);
    assert!(file_name(&w).chars().count() <= 118);
    (w.authors, w.year, w.title) = (vec![], None, "Con".into());
    assert_eq!(file_name(&w), "(s. f.) - Con.pdf");
    w.authors = vec![a("CON.x", "")];
    w.year = Some(1);
    // Windows also keeps the name with an ending.
    assert!(file_name(&w).starts_with("_CON.x (1)"));
    w.authors = vec![a("../..", "")];
    assert!(!file_name(&w).starts_with('.') && !file_name(&w).contains('/'));
}

#[test]
fn only_public_places_are_asked() {
    for bad in ["http://example.org/a.pdf", "file:///etc/passwd", "https://localhost/a", "https://LOCALHOST./a", "https://a.localhost/x", "https://127.0.0.1/", "https://127.1/", "https://2130706433/", "https://0x7f000001/",
        "https://10.0.0.8/", "https://192.168.1.1/", "https://172.16.0.1/", "https://172.31.255.255/", "https://169.254.169.254/latest", "https://100.64.0.1/", "https://0.0.0.0/", "https://[::1]/", "https://[::]/", "https://[fc00::1]/", "https://[fd12::1]/", "https://[fe80::1]/", "https://[::ffff:127.0.0.1]/", "https://[64:ff9b::a00:1]/", "https://[2002:c0a8:1::]/",
        "https://router/", "https://nas.local/", "https://user@example.org/", "https://example.org@127.0.0.1/"] {
        assert!(allowed(bad).is_none(), "{bad}");
    }
    for good in ["https://arxiv.org/pdf/1706.03762", "https://europepmc.org/articles/PMC1?pdf=render", "https://8.8.8.8/a", "https://172.32.0.1/", "https://[2606:4700::1111]/"] { assert!(allowed(good).is_some(), "{good}"); }
    let base = allowed("https://a.org/j/article/view/1?x=2").unwrap();
    assert_eq!(join(&base, "/pdf/1"), "https://a.org/pdf/1");
    assert_eq!(join(&base, "download/1"), "https://a.org/j/article/view/download/1");
    assert_eq!(join(&base, "//b.org/p"), "https://b.org/p");
    assert_eq!(join(&base, "?y=1"), "https://a.org/j/article/view/1?y=1");
    assert_eq!(join(&base, "http://b.org/p"), "http://b.org/p");
    assert_eq!(announced(r#"<head><meta name="citation_pdf_url" content="https://a.org/x?a=1&amp;b=2"/></head>"#).as_deref(), Some("https://a.org/x?a=1&b=2"));
    assert!(announced("<p>nothing</p>").is_none() && announced("citation_pdf_url").is_none());
}

#[test]
fn only_a_pdf_is_kept_and_nothing_is_written_over() {
    let folder = temp("pdf");
    let part = folder.join("a.part");
    assert_eq!(pour(&mut &b"<!DOCTYPE html>"[..], &part, 100).unwrap_err(), "pdf");
    assert_eq!(pour(&mut &b"%P"[..], &part, 100).unwrap_err(), "pdf");
    assert!(!part.exists());
    assert_eq!(pour(&mut &b"%PDF-1.7 0123456789"[..], &part, 10).unwrap_err(), "heavy");
    std::fs::remove_file(&part).unwrap();
    let put = |bytes: &[u8]| { pour(&mut &bytes[..], &part, 100).unwrap(); settle(&part, &folder, "X.pdf").unwrap() };
    assert_eq!(put(b"%PDF one"), folder.join("X.pdf"));
    assert_eq!(put(b"%PDF one"), folder.join("X.pdf"));
    assert_eq!(put(b"%PDF two"), folder.join("X (2).pdf"));
    assert_eq!(put(b"%PDF two"), folder.join("X (2).pdf"));
    assert_eq!(std::fs::read(folder.join("X.pdf")).unwrap(), b"%PDF one");
    assert!(!part.exists());
    assert!(download(&Work::default(), &folder).is_err());
    let mut inside = work("t", 2020, "A", "x");
    inside.free = Some(FreeCopy { url: "https://127.0.0.1/a.pdf".into(), ..FreeCopy::default() });
    assert!(download(&inside, &folder).unwrap_err().contains("no permitida"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn what_is_saved_is_read_back_and_grows() {
    let w = europe(EUROPE).unwrap().remove(0);
    assert_eq!(serde_json::from_str::<Work>(&serde_json::to_string(&w).unwrap()).unwrap(), w);
    let old: Work = serde_json::from_str(r#"{"title":"T","kind":"hologram"}"#).unwrap();
    assert_eq!((old.title.as_str(), old.kind, old.retracted), ("T", WorkKind::Other, false));
    assert_eq!((Style::of("apa"), Style::of("APA 7"), Style::of("Chicago 17"), Style::of("x")), (Some(Style::Apa), Some(Style::Apa), Some(Style::Chicago), None));
}

// References, each checked by the rules of its manual.

fn article() -> Work {
    Work { title: "Developing the theory of formative assessment".into(), authors: vec![a("Black", "Paul"), a("Wiliam", "Dylan")], year: Some(2009), month: Some(1), venue: "Educational Assessment, Evaluation and Accountability".into(),
        volume: "21".into(), issue: "1".into(), pages: "5-31".into(), publisher: "Springer".into(), kind: WorkKind::Article, doi: "10.1007/s11092-008-9068-5".into(), ..Work::default() }
}
fn all(w: &Work, lang: bruh_lang::Lang) -> Vec<String> { Style::ALL[..6].iter().map(|s| reference(w, *s, lang)).collect() }
fn check(got: Vec<String>, want: [&str; 6]) { for (got, want) in got.iter().zip(want) { assert_eq!(got, want); } }

#[test]
fn an_article_in_every_style() {
    check(all(&article(), En), [
        "Black, P., & Wiliam, D. (2009). Developing the theory of formative assessment. *Educational Assessment, Evaluation and Accountability*, *21*(1), 5–31. https://doi.org/10.1007/s11092-008-9068-5",
        "Black, Paul, and Dylan Wiliam. “Developing the theory of formative assessment.” *Educational Assessment, Evaluation and Accountability*, vol. 21, no. 1, 2009, pp. 5–31, https://doi.org/10.1007/s11092-008-9068-5.",
        "Black, Paul, and Dylan Wiliam. 2009. “Developing the theory of formative assessment.” *Educational Assessment, Evaluation and Accountability* 21 (1): 5–31. https://doi.org/10.1007/s11092-008-9068-5.",
        "Black, P. and Wiliam, D. (2009) ‘Developing the theory of formative assessment’, *Educational Assessment, Evaluation and Accountability*, 21(1), pp. 5–31. Available at: https://doi.org/10.1007/s11092-008-9068-5.",
        "P. Black and D. Wiliam, “Developing the theory of formative assessment,” *Educational Assessment, Evaluation and Accountability*, vol. 21, no. 1, pp. 5–31, Jan. 2009, doi: 10.1007/s11092-008-9068-5.",
        "Black P, Wiliam D. Developing the theory of formative assessment. Educational Assessment, Evaluation and Accountability. 2009 Jan;21(1):5-31. doi: 10.1007/s11092-008-9068-5",
    ]);
    check(all(&article(), Es), [
        "Black, P. y Wiliam, D. (2009). Developing the theory of formative assessment. *Educational Assessment, Evaluation and Accountability*, *21*(1), 5–31. https://doi.org/10.1007/s11092-008-9068-5",
        "Black, Paul y Dylan Wiliam. “Developing the theory of formative assessment.” *Educational Assessment, Evaluation and Accountability*, vol. 21, no. 1, 2009, pp. 5–31, https://doi.org/10.1007/s11092-008-9068-5.",
        "Black, Paul y Dylan Wiliam. 2009. “Developing the theory of formative assessment.” *Educational Assessment, Evaluation and Accountability* 21 (1): 5–31. https://doi.org/10.1007/s11092-008-9068-5.",
        "Black, P. y Wiliam, D. (2009) ‘Developing the theory of formative assessment’, *Educational Assessment, Evaluation and Accountability*, 21(1), pp. 5–31. Disponible en: https://doi.org/10.1007/s11092-008-9068-5.",
        "P. Black y D. Wiliam, “Developing the theory of formative assessment,” *Educational Assessment, Evaluation and Accountability*, vol. 21, no. 1, pp. 5–31, ene. 2009, doi: 10.1007/s11092-008-9068-5.",
        "Black P, Wiliam D. Developing the theory of formative assessment. Educational Assessment, Evaluation and Accountability. 2009 ene;21(1):5-31. doi: 10.1007/s11092-008-9068-5",
    ]);
    assert_eq!(all(&article(), Zh), all(&article(), En));
    assert_eq!(reference(&article(), Style::Bibtex, En), "@article{black2009developing,\n  author = {Black, Paul and Wiliam, Dylan},\n  title = {{Developing the theory of formative assessment}},\n  journal = {Educational Assessment, Evaluation and Accountability},\n  volume = {21},\n  number = {1},\n  pages = {5--31},\n  publisher = {Springer},\n  year = {2009},\n  month = {1},\n  doi = {10.1007/s11092-008-9068-5},\n  url = {https://doi.org/10.1007/s11092-008-9068-5}\n}");
}

#[test]
fn inside_the_text() {
    let w = article();
    let cite = |s, p, l| in_text(&w, s, p, l);
    assert_eq!(cite(Style::Apa, None, En), "(Black & Wiliam, 2009)");
    assert_eq!(cite(Style::Apa, Some("8"), Es), "(Black y Wiliam, 2009, p. 8)");
    assert_eq!(cite(Style::Apa, Some("8-9"), En), "(Black & Wiliam, 2009, pp. 8–9)");
    assert_eq!(cite(Style::Mla, Some("8"), En), "(Black and Wiliam 8)");
    assert_eq!(cite(Style::Chicago, Some("8"), En), "(Black and Wiliam 2009, 8)");
    assert_eq!(cite(Style::Harvard, Some("8"), Es), "(Black y Wiliam, 2009, p. 8)");
    assert_eq!(cite(Style::Ieee, Some("8"), En), "\\[1, p. 8\\]");
    assert_eq!(cite(Style::Vancouver, None, En), "(1)");
    assert_eq!(cite(Style::Bibtex, None, En), "\\cite{black2009developing}");
    assert_eq!(in_text_at(4, Style::Ieee, None), "\\[4\\]");
    let mut three = article();
    three.authors.push(a("Lee", "Kim"));
    assert_eq!(in_text(&three, Style::Apa, None, En), "(Black et al., 2009)");
    assert_eq!(in_text(&three, Style::Mla, None, En), "(Black et al.)");
    assert_eq!(in_text(&three, Style::Chicago, None, En), "(Black, Wiliam, and Lee 2009)");
    assert_eq!(in_text(&three, Style::Harvard, None, En), "(Black, Wiliam and Lee, 2009)");
    three.authors.push(a("Cruz", "Ana"));
    assert_eq!(in_text(&three, Style::Chicago, None, En), "(Black et al. 2009)");
    assert_eq!(in_text(&three, Style::Harvard, None, En), "(Black et al., 2009)");
    let mut none = article();
    (none.authors, none.year) = (vec![], None);
    assert_eq!(in_text(&none, Style::Apa, None, En), "(“Developing the theory of,” n.d.)");
    assert_eq!(in_text(&none, Style::Apa, None, Es), "(“Developing the theory of,” s. f.)");
    assert_eq!(in_text(&none, Style::Chicago, None, En), "(“Developing the theory of”, n.d.)");
    assert_eq!(in_text(&none, Style::Harvard, None, En), "(*Developing the theory of*, no date)");
}

#[test]
fn from_no_author_to_more_than_twenty() {
    let mut w = article();
    let people = |n: usize| (1..=n).map(|i| a(&format!("Fam{i}"), "Ana María")).collect::<Vec<_>>();
    w.authors = vec![];
    assert!(reference(&w, Style::Apa, En).starts_with("Developing the theory of formative assessment. (2009). *Educational"));
    assert!(reference(&w, Style::Mla, En).starts_with("“Developing the theory of formative assessment.” *Educational"));
    assert!(reference(&w, Style::Chicago, En).starts_with("“Developing the theory of formative assessment.” 2009. *Educational"));
    assert!(reference(&w, Style::Harvard, En).starts_with("‘Developing the theory of formative assessment’ (2009), *Educational"));
    assert!(reference(&w, Style::Ieee, En).starts_with("“Developing"));
    assert!(reference(&w, Style::Vancouver, En).starts_with("Developing"));
    w.authors = people(1);
    assert!(reference(&w, Style::Apa, En).starts_with("Fam1, A. M. (2009)."));
    assert!(reference(&w, Style::Mla, En).starts_with("Fam1, Ana María. “"));
    w.authors = people(3);
    assert!(reference(&w, Style::Apa, En).starts_with("Fam1, A. M., Fam2, A. M., & Fam3, A. M. (2009)."));
    assert!(reference(&w, Style::Apa, Es).starts_with("Fam1, A. M., Fam2, A. M. y Fam3, A. M. (2009)."));
    assert!(reference(&w, Style::Mla, En).starts_with("Fam1, Ana María, et al. “"));
    assert!(reference(&w, Style::Chicago, En).starts_with("Fam1, Ana María, Ana María Fam2, and Ana María Fam3. 2009."));
    assert!(reference(&w, Style::Ieee, En).starts_with("A. M. Fam1, A. M. Fam2, and A. M. Fam3, “"));
    w.authors = people(7);
    assert!(reference(&w, Style::Ieee, En).starts_with("A. M. Fam1 et al., “"));
    assert!(reference(&w, Style::Vancouver, En).starts_with("Fam1 AM, Fam2 AM, Fam3 AM, Fam4 AM, Fam5 AM, Fam6 AM, et al. Developing"));
    w.authors = people(11);
    assert!(reference(&w, Style::Chicago, En).contains("Ana María Fam7, et al. 2009."));
    w.authors = people(20);
    assert!(reference(&w, Style::Apa, En).contains("Fam19, A. M., & Fam20, A. M. (2009)."));
    w.authors = people(23);
    let apa = reference(&w, Style::Apa, En);
    assert!(apa.contains("Fam19, A. M., . . . Fam23, A. M. (2009).") && !apa.contains("Fam20") && !apa.contains('&'), "{apa}");
    // Initials already given, and names with hyphens.
    w.authors = vec![a("Wakefield", "AJ"), a("Sartre", "Jean-Paul")];
    assert!(reference(&w, Style::Apa, En).starts_with("Wakefield, A. J., & Sartre, J.-P. (2009)."));
    assert!(reference(&w, Style::Vancouver, En).starts_with("Wakefield AJ, Sartre JP. "));
}

fn book() -> Work { Work { title: "Thinking, fast and slow".into(), authors: vec![a("Kahneman", "Daniel")], year: Some(2011), publisher: "Farrar, Straus and Giroux".into(), kind: WorkKind::Book, ..Work::default() } }

#[test]
fn a_book() {
    check(all(&book(), En), [
        "Kahneman, D. (2011). *Thinking, fast and slow*. Farrar, Straus and Giroux.",
        "Kahneman, Daniel. *Thinking, fast and slow*. Farrar, Straus and Giroux, 2011.",
        "Kahneman, Daniel. 2011. *Thinking, fast and slow*. Farrar, Straus and Giroux.",
        "Kahneman, D. (2011) *Thinking, fast and slow*. Farrar, Straus and Giroux.",
        "D. Kahneman, *Thinking, fast and slow*. Farrar, Straus and Giroux, 2011.",
        "Kahneman D. Thinking, fast and slow. Farrar, Straus and Giroux; 2011.",
    ]);
}

#[test]
fn a_chapter_of_a_book() {
    let w = Work { title: "Assessment for learning".into(), authors: vec![a("Stiggins", "Rick")], editors: vec![a("Guskey", "Thomas")], year: Some(2007), venue: "Ahead of the curve".into(), pages: "59-76".into(), publisher: "Solution Tree".into(), kind: WorkKind::Chapter, ..Work::default() };
    check(all(&w, En), [
        "Stiggins, R. (2007). Assessment for learning. In T. Guskey (Ed.), *Ahead of the curve* (pp. 59–76). Solution Tree.",
        "Stiggins, Rick. “Assessment for learning.” *Ahead of the curve*, edited by Thomas Guskey, Solution Tree, 2007, pp. 59–76.",
        "Stiggins, Rick. 2007. “Assessment for learning.” In *Ahead of the curve*, edited by Thomas Guskey, 59–76. Solution Tree.",
        "Stiggins, R. (2007) ‘Assessment for learning’, in Guskey, T. (ed.) *Ahead of the curve*. Solution Tree, pp. 59–76.",
        "R. Stiggins, “Assessment for learning,” in *Ahead of the curve*, T. Guskey, Ed. Solution Tree, 2007, pp. 59–76.",
        "Stiggins R. Assessment for learning. In: Guskey T, editor. Ahead of the curve. Solution Tree; 2007. p. 59-76.",
    ]);
    assert!(reference(&w, Style::Apa, Es).contains("En T. Guskey (Ed.), *Ahead of the curve*"));
    assert!(reference(&w, Style::Bibtex, En).starts_with("@incollection{stiggins2007assessment,"));
}

#[test]
fn a_preprint() {
    let w = Work { title: "Attention Is All You Need".into(), authors: vec![a("Vaswani", "Ashish"), a("Shazeer", "Noam")], year: Some(2017), venue: "arXiv".into(), kind: WorkKind::Preprint, arxiv: "1706.03762".into(), doi: "10.48550/arXiv.1706.03762".into(), ..Work::default() };
    check(all(&w, En), [
        "Vaswani, A., & Shazeer, N. (2017). *Attention Is All You Need*. arXiv. https://doi.org/10.48550/arXiv.1706.03762",
        "Vaswani, Ashish, and Noam Shazeer. “Attention Is All You Need.” *arXiv*, 2017, https://doi.org/10.48550/arXiv.1706.03762.",
        "Vaswani, Ashish, and Noam Shazeer. 2017. “Attention Is All You Need.” Preprint, arXiv. https://doi.org/10.48550/arXiv.1706.03762.",
        "Vaswani, A. and Shazeer, N. (2017) ‘Attention Is All You Need’. arXiv. Available at: https://doi.org/10.48550/arXiv.1706.03762.",
        "A. Vaswani and N. Shazeer, “Attention Is All You Need,” 2017, arXiv:1706.03762.",
        "Vaswani A, Shazeer N. Attention Is All You Need \\[Preprint\\]. arXiv; 2017. doi: 10.48550/arXiv.1706.03762",
    ]);
    assert!(reference(&w, Style::Bibtex, En).contains("eprint = {1706.03762},\n  archivePrefix = {arXiv}"));
}

#[test]
fn a_thesis() {
    let w = Work { title: "La evaluación formativa en primaria".into(), authors: vec![a("Quispe", "Rosa")], year: Some(2022), publisher: "Universidad Nacional".into(), kind: WorkKind::Thesis, url: "https://repo.example.edu/1".into(), ..Work::default() };
    check(all(&w, Es), [
        "Quispe, R. (2022). *La evaluación formativa en primaria* \\[Tesis, Universidad Nacional\\]. https://repo.example.edu/1",
        "Quispe, Rosa. *La evaluación formativa en primaria*. 2022. Universidad Nacional, tesis. https://repo.example.edu/1.",
        "Quispe, Rosa. 2022. “La evaluación formativa en primaria.” Tesis, Universidad Nacional. https://repo.example.edu/1.",
        "Quispe, R. (2022) *La evaluación formativa en primaria*. Tesis. Universidad Nacional. Disponible en: https://repo.example.edu/1.",
        "R. Quispe, “La evaluación formativa en primaria,” tesis, Universidad Nacional, 2022. \\[En línea\\]. Disponible: https://repo.example.edu/1",
        "Quispe R. La evaluación formativa en primaria \\[tesis\\]. Universidad Nacional; 2022. Disponible en: https://repo.example.edu/1",
    ]);
}

#[test]
fn an_organisation_without_a_year() {
    let w = Work { title: "Guidelines on sepsis: what's new?".into(), authors: vec![a("World Health Organization", "")], publisher: "World Health Organization".into(), url: "https://who.int/x".into(), kind: WorkKind::Report, ..Work::default() };
    check(all(&w, En), [
        "World Health Organization. (n.d.). *Guidelines on sepsis: what's new?* https://who.int/x",
        "World Health Organization. *Guidelines on sepsis: what's new?* World Health Organization, https://who.int/x.",
        "World Health Organization. n.d. “Guidelines on sepsis: what's new?” World Health Organization. https://who.int/x.",
        "World Health Organization (no date) *Guidelines on sepsis: what's new?* World Health Organization. Available at: https://who.int/x.",
        "World Health Organization, “Guidelines on sepsis: what's new?” World Health Organization, n.d. \\[Online\\]. Available: https://who.int/x",
        "World Health Organization. Guidelines on sepsis: what's new? World Health Organization; \\[date unknown\\]. Available from: https://who.int/x",
    ]);
}

#[test]
fn page_numbers_and_signs() {
    let mut w = article();
    w.pages = "127-41".into();
    assert!(reference(&w, Style::Apa, En).contains(", 127–141. "));
    (w.pages, w.article) = (String::new(), "364".into());
    assert!(reference(&w, Style::Apa, En).contains(", Article 364. "));
    w.article = String::new();
    w.pages = "e70573".into();
    assert!(reference(&w, Style::Apa, En).contains(", Article e70573. ") && reference(&w, Style::Apa, Es).contains(", Artículo e70573. "));
    assert!(reference(&w, Style::Chicago, En).contains("21 (1): e70573. "));
    w.title = "A *star* [of] <b> and_x & 5%".into();
    assert!(reference(&w, Style::Apa, En).contains("A \\*star\\* \\[of\\] \\<b> and\\_x & 5%. "));
    assert!(reference(&w, Style::Bibtex, En).contains("title = {{A *star* [of] <b> and\\_x \\& 5\\%}}"));
    let mut three = article();
    three.authors.push(a("Lee", "Kim"));
    assert!(reference(&three, Style::Chicago, Es).starts_with("Black, Paul, Dylan Wiliam y Kim Lee. 2009."));
    let mut loose = article();
    (loose.volume, loose.issue) = (String::new(), String::new());
    assert!(reference(&loose, Style::Vancouver, En).contains(" 2009 Jan:5-31. "));
    // Nothing known but the title: no stray signs.
    let bare = Work { title: "Solo".into(), kind: WorkKind::Article, ..Work::default() };
    check(all(&bare, En), ["Solo. (n.d.).", "“Solo.”", "“Solo.” n.d.", "‘Solo’ (no date).", "“Solo,” n.d.", "Solo. \\[date unknown\\]."]);
}
#[test]
fn the_open_store_of_pubmed_central_goes_first() {
    let all = super::fetch::ways(&["https://a.org/x.pdf", "https://pmc.ncbi.nlm.nih.gov/articles/PMC123/pdf/y.pdf", "https://europepmc.org/articles/PMC123"]);
    assert_eq!((all.len(), all[0].as_str(), all[1].as_str()), (4, "https://pmc-oa-opendata.s3.amazonaws.com/PMC123.1/PMC123.1.pdf", "https://a.org/x.pdf"));
    assert!(super::fetch::ways(&["https://a.org/PMC/x.pdf"]).len() == 1);
}

#[test]
fn a_document_says_its_own_number() {
    let of = |page: &str| { let s = seed(&[page.into()]); (s.doi, s.arxiv) };
    assert_eq!(of("Nature 2021. https://doi.org/10.1038/s41586-021-03819-2. Received"), ("10.1038/s41586-021-03819-2".into(), String::new()));
    assert_eq!(of("https://doi.org/10.1371/journal.\npone.0185809\n\nEditor: Eric").0, "10.1371/journal.pone.0185809", "broken by its column");
    assert_eq!(of("doi 10.1038/nature12373.\n2013 Macmillan").0, "10.1038/nature12373");
    assert_eq!(of("(doi: 10.1016/S0140-6736(97)11096-0)").0, "10.1016/S0140-6736(97)11096-0");
    assert_eq!(of("arXiv:1706.03762v7 [cs.CL] 2 Aug 2023").1, "1706.03762");
    assert_eq!(of("(NIPS 2017), USA.\n\narX\niv\n:1\n7\n0\n6\n.0\n3\n7\n6\n2\nv\n7\n[cs.C\nL\n]\n2\nA\nu\ng").1, "1706.03762", "turned on the margin");
    for none in ["versión 10.4 de R/Studio", "110.1234/x", "Sección 10.12/3", "arXiv: preprint", ""] { assert_eq!(of(none), (String::new(), String::new()), "{none}"); }
    // The one of a reference, pages later, is not its own.
    assert!(!seed(&["Manual de R".into(), "10.1000/ajeno".into()]).known());
}
#[test]
fn the_most_alike_go_first_and_never_itself() {
    let page = "Regression models with R for education\nRegression in education. Students learn regression with R. Students and regression models in education research, models for students.";
    let own = seed(&[page.into()]);
    let mut close = work("Teaching regression models to students", 2020, "Paz", "OpenAlex");
    close.summary = "Education research with students".into();
    let far = work("Regression of glaciers in the Andes", 2020, "Sol", "Crossref");
    let same = work("Regression models with R for education", 2019, "Luz", "Crossref");
    let got = rank(&own, "regression", vec![vec![close.clone()]], vec![far, same], 8, false, None);
    assert_eq!(got.iter().map(|w| w.authors[0].family.as_str()).collect::<Vec<_>>(), ["Paz", "Sol"]);
    // With a vague topic, a famous handbook does not go before what is alike.
    let handbook = Work { cited: Some(9000), ..work("Statistical methods", 1967, "Fama", "Crossref") };
    assert_eq!(rank(&own, "statistical methods", vec![vec![close.clone()]], vec![handbook], 8, false, None)[0].authors[0].family, "Paz");
    assert!(rank(&own, "regression", vec![vec![close]], vec![], 8, true, None).is_empty(), "only the free ones when asked");
}
#[test]
fn what_is_related_is_only_believed_of_the_same_work() {
    let body = r#"{"id":"https://openalex.org/W1","title":"Regression models with R","related_works":["https://openalex.org/W42","https://openalex.org/W7|x","mal"]}"#;
    assert_eq!(kin(body, &bare("Ana Paz. Regression Models with R. Abstract")), Some(vec!["W42".into()]));
    assert_eq!(kin(body, &bare("Another thing")), None);
    let said = SEMANTIC_ONE.replace("\"total\":1,\"data\"", "\"recommendedPapers\"");
    assert_eq!(advised(&said).unwrap()[0].arxiv, "1706.03762");
    assert!(advised("{}").is_none() && advised(r#"{"recommendedPapers":[]}"#).unwrap().is_empty());
}
