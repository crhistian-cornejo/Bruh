use super::{Tone::{self, *}, column, ink, language};

fn of<'a>(text: &'a str, language: &str) -> Vec<(&'a str, Tone)> { ink(text, language, 100_000).into_iter().map(|(r, t)| (&text[r], t)).collect() }
/// Each piece has that colour from end to end; `None` asks for plain ink.
fn check(language: &str, text: &str, wanted: &[(&str, Option<Tone>)]) {
    let spans = ink(text, language, 100_000);
    for &(piece, tone) in wanted {
        let at = text.find(piece).unwrap_or_else(|| panic!("{language}: falta «{piece}»"));
        for i in at..at + piece.len() {
            if piece.as_bytes()[i - at].is_ascii_whitespace() { continue; }
            let got = spans.iter().find(|s| s.0.contains(&i)).map(|s| s.1);
            assert_eq!(got, tone, "{language}: «{piece}» en el byte {i}: {:?}", of(text, language));
        }
    }
}

#[test]
fn words_strings_and_comments_take_their_colour() {
    let all = of("let a = foo(\"http://x\", 12) // fin", "swift");
    assert_eq!(all, [("let", Keyword), ("foo", Call), ("\"http://x\"", Str), ("12", Number), ("// fin", Comment)]);
    assert_eq!(of("x = \"a#b\" # nota", "py"), [("\"a#b\"", Str), ("# nota", Comment)]);
    assert_eq!(of("{\"a\": true}", "json"), [("\"a\"", Type), ("true", Keyword)]);
    assert!(of("hola", "").is_empty());
}
#[test]
fn files_say_their_language() {
    for (name, lang) in [("a.ts", "typescript"), ("a.TSX", "typescript"), ("a.jsx", "javascript"), ("a.rs", "rust"), ("a.cpp", "cpp"), ("a.h", "c"), ("Package.swift", "swift"), ("a.py", "python"), ("a.go", "go"), ("a.java", "java"), ("a.kt", "kotlin"), ("a.cs", "csharp"), ("a.rb", "ruby"), ("a.php", "php"), ("a.sql", "sql"), ("a.html", "html"), ("a.css", "css"), ("a.json", "json"), ("a.yaml", "yaml"), ("a.toml", "toml"), ("a.sh", "shell")] {
        assert_eq!(language(std::path::Path::new(name)), Some(lang), "{name}");
    }
    assert_eq!(language(std::path::Path::new("/a/x.png")), None);
}
#[test]
fn typescript_and_tsx() {
    check("ts", "const a: string = `hola ${user.name ?? \"tú\"} // no`; // sí\nif (a < b && c > 0) {}\nfunction f<T>(x: T): Array<T> { return [x] }\nconst re = /\\/\\/ 'x'/g, n = a / 2;",
        &[("const", Some(Keyword)), ("string", Some(Type)), ("`hola ", Some(Str)), ("user", None), ("\"tú\"", Some(Str)), (" // no`", Some(Str)), ("// sí", Some(Comment)), ("if", Some(Keyword)), ("Array", Some(Type)), ("return", Some(Keyword)), ("/\\/\\/ 'x'/g", Some(Str)), ("2", Some(Number))]);
    check("tsx", "const f = <T,>(x: T) => x;\nexport const A = () => (\n  <div className=\"x\" onClick={() => go(1)}>\n    Don't stop, can't // no {count} <br />\n  </div>\n);",
        &[("<div", Some(Keyword)), ("className", Some(Number)), ("\"x\"", Some(Str)), ("go", Some(Call)), ("Don't stop, can't // no", None), ("<br", Some(Keyword)), ("</div", Some(Keyword)), ("export", Some(Keyword))]);
    check("jsx", "return <>{items.map(i => <Item key={i.id} name='a' />)}</>;", &[("return", Some(Keyword)), ("<Item", Some(Keyword)), ("'a'", Some(Str)), ("map", Some(Call))]);
    // A type given in angle brackets is not a tag.
    check("ts", "const x = <any>value; // fin\nconst y = 1;", &[("// fin", Some(Comment)), ("1", Some(Number))]);
}
#[test]
fn rust_and_cpp() {
    check("rs", "#[derive(Debug)]\nfn get<'a>(x: &'a str) -> u8 { let c = 'x'; let r = r#\"say \"hi\" // no\"#; println!(\"{}\n two\", 10u8) } /* a /* b */ c */ let",
        &[("#[derive(Debug)]", Some(Attribute)), ("'a", Some(Attribute)), ("str", Some(Type)), ("u8", Some(Type)), ("'x'", Some(Str)), ("r#\"say \"hi\" // no\"#", Some(Str)), ("println!", Some(Call)), ("\"{}\n two\"", Some(Str)), ("10u8", Some(Number)), ("/* a /* b */ c */", Some(Comment))]);
    check("cpp", "#include <vector>\nauto s = R\"x(a \")\" // b)x\"; int n = 1'000'000; // it's\nchar c = '\\''; Widget w;",
        &[("#include", Some(Attribute)), ("<vector>", Some(Str)), ("R\"x(a \")\" // b)x\"", Some(Str)), ("int", Some(Keyword)), ("1'000'000", Some(Number)), ("// it's", Some(Comment)), ("'\\''", Some(Str)), ("Widget", Some(Type))]);
    check("h", "/* don't\n   stop */\nstruct S { unsigned n; };", &[("/* don't\n   stop */", Some(Comment)), ("struct", Some(Keyword)), ("unsigned", Some(Keyword))]);
}
#[test]
fn swift_python_go_java_kotlin_csharp() {
    check("swift", "@State var a = #\"a \"q\" // b\"#\nlet m = \"\"\"\n  it's // text\n  \"\"\"\nstruct V: View {}", &[("@State", Some(Attribute)), ("#\"a \"q\" // b\"#", Some(Str)), ("it's // text", Some(Str)), ("View", Some(Type)), ("struct", Some(Keyword))]);
    check("py", "def f(x):\n    \"\"\"Doc # not\n    's'\"\"\"\n    return f\"{x}\" + r'\\d' # it's\n@wraps\nclass A: pass",
        &[("def", Some(Keyword)), ("\"\"\"Doc # not\n    's'\"\"\"", Some(Str)), ("'\\d'", Some(Str)), ("# it's", Some(Comment)), ("@wraps", Some(Attribute)), ("pass", Some(Keyword))]);
    check("go", "var s = `raw \\ \"x\"\n// no`\nfunc f() (int, error) { return 0x1F, nil } // si", &[("`raw \\ \"x\"\n// no`", Some(Str)), ("func", Some(Keyword)), ("int", Some(Type)), ("error", Some(Type)), ("0x1F", Some(Number)), ("// si", Some(Comment))]);
    check("java", "@Override public List<String> f() { var t = \"\"\"\n  // x\n  \"\"\"; return null; } /** doc */", &[("@Override", Some(Attribute)), ("List", Some(Type)), ("// x", Some(Str)), ("/** doc */", Some(Comment)), ("null", Some(Keyword))]);
    check("kt", "data class P(val n: Int = 10L)\nval `is` = \"a ${n}\" // c", &[("data", Some(Keyword)), ("Int", Some(Type)), ("10L", Some(Number)), ("\"a ${n}\"", Some(Str)), ("// c", Some(Comment))]);
    check("cs", "var p = @\"C:\\dir\\\" + 1; var q = @\"say \"\"hi\"\" // no\";\n#region X\npublic record R(string Name); // ok", &[("@\"C:\\dir\\\"", Some(Str)), ("1", Some(Number)), ("@\"say \"\"hi\"\" // no\"", Some(Str)), ("#region", Some(Attribute)), ("record", Some(Keyword)), ("// ok", Some(Comment))]);
}
#[test]
fn ruby_php_sql_shell() {
    check("rb", "def f\n  s = <<~SQL\n    it's # not\n  SQL\n  puts \"#{s}\" # yes\nend\n=begin\nx\n=end", &[("def", Some(Keyword)), ("it's # not", Some(Str)), ("\"#{s}\"", Some(Str)), ("# yes", Some(Comment)), ("end", Some(Keyword)), ("=begin\nx\n=end", Some(Comment))]);
    check("php", "<?php\n$a = 'x // y'; # c\n/* d */ function f() { return $a; }", &[("$a", Some(Type)), ("'x // y'", Some(Str)), ("# c", Some(Comment)), ("/* d */", Some(Comment)), ("function", Some(Keyword))]);
    check("sql", "SELECT name, COUNT(*) FROM t -- it's\nWHERE a = 'x -- y''z' /* c */ LIMIT 5;", &[("SELECT", Some(Keyword)), ("-- it's", Some(Comment)), ("'x -- y'", Some(Str)), ("/* c */", Some(Comment)), ("LIMIT", Some(Keyword)), ("5", Some(Number))]);
    check("sh", "n=${#x}; echo \"$HOME # no\" $1 # yes\ncat <<'EOF'\n it's // here\nEOF\nif true; then echo 'a\\'; fi\necho http://x/y don\\'t", &[("echo", Some(Keyword)), ("\"$HOME # no\"", Some(Str)), ("$1", Some(Type)), ("# yes", Some(Comment)), (" it's // here", Some(Str)), ("then", Some(Keyword)), ("'a\\'", Some(Str)), ("fi", Some(Keyword)), ("http://x/y", None)]);
}
#[test]
fn markup_styles_and_data() {
    check("html", "<!DOCTYPE html>\n<p class=\"a\">It's < 3 and can't</p><!-- 'x' -->\n<script>const s = '</p>'; // c\n</script><style>a { color: #fff; }</style>",
        &[("<p", Some(Keyword)), ("class", Some(Number)), ("\"a\"", Some(Str)), ("It's < 3 and can't", None), ("<!-- 'x' -->", Some(Comment)), ("const", Some(Keyword)), ("'</p>'", Some(Str)), ("// c", Some(Comment)), ("color", Some(Type)), ("#fff", Some(Number))]);
    check("css", "@media (max-width: 600px) {\n  a:hover { margin: 0 1.5rem; background: url(http://x/y.png); content: \"/* no */\"; } /* si */\n}",
        &[("@media", Some(Attribute)), ("600px", Some(Number)), ("margin", Some(Type)), ("1.5rem", Some(Number)), ("\"/* no */\"", Some(Str)), ("/* si */", Some(Comment))]);
    check("json", "{\"url\": \"http://x\", \"n\": -1.5e3, \"ok\": null}", &[("\"url\"", Some(Type)), ("\"http://x\"", Some(Str)), ("1.5e3", Some(Number)), ("null", Some(Keyword))]);
    check("yaml", "name: it's fine # note\n- id: \"a # b\"\n  on: true", &[("name", Some(Type)), ("it's fine", None), ("# note", Some(Comment)), ("id", Some(Type)), ("\"a # b\"", Some(Str)), ("true", Some(Keyword))]);
    check("toml", "[package] # p\nname = 'a#b'\nn = { v = 1 }\ndoc = \"\"\"\n# no\n\"\"\"", &[("[package]", Some(Keyword)), ("# p", Some(Comment)), ("name", Some(Type)), ("'a#b'", Some(Str)), ("v", Some(Type)), ("# no", Some(Str))]);
    check("md", "# Título\n\n- uno con `x = 1` y [enlace](http://a)\n> cita\n```sh\nls\n```", &[("# Título", Some(Keyword)), ("`x = 1`", Some(Str)), ("[enlace](http://a)", Some(Type)), ("> cita", Some(Comment)), ("ls", Some(Str))]);
}
#[test]
fn a_diff_reads_each_run_whole() {
    let pairs = bruh_core::review::pairs_of("@@ -1,3 +1,3 @@\n /* uno\n dos // tres\n */ let a = 1\n@@ -9 +9 @@\n+let b = 2 /* sin cerrar\n@@ -20 +20 @@\n+let c = 3\n");
    let new = column(&pairs, false, "rust");
    fn found<'a>(pairs: &[bruh_core::review::Pair], new: &[Vec<(std::ops::Range<usize>, Tone)>], piece: &'a str) -> Vec<(&'a str, Tone)> {
        let i = pairs.iter().position(|p| p.right.as_ref().is_some_and(|l| l.shown == piece)).unwrap();
        new[i].iter().map(|s| (&piece[s.0.clone()], s.1)).collect()
    }
    let tones = |piece| found(&pairs, &new, piece);
    assert_eq!(tones("dos // tres"), [("dos // tres", Comment)]);
    assert_eq!(tones("*/ let a = 1"), [("*/", Comment), ("let", Keyword), ("1", Number)]);
    // What one run leaves open does not reach the next one.
    assert_eq!(tones("let c = 3"), [("let", Keyword), ("3", Number)]);
}
#[test]
fn nothing_breaks_on_hostile_text() {
    for language in ["ts", "tsx", "html", "rust", "sh", "py", "cpp", "cs", "swift", "md"] {
        for text in ["é", "\"é\\", "'é", "`${", "r#\"ñ", "R\"(", "<<", "<<EOF\n", "<a", "</", "/*ñ", "@\"ñ", "#\"ñ", "\\", "x = <a>{", "<!--ñ"] { let _ = ink(text, language, 100_000); }
    }
    for deep in ["<a>".repeat(20_000) + "</a>", "`${".repeat(20_000), "x = <a b={".repeat(10_000) + "/>"] { let _ = ink(&deep, "tsx", 400_000); }
}
