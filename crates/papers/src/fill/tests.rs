//! With books made here, part by part, as Excel leaves them.
use super::*;
use std::io::{Read, Write as _};

const MAIN: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const KINDS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
struct Desk(PathBuf);
impl Desk {
    fn new(name: &str) -> Desk { let folder = std::env::temp_dir().join(format!("bruh-fill-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&folder); std::fs::create_dir_all(&folder).unwrap(); Desk(folder) }
    fn at(&self, name: &str) -> PathBuf { self.0.join(name) }
}
impl Drop for Desk { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn pack(path: &Path, parts: &[(&str, String)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (n, (name, text)) in parts.iter().enumerate() {
        // Some parts are stored without folding, as Excel does with pictures.
        let how = zip::write::SimpleFileOptions::default().compression_method(if n % 3 == 2 { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated });
        zip.start_file(*name, how).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}
fn parts(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    (0..zip.len()).map(|n| { let mut e = zip.by_index(n).unwrap(); let mut out = vec![]; e.read_to_end(&mut out).unwrap(); (e.name().unwrap().into_owned(), out) }).collect()
}
fn part(path: &Path, name: &str) -> String { String::from_utf8(parts(path).into_iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("{name}")).1).unwrap() }
fn sheet(rows: &str, after: &str) -> String { format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>{}<worksheet {MAIN} xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="x14ac" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac"><dimension ref="A1:D14"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData>{rows}</sheetData>{after}</worksheet>"#, "\r\n") }
fn relations(all: &[(&str, &str, &str)]) -> String { format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#, all.iter().map(|(id, kind, to)| format!(r#"<Relationship Id="{id}" Type="{KINDS}/{kind}" Target="{to}"/>"#)).collect::<String>()) }

/// Sales by month, a summary in another tab, a chart, a macro and a tab that is protected.
fn book(path: &Path) {
    let ventas = sheet(concat!(
        r#"<row r="1" spans="1:4" x14ac:dyDescent="0.25"><c r="A1" s="4" t="s"><v>0</v></c><c r="B1" s="4" t="s"><v>1</v></c><c r="C1" s="4" t="inlineStr"><is><t>IVA</t></is></c><c r="D1" s="4" t="inlineStr"><is><t>Total</t></is></c></row>"#,
        r#"<row r="2"><c r="A2" t="inlineStr"><is><t>Enero</t></is></c><c r="B2" s="1"><v>1000</v></c><c r="C2" s="1"><f t="shared" ref="C2:C4" si="0">B2*0.21</f><v>210</v></c><c r="D2" s="1"><f>B2+C2</f><v>1210</v></c></row>"#,
        r#"<row r="3"><c r="A3" t="inlineStr"><is><t>Febrero</t></is></c><c r="B3" s="1"><v>2000</v></c><c r="C3" s="1"><f t="shared" si="0"/><v>420</v></c><c r="D3" s="1"><f>B3+C3</f><v>2420</v></c></row>"#,
        r#"<row r="4"><c r="A4" t="inlineStr"><is><t>Marzo</t></is></c><c r="B4" s="1"><v>3000</v></c><c r="C4" s="1"><f t="shared" si="0"/><v>630</v></c><c r="D4" s="1"><f>B4+C4</f><v>3630</v></c></row>"#,
        r#"<row r="6"><c r="A6" t="inlineStr"><is><t>Suma</t></is></c><c r="B6" s="1"><f>SUM(B2:B5)</f><v>6000</v></c><c r="D6" s="1"><f>SUM(D2:D5)</f><v>7260</v></c></row>"#,
        r#"<row r="8"><c r="A8" t="inlineStr"><is><t>Juntas</t></is></c><c r="B8"/><c r="C8"/></row>"#,
        r#"<row r="9"><c r="A9" s="3"><f>TODAY()</f><v>46000</v></c><c r="B9"><f>A9+1</f><v>46001</v></c></row>"#,
        r#"<row r="10"><c r="B10"><f>CUBEVALUE("x",B2)</f><v>5</v></c><c r="C10"><f>B10+1</f><v>6</v></c></row>"#,
        r#"<row r="11"><c r="B11"><f>B2*2</f><v>999</v></c><c r="C11"><f>B11+1</f><v>1000</v></c></row>"#,
        r#"<row r="12"><c r="D12" s="3"><v>46387</v></c></row>"#,
        r#"<row r="14"><c r="A14"><f t="array" ref="A14:B14">B2:C2*2</f><v>2000</v></c><c r="B14"><v>420</v></c></row>"#),
        r#"<mergeCells count="1"><mergeCell ref="A8:C8"/></mergeCells><dataValidations count="1"><dataValidation type="whole" sqref="B2:B4"/></dataValidations><drawing r:id="rId1"/><extLst><ext uri="{x}"><x14ac:algo/></ext></extLst>"#);
    let resumen = sheet(r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Ventas</t></is></c><c r="B1" s="1"><f>Ventas!D6</f><v>7260</v></c></row><row r="2"><c r="B2" s="2"><f>B1/Objetivo</f><v>0.72599999999999998</v></c></row><row r="3"><c r="B3"><v>10000</v></c></row><row r="4"><c r="B4" t="str"><f>IF(B2&gt;0.7,"Bien","Mal &amp; peor")</f><v>Bien</v></c></row><row r="5"><c r="B5"><f>C5+Ventas!B2</f><v>0</v></c><c r="C5"><f>B5</f><v>0</v></c></row><row r="6"><c r="B6"><f>VLOOKUP("febrero",Ventas!A1:D4,4,FALSE)</f><v>2420</v></c></row>"#, "");
    let notas = sheet(r#"<row r="1"><c r="A1"><v>1</v></c><c r="B1" s="5"><v>2</v></c></row>"#, r#"<sheetProtection sheet="1"/>"#);
    let folded = [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet3.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/><Override PartName="/xl/calcChain.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", relations(&[("rId1", "officeDocument", "xl/workbook.xml")])),
        ("xl/workbook.xml", format!(r#"<workbook {MAIN}><workbookPr/><sheets><sheet name="Ventas" sheetId="1" r:id="rId1"/><sheet name="Resumen 2026" sheetId="2" r:id="rId2"/><sheet name="Notas" sheetId="3" r:id="rId3"/></sheets><definedNames><definedName name="Objetivo">'Resumen 2026'!$B$3</definedName></definedNames><calcPr calcId="191029"/><extLst><ext uri="{{y}}"/></extLst></workbook>"#)),
        ("xl/_rels/workbook.xml.rels", relations(&[("rId1", "worksheet", "worksheets/sheet1.xml"), ("rId2", "worksheet", "/xl/worksheets/sheet2.xml"), ("rId3", "worksheet", "worksheets/sheet3.xml"), ("rId4", "styles", "styles.xml"), ("rId5", "sharedStrings", "sharedStrings.xml"), ("rId6", "calcChain", "calcChain.xml")])),
        ("xl/worksheets/sheet1.xml", ventas), ("xl/worksheets/sheet2.xml", resumen), ("xl/worksheets/sheet3.xml", notas),
        ("xl/worksheets/_rels/sheet1.xml.rels", relations(&[("rId1", "drawing", "../drawings/drawing1.xml")])),
        ("xl/drawings/drawing1.xml", "<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\"/>".into()),
        ("xl/charts/chart1.xml", "<c:chartSpace xmlns:c=\"c\"><c:v>1000</c:v></c:chartSpace>".into()),
        ("xl/vbaProject.bin", "\u{1}\u{2}macro\r\n\u{0}".into()),
        ("xl/styles.xml", format!(r##"<styleSheet {MAIN}><numFmts count="1"><numFmt numFmtId="164" formatCode="#,##0.00\ &quot;€&quot;"/></numFmts><fonts count="2"><font><sz val="11"/><name val="Arial"/></font><font><b/><sz val="11"/><name val="Arial"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFFFCC00"/></patternFill></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="6"><xf/><xf numFmtId="164" applyNumberFormat="1"/><xf numFmtId="10" applyNumberFormat="1"/><xf numFmtId="14" applyNumberFormat="1"/><xf fontId="1" fillId="2" applyFont="1"/><xf applyProtection="1"><protection locked="0"/></xf></cellXfs></styleSheet>"##)),
        ("xl/sharedStrings.xml", format!(r#"<sst {MAIN} count="2" uniqueCount="2"><si><t>Mes</t></si><si><r><t>Impor</t></r><r><t>te</t></r></si></sst>"#)),
        ("xl/calcChain.xml", format!(r#"<calcChain {MAIN}><c r="D2" i="1"/></calcChain>"#)),
    ];
    pack(path, &folded);
}
fn fill(tab: &str, cell: &str, value: &str) -> Fill { Fill { tab: tab.into(), cell: cell.into(), value: value.into() } }
fn seen(o: &Outcome) -> Vec<String> { o.cells.iter().map(|(t, r, c, v)| format!("{t}!{} {v}", sheet::cell(*r, *c))).collect() }
fn lost(o: &Outcome) -> Vec<String> { o.unknown.iter().map(|(t, r, c)| format!("{t}!{}", sheet::cell(*r, *c))).collect() }
/// Volatile, not understood, that did not give what the file had, that go round, and the ones that look at them.
const LOST: [&str; 9] = ["Ventas!A9", "Ventas!B9", "Ventas!B10", "Ventas!C10", "Ventas!B11", "Ventas!C11", "Ventas!A14", "Ventas!B14", "Resumen 2026!B5"];

#[test]
fn a_book_is_read_with_its_formulas_and_its_formats() {
    let desk = Desk::new("leer");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    let mut b = Book::open(&path).unwrap();
    assert!(b.writable());
    let t = b.tab(0).unwrap();
    assert_eq!((t.rows[1].join("|"), t.rows[11][3].as_str(), t.rows[0][1].as_str()), ("Enero|1.000,00 €|210,00 €|1.210,00 €".into(), "31/12/2026", "Importe"));
    assert_eq!((t.formulas[&(1, 2)].as_str(), t.formulas[&(3, 2)].as_str(), t.formulas[&(5, 1)].as_str(), t.formulas.contains_key(&(1, 1))), ("=B2*0.21", "=B4*0.21", "=SUM(B2:B5)", false));
    assert_eq!((t.looks[&(0, 0)], t.looks[&(1, 1)].right, t.looks.get(&(1, 0))), (sheet::Look { bold: true, fill: Some(0xffcc00), right: false }, true, None));
    assert_eq!((t.numbers()[1].join("|"), t.numbers()[11][3].as_str()), ("Enero|1000|210|1210".into(), "31/12/2026"));
    let r = b.named("resumen 2026").unwrap();
    assert_eq!((r.rows[1][1].as_str(), r.rows[3][1].as_str()), ("72,60%", "Bien"));
    for what in ["1210", "1.210", "1210,00", "1.210,00 €"] { assert_eq!(b.find(what, 9).unwrap().first().map(|f| f.cell.clone()), Some("D2".into()), "{what}"); }
    assert!(b.find("121000", 9).unwrap().is_empty());
}
#[test]
fn what_depends_on_a_cell_is_worked_out_across_the_tabs() {
    let desk = Desk::new("cadena");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    let was = std::fs::read(&path).unwrap();
    let out = preview(&path, &[fill("ventas", "b3", "500")]).unwrap();
    assert_eq!(seen(&out), ["Ventas!B3 500,00 €", "Ventas!C3 105,00 €", "Ventas!D3 605,00 €", "Ventas!B6 4.500,00 €", "Ventas!D6 5.445,00 €", "Resumen 2026!B1 5.445,00 €", "Resumen 2026!B2 54,45%", "Resumen 2026!B4 Mal & peor", "Resumen 2026!B6 605"]);
    assert_eq!(lost(&out), ["Ventas!A9", "Ventas!B9"]);
    let out = preview(&path, &[fill("Ventas", "B2", "1.500")]).unwrap();
    assert_eq!(lost(&out), LOST.iter().copied().chain(["Resumen 2026!C5"]).collect::<Vec<_>>());
    assert_eq!(std::fs::read(&path).unwrap(), was);
}
#[test]
fn saving_touches_only_the_cells() {
    let desk = Desk::new("guardar");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    let was = std::fs::read(&path).unwrap();
    let before = parts(&path);
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap(); }
    let saved = save(&path, &[fill("Ventas", "B2", "1.500,5"), fill("Ventas", "A3", " Feb <b> & «más»")], &desk.at("antes")).unwrap();
    let after = parts(&path);
    assert_eq!(before.iter().map(|p| &p.0).collect::<Vec<_>>(), after.iter().map(|p| &p.0).collect::<Vec<_>>());
    let moved: Vec<&str> = before.iter().zip(&after).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.0.as_str()).collect();
    // «Resumen» changes too: its formulas give something else.
    assert_eq!(moved, ["xl/workbook.xml", "xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"]);
    let xml = part(&path, "xl/worksheets/sheet1.xml");
    for (cell, is) in [("B2", r#"<c r="B2" s="1"><v>1500.5</v></c>"#), ("C2", r#"<c r="C2" s="1"><f t="shared" ref="C2:C4" si="0">B2*0.21</f><v>315.10499999999996</v></c>"#), ("A3", r#"<c r="A3" t="inlineStr"><is><t xml:space="preserve"> Feb &lt;b&gt; &amp; «más»</t></is></c>"#),
        ("lo que no se entiende", r#"<c r="B10"><f>CUBEVALUE("x",B2)</f><v>5</v></c><c r="C10"><f>B10+1</f><v>6</v></c>"#), ("lo que no cuadra", r#"<f>B2*2</f><v>999</v></c><c r="C11"><f>B11+1</f><v>1000</v>"#), ("el final", r#"<drawing r:id="rId1"/><extLst><ext uri="{x}"><x14ac:algo/></ext></extLst></worksheet>"#), ("el principio", "standalone=\"yes\"?>\r\n<worksheet xmlns=")] { assert!(xml.contains(is), "{cell}: {xml}"); }
    // Everything that did not change is, letter by letter, where it was.
    let old = String::from_utf8(before[4].1.clone()).unwrap();
    assert_eq!(old.split("<row ").nth(4), xml.split("<row ").nth(4));
    assert!(part(&path, "xl/workbook.xml").contains(r#"<calcPr calcId="191029" fullCalcOnLoad="1"/><extLst>"#));
    // A formula did not come nor go, so the order of the formulas stays.
    assert_eq!(std::fs::read(&saved.before).unwrap(), was);
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640); }
    // What was foreseen is what is read.
    let mut b = Book::open(&path).unwrap();
    let tabs: HashMap<String, sheet::Tab> = (0..3).map(|n| b.tab(n).unwrap()).map(|t| (t.name.clone(), t)).collect();
    for (tab, row, col, text) in &saved.outcome.cells { assert_eq!(&tabs[tab].rows[*row][*col], text); }
    assert_eq!(std::fs::read_dir(&desk.0).unwrap().count(), 2);
}
#[test]
fn a_formula_comes_and_goes() {
    let desk = Desk::new("formulas");
    let path = desk.at("cuentas.xlsm");
    book(&path);
    let saved = save(&path, &[fill("Resumen 2026", "D8", "=REDONDEAR(SUMA(Ventas!B2:B4;0,5)/7;2)"), fill("Ventas", "D6", "=SUMAR.SI(A2:A4;\"<>marzo\";D2:D4)")], &desk.at("antes")).unwrap();
    assert_eq!(seen(&saved.outcome), ["Resumen 2026!D8 857.21", "Ventas!D6 3.630,00 €", "Resumen 2026!B1 3.630,00 €", "Resumen 2026!B2 36,30%", "Resumen 2026!B4 Mal & peor"]);
    let xml = part(&path, "xl/worksheets/sheet2.xml");
    assert!(xml.contains(r#"<row r="8"><c r="D8"><f>ROUND(SUM(Ventas!B2:B4,0.5)/7,2)</f><v>857.21</v></c></row></sheetData>"#), "{xml}");
    assert!(!parts(&path).iter().any(|p| p.0 == "xl/calcChain.xml") && !part(&path, "xl/_rels/workbook.xml.rels").contains("calcChain") && !part(&path, "[Content_Types].xml").contains("calcChain"));
    // One that is not worked out here is kept without a value, and says so.
    let saved = save(&path, &[fill("Resumen 2026", "E8", "=HOY()-D8"), fill("Resumen 2026", "F8", "=E8*2")], &desk.at("antes")).unwrap();
    assert!(saved.outcome.cells.is_empty() && lost(&saved.outcome).ends_with(&["Resumen 2026!E8".to_owned(), "Resumen 2026!F8".to_owned()]));
    assert!(part(&path, "xl/worksheets/sheet2.xml").contains(r#"<c r="E8"><f>TODAY()-D8</f></c>"#));
    assert_eq!(Book::open(&path).unwrap().tab(1).unwrap().formulas[&(7, 5)], "=E8*2");
}
#[test]
fn a_long_formula_and_one_of_ranges_are_worked_out() {
    let desk = Desk::new("largas");
    let path = desk.at("l.xlsx");
    let sum = vec!["A1"; 900].join("+");
    let rows = sheet(&format!(r#"<row r="1"><c r="A1"><v>2</v></c><c r="B1"><v>3</v></c><c r="C1"><f>{sum}</f><v>1800</v></c><c r="D1"><f t="array" ref="D1">SUM(A1:B1*A1:B1)</f><v>13</v></c><c r="E1"><f>{sum}+{sum}</f><v>3600</v></c><c r="F1"><f>B1/A1</f></c><c r="G1" t="b"><f>A1&lt;B1</f><v>1</v></c><c r="H1"><f>IF(G1,A1,"no")</f><v>2</v></c><c r="I1" t="str"><f>IF(A1=2,"","x")</f><v></v></c></row>"#), "");
    pack(&path, &[("_rels/.rels", relations(&[("r", "officeDocument", "xl/workbook.xml")])), ("xl/workbook.xml", format!(r#"<workbook {MAIN}><sheets><sheet name="H" sheetId="1" r:id="a"/></sheets></workbook>"#)), ("xl/_rels/workbook.xml.rels", relations(&[("a", "worksheet", "worksheets/sheet1.xml")])), ("xl/worksheets/sheet1.xml", rows), ("[Content_Types].xml", "<Types/>".into())]);
    let saved = save(&path, &[fill("H", "A1", "5")], &desk.at("antes")).unwrap();
    assert_eq!(seen(&saved.outcome), ["H!A1 5", "H!C1 4500", "H!D1 34", "H!G1 FALSO", "H!H1 no", "H!I1 x"]);
    // One too long to follow, and one that never had a value to compare with.
    assert_eq!(lost(&saved.outcome), ["H!E1", "H!F1"]);
    let xml = part(&path, "xl/worksheets/sheet1.xml");
    assert!(xml.contains(r#"</f><v>0</v></c><c r="H1" t="str"><f>IF(G1,A1,"no")</f><v>no</v></c><c r="I1" t="str"><f>IF(A1=2,"","x")</f><v>x</v></c>"#) && xml.contains("<c r=\"F1\"><f>B1/A1</f></c>"), "{xml}");
    save(&path, &[fill("H", "A1", "2")], &desk.at("antes")).unwrap();
    assert!(part(&path, "xl/worksheets/sheet1.xml").contains(r#"<c r="H1"><f>IF(G1,A1,"no")</f><v>2</v></c><c r="I1" t="str"><f>IF(A1=2,"","x")</f><v></v></c>"#));
}
#[test]
fn a_shared_formula_that_loses_its_first_cell_goes_on() {
    let desk = Desk::new("compartida");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    let saved = save(&path, &[fill("Ventas", "C2", "0")], &desk.at("antes")).unwrap();
    assert!(seen(&saved.outcome).contains(&"Ventas!D2 1.000,00 €".to_owned()));
    let xml = part(&path, "xl/worksheets/sheet1.xml");
    assert!(xml.contains(r#"<c r="C2" s="1"><v>0</v></c>"#) && xml.contains(r#"<c r="C3" s="1"><f t="shared" si="0" ref="C3:C4">B3*0.21</f><v>420</v></c>"#) && xml.contains(r#"<c r="C4" s="1"><f t="shared" si="0"/><v>630</v></c>"#), "{xml}");
    let t = Book::open(&path).unwrap().tab(0).unwrap();
    assert_eq!((t.formulas.get(&(1, 2)), t.formulas[&(2, 2)].as_str(), t.formulas[&(3, 2)].as_str()), (None, "=B3*0.21", "=B4*0.21"));
}
#[test]
fn a_cell_is_emptied_and_another_is_made() {
    let desk = Desk::new("vaciar");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    let saved = save(&path, &[fill("Ventas", "B4", ""), fill("Ventas", "B5", "250"), fill("Ventas", "D13", "01/02/2027"), fill("Ventas", "F30", "'00123"), fill("Ventas", "Z99", "")], &desk.at("antes")).unwrap();
    assert!(seen(&saved.outcome).starts_with(&["Ventas!B4 ".to_owned(), "Ventas!B5 250,00 €".into(), "Ventas!D13 01/02/2027".into(), "Ventas!F30 00123".into(), "Ventas!Z99 ".into()]));
    assert!(seen(&saved.outcome).contains(&"Ventas!B6 3.250,00 €".to_owned()));
    let xml = part(&path, "xl/worksheets/sheet1.xml");
    // The new ones take the style of the one above, and go in their order.
    assert!(xml.contains(r#"<c r="B4" s="1"/>"#) && xml.contains(r#"</row><row r="5"><c r="B5" s="1"><v>250</v></c></row><row r="6">"#) && xml.contains(r#"<row r="13"><c r="D13" s="3"><v>46419</v></c></row>"#) && xml.contains(r#"<row r="30"><c r="F30" t="inlineStr"><is><t>00123</t></is></c></row></sheetData>"#) && xml.contains(r#"<dimension ref="A1:F30"/>"#) && !xml.contains("Z99"), "{xml}");
}
#[test]
fn what_excel_would_not_let_do_is_refused_and_says_why() {
    let desk = Desk::new("negar");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    let was = std::fs::read(&path).unwrap();
    for (tab, cell, value, why) in [("Ventas", "B8", "1", "«B8» está combinada con otras: escribe en «A8»"), ("Ventas", "B14", "1", "«B14» es parte de una fórmula que llena A14:B14"), ("Ventas", "A14", "1", "A14:B14"), ("Notas", "A1", "5", "protegida"), ("Nada", "A1", "5", "Están: Ventas, Resumen 2026, Notas"),
        ("Ventas", "B", "5", "no es una celda"), ("Ventas", "XFE1", "5", "no es una celda"), ("Ventas", "E1", "=SUMITA(A1)", "E1: Excel no tiene la función «SUMITA»"), ("Ventas", "B2", "=D6", "«B2» acaba dependiendo de sí misma"), ("Ventas", "E1", "=Otra!A1", "hoja «Otra»")] {
        let said = save(&path, &[fill(tab, cell, value)], &desk.at("antes")).unwrap_err();
        assert!(said.contains(why), "{cell}: {said}");
        assert_eq!(preview(&path, &[fill(tab, cell, value)]).unwrap_err(), said);
    }
    // One of a protected tab that was left open to be written.
    assert_eq!(seen(&preview(&path, &[fill("Notas", "B1", "3")]).unwrap())[0], "Notas!B1 3");
    std::fs::write(desk.at("viejo.xls"), "x").unwrap();
    std::fs::write(desk.at("roto.xlsx"), "x").unwrap();
    assert!(preview(&desk.at("viejo.xls"), &[]).unwrap_err().contains(".xlsx") && preview(&desk.at("roto.xlsx"), &[]).unwrap_err().contains("dañada") && preview(&desk.at("nada.xlsx"), &[]).is_err() && save(&path, &[], &desk.at("antes")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), was);
    assert!(!desk.at("antes").exists());
}
#[test]
fn a_table_a_pivot_and_a_signed_book_keep_what_is_theirs() {
    let desk = Desk::new("tablas");
    let path = desk.at("tabla.xlsx");
    let rows = sheet(r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Mes</t></is></c><c r="B1" t="inlineStr"><is><t>Importe</t></is></c></row><row r="2"><c r="B2"><v>5</v></c></row><row r="3"><c r="B3"><v>7</v></c></row><row r="4"><c r="B4"><f>SUBTOTAL(109,T_1[Importe])</f><v>12</v></c></row><row r="6"><c r="A6"><f>SUM(T_1[Importe])*2</f><v>24</v></c></row>"#, "");
    let base = |signed: bool| {
        let mut all = vec![("_rels/.rels", relations(&[("r", "officeDocument", "xl/workbook.xml")])), ("xl/workbook.xml", format!(r#"<workbook {MAIN}><sheets><sheet name="H" sheetId="1" r:id="a"/><sheet name="G" sheetId="2" r:id="b"/></sheets></workbook>"#)), ("xl/_rels/workbook.xml.rels", relations(&[("a", "worksheet", "worksheets/sheet1.xml"), ("b", "chartsheet", "chartsheets/sheet1.xml")])), ("[Content_Types].xml", "<Types/>".into()),
            ("xl/worksheets/sheet1.xml", rows.clone()), ("xl/worksheets/_rels/sheet1.xml.rels", relations(&[("t", "table", "../tables/table1.xml"), ("p", "pivotTable", "../pivotTables/p.xml")])), ("xl/tables/table1.xml", format!(r#"<table {MAIN} id="1" name="T_1" displayName="T_1" ref="A1:B4" totalsRowCount="1"><tableColumns count="2"><tableColumn id="1" name="Mes"/><tableColumn id="2" name="Importe"/></tableColumns></table>"#)), ("xl/pivotTables/p.xml", format!(r#"<pivotTableDefinition {MAIN}><location ref="D1:E9"/></pivotTableDefinition>"#)), ("xl/chartsheets/sheet1.xml", "<chartsheet/>".into())];
        if signed { all.push(("_xmlsignatures/sig1.xml", "<Signature/>".into())); }
        pack(&path, &all);
    };
    base(false);
    for (tab, cell, why) in [("H", "B1", "tabla «T_1»"), ("H", "B4", "tabla «T_1»"), ("H", "D5", "tabla dinámica"), ("G", "A1", "no es una hoja de celdas")] { let said = preview(&path, &[fill(tab, cell, "1")]).unwrap_err(); assert!(said.contains(why), "{said}"); }
    assert_eq!(seen(&save(&path, &[fill("H", "B2", "10"), fill("H", "C2", "=T_1[@Importe]*2")], &desk.at("antes")).unwrap().outcome), ["H!B2 10", "H!C2 20", "H!B4 17", "H!A6 34"]);
    assert!(part(&path, "xl/worksheets/sheet1.xml").contains("<f>T_1[[#This Row],[Importe]]*2</f><v>20</v>") && part(&path, "xl/workbook.xml").contains(r#"</sheets><calcPr fullCalcOnLoad="1"/>"#));
    base(true);
    assert!(preview(&path, &[fill("H", "B2", "10")]).unwrap_err().contains("firma"));
}
#[test]
fn an_open_book_is_not_touched() {
    let desk = Desk::new("candado");
    let path = desk.at("cuentas.xlsx");
    book(&path);
    std::fs::write(desk.at("~$cuentas.xlsx"), "Ana").unwrap();
    let put = || save(&path, &[fill("Ventas", "B2", "5")], &desk.at("antes"));
    assert_eq!(put().unwrap_err(), "Está abierto en Excel: ciérralo y vuelve a aplicar.");
    std::fs::rename(desk.at("~$cuentas.xlsx"), desk.at(".~lock.cuentas.xlsx#")).unwrap();
    assert!(put().unwrap_err().contains("LibreOffice"));
    std::fs::remove_file(desk.at(".~lock.cuentas.xlsx#")).unwrap();
    let saved = put().unwrap();
    std::fs::write(desk.at("~$cuentas.xlsx"), "Ana").unwrap();
    assert!(undo(&path, &saved.before).unwrap_err().contains("Excel"));
}
#[test]
fn it_goes_back_unless_something_would_be_lost() {
    let desk = Desk::new("deshacer");
    let path = desk.at("cuentas.v2.xlsx");
    book(&path);
    let was = std::fs::read(&path).unwrap();
    let one = save(&path, &[fill("Ventas", "B2", "5")], &desk.at("antes")).unwrap();
    let middle = std::fs::read(&path).unwrap();
    let two = save(&path, &[fill("Ventas", "B2", "6")], &desk.at("antes")).unwrap();
    assert!(undo(&path, &one.before).unwrap_err().contains("cambió después"));
    undo(&path, &two.before).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), middle);
    undo(&path, &one.before).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), was);
    // The copy is not used if somebody changed it.
    let one = save(&path, &[fill("Ventas", "B2", "5")], &desk.at("antes")).unwrap();
    std::fs::write(&one.before, "otra cosa").unwrap();
    assert!(undo(&path, &one.before).unwrap_err().contains("copia"));
}
#[test]
fn nothing_is_put_over_a_file_that_changed_meanwhile() {
    let desk = Desk::new("carrera");
    let path = desk.at("a.xlsx");
    std::fs::write(&path, "nuevo").unwrap();
    assert!(disk::swap(&path, b"viejo", b"mio", |_| Ok(())).unwrap_err().contains("cambió"));
    assert!(disk::swap(&path, b"nuevo", b"mio", |_| Err("no".into())).is_err());
    assert_eq!((std::fs::read(&path).unwrap(), std::fs::read_dir(&desk.0).unwrap().count()), (b"nuevo".to_vec(), 1));
}
