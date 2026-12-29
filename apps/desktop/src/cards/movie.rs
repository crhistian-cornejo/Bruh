//! How long a video lasts, read from the header of an MP4 or a QuickTime file. Of other containers it says nothing.
use std::{fs::File, io::{Read, Seek, SeekFrom}, path::Path};

pub fn length(path: &Path) -> f64 { File::open(path).ok().and_then(|mut f| read(&mut f)).unwrap_or(0.0) }
/// Goes from box to box without reading what they hold, down to `moov` › `mvhd`.
fn read(file: &mut (impl Read + Seek)) -> Option<f64> {
    let mut end = file.seek(SeekFrom::End(0)).ok()?;
    let mut at = 0;
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut head = [0; 16];
        file.read_exact(&mut head[..8]).ok()?;
        let (mut size, mut body) = (u32::from_be_bytes(head[..4].try_into().ok()?) as u64, 8);
        if size == 1 { file.read_exact(&mut head[8..]).ok()?; size = u64::from_be_bytes(head[8..].try_into().ok()?); body = 16; }
        if size == 0 { size = end - at; }
        if size < body || size > end - at { return None; }
        match &head[4..8] {
            b"moov" => { end = at + size; at += body; }
            b"mvhd" => {
                let mut said = [0; 32];
                file.seek(SeekFrom::Start(at + body)).ok()?;
                file.read_exact(&mut said[..20]).ok()?;
                let (scale, long) = if said[0] == 1 {
                    file.read_exact(&mut said[20..]).ok()?;
                    (u32::from_be_bytes(said[20..24].try_into().ok()?), u64::from_be_bytes(said[24..32].try_into().ok()?))
                } else { (u32::from_be_bytes(said[12..16].try_into().ok()?), u32::from_be_bytes(said[16..20].try_into().ok()?) as u64) };
                return (scale > 0).then(|| long as f64 / scale as f64);
            }
            _ => at += size,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    fn boxed(name: &[u8; 4], body: &[u8]) -> Vec<u8> { [&((body.len() + 8) as u32).to_be_bytes()[..], name, body].concat() }
    #[test]
    fn the_header_says_how_long_it_lasts() {
        let mut said = vec![0; 12];
        said.extend([600u32, 4200].iter().flat_map(|n| n.to_be_bytes()));
        let file = [boxed(b"ftyp", b"isom"), boxed(b"mdat", &[0; 64]), boxed(b"moov", &boxed(b"mvhd", &said))].concat();
        assert_eq!(super::read(&mut std::io::Cursor::new(file)), Some(7.0));
        assert_eq!(super::read(&mut std::io::Cursor::new(b"not a video at all".to_vec())), None);
    }
}
