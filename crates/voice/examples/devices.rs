//! Says what there is to listen with. It opens nothing.
fn main() {
    for one in bruh_voice::microphones() {
        let marks = [(one.chosen, "elegido"), (one.built_in, "propio"), (one.wireless, "inalámbrico")];
        println!("{} [{}]", one.name, marks.iter().filter(|m| m.0).map(|m| m.1).collect::<Vec<_>>().join(", "));
    }
    println!("Audífonos: {}", if bruh_voice::headphones() { "sí" } else { "no" });
}
