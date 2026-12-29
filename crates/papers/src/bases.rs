//! The open databases of the life sciences: proteins, structures, compounds, drugs, trials, genes and what ties a gene to a
//! disease. Each answers with cards of facts that are kept, so that a figure said later can be looked for in the one it cites. They
//! ask for no key, and all that goes out is what is looked for.
use crate::{Done, scholar::sources::{Fail, escape, get, post}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(20);
/// The longest a fact is: some descriptions are whole articles.
const LONG: usize = 420;

/// A card of a database: what it says of one thing, and where it says it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record { pub base: String, pub id: String, pub name: String, pub facts: Vec<(String, String)>, pub url: String }
impl Record {
    fn new(base: Base, id: &str, name: &str, url: String) -> Record { Record { base: base.name().into(), id: id.into(), name: cut(name, 160), facts: vec![], url } }
    /// What is empty is not said.
    fn with(mut self, what: &str, said: impl Into<String>) -> Record {
        let said = said.into();
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        if !said.is_empty() { self.facts.push((what.into(), cut(&said, LONG))); }
        self
    }
    /// All it says, to look for a figure in it.
    pub fn words(&self) -> String { std::iter::once(format!("{} {}", self.id, self.name)).chain(self.facts.iter().map(|f| format!("{}: {}", f.0, f.1))).collect::<Vec<_>>().join("\n") }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base { Proteins, Structures, Compounds, Drugs, Trials, Genes, Targets }
impl Base {
    pub const ALL: [Base; 7] = [Base::Proteins, Base::Structures, Base::Compounds, Base::Drugs, Base::Trials, Base::Genes, Base::Targets];
    /// As a tool names it.
    pub fn key(self) -> &'static str { match self { Base::Proteins => "proteins", Base::Structures => "structures", Base::Compounds => "compounds", Base::Drugs => "drugs", Base::Trials => "trials", Base::Genes => "genes", Base::Targets => "targets" } }
    pub fn name(self) -> &'static str { match self { Base::Proteins => "UniProt", Base::Structures => "PDB", Base::Compounds => "PubChem", Base::Drugs => "ChEMBL", Base::Trials => "ClinicalTrials.gov", Base::Genes => "Ensembl", Base::Targets => "Open Targets" } }
    pub fn of(key: &str) -> Option<Base> { Base::ALL.into_iter().find(|b| b.key() == key) }
    /// The front of the address of its cards, without the scheme.
    fn front(self) -> &'static str {
        match self {
            Base::Proteins => "uniprot.org/uniprotkb/", Base::Structures => "rcsb.org/structure/", Base::Compounds => "pubchem.ncbi.nlm.nih.gov/compound/", Base::Drugs => "ebi.ac.uk/chembl/",
            Base::Trials => "clinicaltrials.gov/study/", Base::Genes => "ensembl.org/", Base::Targets => "platform.opentargets.org/",
        }
    }
}
/// Whether an address is of a card of one of them, and which it is, written the same way always.
pub fn card(url: &str) -> Option<String> {
    let low = url.to_lowercase();
    let rest = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://"))?.trim_start_matches("www.");
    let rest = rest.split('#').next().unwrap_or(rest);
    // Ensembl names its genes after the question mark.
    let rest = if rest.starts_with("ensembl.org/") { rest } else { rest.split('?').next().unwrap_or(rest) };
    Base::ALL.iter().any(|b| rest.strip_prefix(b.front()).is_some_and(|r| !r.is_empty())).then(|| rest.trim_end_matches('/').trim_end_matches("/entry").to_owned())
}
/// The one an address is of.
pub fn cited<'a>(all: &'a [Record], url: &str) -> Option<&'a Record> { let one = card(url)?; all.iter().find(|r| card(&r.url).as_ref() == Some(&one)) }

fn cut(text: &str, most: usize) -> String { if text.chars().count() <= most { text.to_owned() } else { format!("{}…", text.chars().take(most).collect::<String>().trim_end()) } }
fn s<'a>(v: &'a Value, path: &str) -> &'a str { v.pointer(path).and_then(Value::as_str).unwrap_or("") }
fn list<'a>(v: &'a Value, path: &str) -> &'a [Value] { v.pointer(path).and_then(Value::as_array).map_or(&[], Vec::as_slice) }
/// A number as its source wrote it, comes as one or as words.
fn n(v: &Value, path: &str) -> String { match v.pointer(path) { Some(Value::Number(n)) => n.to_string(), Some(Value::String(s)) => s.clone(), _ => String::new() } }
fn unit(said: String, unit: &str) -> String { if said.is_empty() { said } else { format!("{said} {unit}") } }
fn joined<'a>(all: impl Iterator<Item = &'a str>, most: usize) -> String {
    let all: Vec<&str> = all.filter(|t| !t.is_empty()).collect();
    let more = all.len().saturating_sub(most);
    format!("{}{}", all[..all.len() - more].join("; "), if more > 0 { format!(" (y {more} más)") } else { String::new() })
}

/// The ones a database has for some words. `species` only counts where there are species.
pub fn search(base: Base, query: &str, species: &str, count: usize) -> Done<Vec<Record>> {
    let query = query.trim();
    if query.is_empty() { return Err(t!("Falta qué buscar.").into()); }
    let found = match base {
        Base::Proteins => {
            let of = match species.trim() { "" => String::new(), one => format!(" AND (organism_name:\"{}\")", one.replace(['"', '\\'], " ")) };
            // The reviewed ones say what they are; the rest are sequences nobody has looked at.
            let ask = |reviewed: &str| get(&format!("https://rest.uniprot.org/uniprotkb/search?size={count}&format=json&fields=accession,id,protein_name,gene_names,organism_name,length,mass,cc_function,cc_subcellular_location,cc_disease,xref_pdb&query={}", escape(&format!("({}){of}{reviewed}", plain(query)))), WAIT).and_then(|b| proteins(&b).ok_or(Fail::Strange));
            ask(" AND (reviewed:true)").and_then(|all| if all.is_empty() { ask("") } else { Ok(all) })
        }
        Base::Structures => structures(query, count),
        Base::Compounds => none(get(&format!("https://pubchem.ncbi.nlm.nih.gov/rest/pug/compound/name/{}/property/Title,MolecularFormula,MolecularWeight,XLogP,TPSA,ConnectivitySMILES,InChIKey,IUPACName/JSON", escape(query)), WAIT)).and_then(|b| b.map_or(Ok(vec![]), |b| compounds(&b).ok_or(Fail::Strange))),
        Base::Drugs => get(&format!("https://www.ebi.ac.uk/chembl/api/data/molecule/search?q={}&limit={count}&format=json", escape(query)), WAIT).and_then(|b| drugs(&b).ok_or(Fail::Strange)).map(worked),
        Base::Trials => get(&format!("https://clinicaltrials.gov/api/v2/studies?query.term={}&pageSize={count}", escape(query)), WAIT).and_then(|b| trials(&b).ok_or(Fail::Strange)),
        Base::Genes => {
            let species = match species.trim().to_lowercase() { s if s.is_empty() => "homo_sapiens".to_owned(), s => s.replace(' ', "_") };
            let one = if query.to_uppercase().starts_with("ENS") { format!("id/{}", escape(query)) } else { format!("symbol/{}/{}", escape(&species), escape(query)) };
            none(get(&format!("https://rest.ensembl.org/lookup/{one}?content-type=application/json"), WAIT)).and_then(|b| b.map_or(Ok(vec![]), |b| genes(&b).ok_or(Fail::Strange)))
        }
        Base::Targets => post("https://api.platform.opentargets.org/api/v4/graphql", &json!({"query": TARGETS, "variables": {"q": query, "n": count}}), WAIT).and_then(|b| targets(&b).ok_or(Fail::Strange)),
    };
    found.map(|mut all| { all.truncate(count); all }).map_err(|f| format!("{}: {}", base.name(), f.said()))
}
/// Some say that there is nothing with an error.
fn none(said: Result<String, Fail>) -> Result<Option<String>, Fail> { match said { Err(Fail::Missing) => Ok(None), other => other.map(Some) } }
/// Without the signs that UniProt would read as part of its own language.
fn plain(query: &str) -> String { query.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().filter(|w| !["AND", "OR", "NOT"].contains(w)).collect::<Vec<_>>().join(" ") }

fn proteins(body: &str) -> Option<Vec<Record>> {
    let all: Value = serde_json::from_str(body).ok()?;
    Some(all["results"].as_array()?.iter().map(|p| {
        let id = s(p, "/primaryAccession");
        let name = [s(p, "/proteinDescription/recommendedName/fullName/value"), s(p, "/proteinDescription/submissionNames/0/fullName/value"), s(p, "/uniProtkbId")].into_iter().find(|t| !t.is_empty()).unwrap_or(id);
        let told = |kind: &str| list(p, "/comments").iter().filter(|c| s(c, "/commentType") == kind).collect::<Vec<_>>();
        let pdb: Vec<&str> = list(p, "/uniProtKBCrossReferences").iter().filter(|x| s(x, "/database") == "PDB").map(|x| s(x, "/id")).collect();
        Record::new(Base::Proteins, id, name, format!("https://www.uniprot.org/uniprotkb/{id}/entry"))
            .with("gen", joined(list(p, "/genes").iter().map(|g| s(g, "/geneName/value")), 4))
            .with("organismo", s(p, "/organism/scientificName"))
            .with("longitud", unit(n(p, "/sequence/length"), "aminoácidos"))
            .with("masa", unit(n(p, "/sequence/molWeight"), "Da"))
            .with("función", told("FUNCTION").first().map_or("", |c| s(c, "/texts/0/value")))
            .with("lugar en la célula", joined(told("SUBCELLULAR LOCATION").iter().flat_map(|c| list(c, "/subcellularLocations")).map(|l| s(l, "/location/value")), 5))
            .with("enfermedades", joined(told("DISEASE").iter().map(|c| s(c, "/disease/diseaseId")), 6))
            .with("estructuras en PDB", if pdb.is_empty() { String::new() } else { format!("{}: {}", pdb.len(), pdb[..pdb.len().min(5)].join(", ")) })
            .with("revisada", if s(p, "/entryType").contains("unreviewed") { "no" } else { "sí" })
    }).filter(|r| !r.id.is_empty()).collect())
}
fn structures(query: &str, count: usize) -> Result<Vec<Record>, Fail> {
    let ask = json!({"query": {"type": "terminal", "service": "full_text", "parameters": {"value": query}}, "return_type": "entry", "request_options": {"paginate": {"start": 0, "rows": count}}});
    // With nothing found it answers nothing at all.
    let said = post("https://search.rcsb.org/rcsbsearch/v2/query", &ask, WAIT)?;
    if said.trim().is_empty() { return Ok(vec![]); }
    let ids = entries(&said).ok_or(Fail::Strange)?;
    if ids.is_empty() { return Ok(vec![]); }
    let ask = json!({"query": "query($ids:[String!]!){entries(entry_ids:$ids){rcsb_id struct{title} exptl{method} rcsb_entry_info{resolution_combined molecular_weight polymer_entity_count_protein} rcsb_accession_info{initial_release_date} rcsb_primary_citation{pdbx_database_id_DOI}}}", "variables": {"ids": ids}});
    shapes(&post("https://data.rcsb.org/graphql", &ask, WAIT)?).ok_or(Fail::Strange)
}
fn entries(body: &str) -> Option<Vec<String>> { let all: Value = serde_json::from_str(body).ok()?; Some(all["result_set"].as_array()?.iter().map(|r| s(r, "/identifier").to_owned()).filter(|i| !i.is_empty()).collect()) }
fn shapes(body: &str) -> Option<Vec<Record>> {
    let all: Value = serde_json::from_str(body).ok()?;
    Some(all.pointer("/data/entries")?.as_array()?.iter().map(|e| {
        let id = s(e, "/rcsb_id");
        let doi = s(e, "/rcsb_primary_citation/pdbx_database_id_DOI");
        Record::new(Base::Structures, id, s(e, "/struct/title"), format!("https://www.rcsb.org/structure/{id}"))
            .with("método", joined(list(e, "/exptl").iter().map(|m| s(m, "/method")), 3))
            .with("resolución", unit(n(e, "/rcsb_entry_info/resolution_combined/0"), "Å"))
            .with("peso", unit(n(e, "/rcsb_entry_info/molecular_weight"), "kDa"))
            .with("proteínas distintas", n(e, "/rcsb_entry_info/polymer_entity_count_protein"))
            .with("publicada", s(e, "/rcsb_accession_info/initial_release_date").chars().take(10).collect::<String>())
            .with("artículo", if doi.is_empty() { String::new() } else { format!("https://doi.org/{doi}") })
    }).filter(|r| !r.id.is_empty()).collect())
}
fn compounds(body: &str) -> Option<Vec<Record>> {
    let all: Value = serde_json::from_str(body).ok()?;
    Some(all.pointer("/PropertyTable/Properties")?.as_array()?.iter().map(|c| {
        let id = n(c, "/CID");
        Record::new(Base::Compounds, &format!("CID {id}"), s(c, "/Title"), format!("https://pubchem.ncbi.nlm.nih.gov/compound/{id}"))
            .with("fórmula", s(c, "/MolecularFormula")).with("peso molecular", unit(n(c, "/MolecularWeight"), "g/mol")).with("XLogP", n(c, "/XLogP")).with("TPSA", unit(n(c, "/TPSA"), "Å²"))
            .with("nombre IUPAC", s(c, "/IUPACName")).with("SMILES", s(c, "/ConnectivitySMILES")).with("InChIKey", s(c, "/InChIKey"))
    }).collect())
}
fn drugs(body: &str) -> Option<Vec<Record>> {
    let all: Value = serde_json::from_str(body).ok()?;
    Some(all["molecules"].as_array()?.iter().map(|m| {
        let id = s(m, "/molecule_chembl_id");
        // 0.5 is an early phase 1, and -1 that nobody knows.
        let phase = n(m, "/max_phase").trim_end_matches(".0").to_owned();
        let phase = match phase.as_str() { "4" => "4 (aprobado)".into(), "-1" => "desconocida".into(), _ => phase };
        Record::new(Base::Drugs, id, [s(m, "/pref_name"), id].into_iter().find(|t| !t.is_empty()).unwrap_or(""), format!("https://www.ebi.ac.uk/chembl/explore/compound/{id}"))
            .with("tipo", s(m, "/molecule_type")).with("fase clínica más alta", phase).with("primera aprobación", n(m, "/first_approval"))
            .with("fórmula", s(m, "/molecule_properties/full_molformula")).with("peso molecular", unit(n(m, "/molecule_properties/full_mwt"), "g/mol")).with("ALogP", n(m, "/molecule_properties/alogp"))
            .with("ATC", joined(list(m, "/atc_classifications").iter().filter_map(Value::as_str), 4))
            .with("advertencia grave de la FDA", match n(m, "/black_box_warning").as_str() { "1" => "sí", _ => "" })
            .with("SMILES", s(m, "/molecule_structures/canonical_smiles"))
    }).filter(|r| !r.id.is_empty()).collect())
}
/// With how each of them works. Without that answer they are worth the same.
fn worked(all: Vec<Record>) -> Vec<Record> {
    if all.is_empty() { return all; }
    let ids = all.iter().map(|r| r.id.as_str()).collect::<Vec<_>>().join(",");
    let Ok(body) = get(&format!("https://www.ebi.ac.uk/chembl/api/data/mechanism?molecule_chembl_id__in={ids}&limit=60&format=json"), WAIT) else { return all };
    let Ok(said) = serde_json::from_str::<Value>(&body) else { return all };
    all.into_iter().map(|r| { let how = joined(list(&said, "/mechanisms").iter().filter(|m| s(m, "/molecule_chembl_id") == r.id).map(|m| s(m, "/mechanism_of_action")), 4); r.with("mecanismo", how) }).collect()
}
fn trials(body: &str) -> Option<Vec<Record>> {
    let all: Value = serde_json::from_str(body).ok()?;
    Some(all["studies"].as_array()?.iter().map(|t| {
        let p = &t["protocolSection"];
        let id = s(p, "/identificationModule/nctId");
        Record::new(Base::Trials, id, s(p, "/identificationModule/briefTitle"), format!("https://clinicaltrials.gov/study/{id}"))
            .with("estado", s(p, "/statusModule/overallStatus")).with("fase", joined(list(p, "/designModule/phases").iter().filter_map(Value::as_str), 3))
            .with("participantes", match (n(p, "/designModule/enrollmentInfo/count"), s(p, "/designModule/enrollmentInfo/type")) { (c, _) if c.is_empty() => c, (c, "ACTUAL") => format!("{c} (reales)"), (c, _) => format!("{c} (previstos)") })
            .with("enfermedades", joined(list(p, "/conditionsModule/conditions").iter().filter_map(Value::as_str), 5))
            .with("tratamientos", joined(list(p, "/armsInterventionsModule/interventions").iter().map(|i| s(i, "/name")), 5))
            .with("diseño", [s(p, "/designModule/studyType"), s(p, "/designModule/designInfo/allocation"), s(p, "/designModule/designInfo/maskingInfo/masking")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "))
            .with("mide", s(p, "/outcomesModule/primaryOutcomes/0/measure"))
            .with("inicio", s(p, "/statusModule/startDateStruct/date")).with("fin", s(p, "/statusModule/completionDateStruct/date"))
            .with("promotor", s(p, "/sponsorCollaboratorsModule/leadSponsor/name"))
            .with("resultados publicados ahí", if t["hasResults"].as_bool() == Some(true) { "sí" } else { "no" })
    }).filter(|r| !r.id.is_empty()).collect())
}
fn genes(body: &str) -> Option<Vec<Record>> {
    let g: Value = serde_json::from_str(body).ok()?;
    let id = s(&g, "/id");
    if id.is_empty() { return None; }
    let species = s(&g, "/species");
    let mut home = species.to_owned();
    if let Some(first) = home.get_mut(..1) { first.make_ascii_uppercase(); }
    let place = match (n(&g, "/seq_region_name"), n(&g, "/start"), n(&g, "/end")) { (c, a, b) if !c.is_empty() => format!("cromosoma {c}, de {a} a {b}, hebra {}", n(&g, "/strand")), _ => String::new() };
    Some(vec![Record::new(Base::Genes, id, [s(&g, "/display_name"), id].into_iter().find(|t| !t.is_empty()).unwrap_or(""), format!("https://www.ensembl.org/{}/Gene/Summary?g={id}", if home.is_empty() { "Multi" } else { &home }))
        .with("descripción", s(&g, "/description")).with("especie", species.replace('_', " ")).with("tipo", s(&g, "/biotype")).with("lugar", place)
        .with("genoma de referencia", s(&g, "/assembly_name")).with("transcrito principal", s(&g, "/canonical_transcript"))])
}
const TARGETS: &str = "query($q:String!,$n:Int!){search(queryString:$q,entityNames:[\"target\",\"disease\"],page:{index:0,size:$n}){hits{id entity name object{... on Target{approvedName biotype associatedDiseases(page:{index:0,size:8}){count rows{score disease{name}}}} ... on Disease{description associatedTargets(page:{index:0,size:8}){count rows{score target{approvedSymbol}}}}}}}}";
fn targets(body: &str) -> Option<Vec<Record>> {
    let all: Value = serde_json::from_str(body).ok()?;
    Some(all.pointer("/data/search/hits")?.as_array()?.iter().map(|h| {
        let (id, kind) = (s(h, "/id"), s(h, "/entity"));
        let scored = |rows: &str, name: &str| list(h, rows).iter().map(|r| format!("{} ({:.2})", s(r, name), r["score"].as_f64().unwrap_or(0.0))).collect::<Vec<_>>().join("; ");
        Record::new(Base::Targets, id, s(h, "/name"), format!("https://platform.opentargets.org/{kind}/{id}"))
            .with("nombre completo", s(h, "/object/approvedName")).with("tipo", s(h, "/object/biotype")).with("descripción", s(h, "/object/description"))
            .with("enfermedades asociadas", n(h, "/object/associatedDiseases/count")).with("las más asociadas (de 0 a 1)", scored("/object/associatedDiseases/rows", "/disease/name"))
            .with("genes asociados", n(h, "/object/associatedTargets/count")).with("los más asociados (de 0 a 1)", scored("/object/associatedTargets/rows", "/target/approvedSymbol"))
    }).filter(|r| !r.id.is_empty()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fact<'a>(r: &'a Record, what: &str) -> &'a str { r.facts.iter().find(|f| f.0 == what).map_or("", |f| &f.1) }
    #[test]
    fn each_base_is_read_as_it_answers() {
        let p = proteins(r#"{"results":[{"entryType":"UniProtKB reviewed (Swiss-Prot)","primaryAccession":"P01308","uniProtkbId":"INS_HUMAN","organism":{"scientificName":"Homo sapiens"},"proteinDescription":{"recommendedName":{"fullName":{"value":"Insulin"}}},"genes":[{"geneName":{"value":"INS"}}],"comments":[{"commentType":"FUNCTION","texts":[{"value":"Regulates glucose."}]}],"uniProtKBCrossReferences":[{"database":"PDB","id":"1A7F"},{"database":"PDB","id":"1AI0"}],"sequence":{"length":110,"molWeight":11981}}]}"#).unwrap();
        assert_eq!((p[0].id.as_str(), fact(&p[0], "gen"), fact(&p[0], "masa"), fact(&p[0], "estructuras en PDB"), fact(&p[0], "enfermedades")), ("P01308", "INS", "11981 Da", "2: 1A7F, 1AI0", ""));
        let e = shapes(r#"{"data":{"entries":[{"rcsb_id":"4INS","struct":{"title":"Insulin"},"exptl":[{"method":"X-RAY DIFFRACTION"}],"rcsb_entry_info":{"resolution_combined":[1.5],"molecular_weight":11.7},"rcsb_primary_citation":null}]}}"#).unwrap();
        assert_eq!((fact(&e[0], "resolución"), fact(&e[0], "peso"), fact(&e[0], "artículo")), ("1.5 Å", "11.7 kDa", ""));
        let d = drugs(r#"{"molecules":[{"molecule_chembl_id":"CHEMBL1431","pref_name":"METFORMIN","max_phase":"4.0","first_approval":1995,"black_box_warning":1,"molecule_properties":{"full_mwt":"129.17"}}]}"#).unwrap();
        assert_eq!((fact(&d[0], "fase clínica más alta"), fact(&d[0], "primera aprobación"), fact(&d[0], "advertencia grave de la FDA")), ("4 (aprobado)", "1995", "sí"));
        let t = trials(r#"{"studies":[{"protocolSection":{"identificationModule":{"nctId":"NCT1","briefTitle":"A"},"designModule":{"phases":["PHASE2"],"enrollmentInfo":{"count":42,"type":"ACTUAL"}}},"hasResults":true}]}"#).unwrap();
        assert_eq!((fact(&t[0], "participantes"), fact(&t[0], "resultados publicados ahí")), ("42 (reales)", "sí"));
        let g = genes(r#"{"species":"homo_sapiens","display_name":"BRCA1","id":"ENSG00000012048","strand":-1,"seq_region_name":"17","start":43044292,"end":43170245}"#).unwrap();
        assert_eq!((g[0].url.as_str(), fact(&g[0], "lugar")), ("https://www.ensembl.org/Homo_sapiens/Gene/Summary?g=ENSG00000012048", "cromosoma 17, de 43044292 a 43170245, hebra -1"));
        let o = targets(r#"{"data":{"search":{"hits":[{"id":"ENSG1","entity":"target","name":"BRCA1","object":{"associatedDiseases":{"count":1324,"rows":[{"score":0.8436,"disease":{"name":"breast cancer"}}]}}}]}}}"#).unwrap();
        assert_eq!((fact(&o[0], "enfermedades asociadas"), fact(&o[0], "las más asociadas (de 0 a 1)")), ("1324", "breast cancer (0.84)"));
        assert!(proteins("<html>").is_none() && targets(r#"{"errors":[]}"#).is_none() && genes("{}").is_none());
    }
    #[test]
    fn a_card_is_known_however_its_address_is_written() {
        let one = Record { url: "https://www.uniprot.org/uniprotkb/P01308/entry".into(), ..Record::default() };
        let gene = Record { url: "https://www.ensembl.org/Homo_sapiens/Gene/Summary?g=ENSG1".into(), ..Record::default() };
        let all = [one.clone(), gene.clone()];
        for url in ["https://uniprot.org/uniprotkb/P01308", "http://www.uniprot.org/uniprotkb/p01308/entry#function"] { assert_eq!(cited(&all, url), Some(&one), "{url}"); }
        assert_eq!(cited(&all, "https://www.ensembl.org/Homo_sapiens/Gene/Summary?g=ENSG1"), Some(&gene));
        assert_eq!(cited(&all, "https://www.ensembl.org/Homo_sapiens/Gene/Summary?g=ENSG2"), None);
        for no in ["https://uniprot.org/help", "https://www.rcsb.org/structure/", "https://evil.es/uniprot.org/uniprotkb/P01308", "file:///a"] { assert_eq!(card(no), None, "{no}"); }
    }
}
