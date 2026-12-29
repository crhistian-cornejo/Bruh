//! The code that pairs a phone: a key good for once, the fingerprint of the computer and where to find it.
use crate::{Done, PORT, identity::hex, now};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub host: String,
    pub port: u16,
}
impl Address {
    /// `host`, `host:port`, `[ipv6]` or `[ipv6]:port`. Nothing that looks like a web address or carries a user.
    pub fn parse(text: &str) -> Done<Self> {
        Self::parse_or(text, PORT)
    }
    pub(crate) fn parse_or(text: &str, usual: u16) -> Done<Self> {
        let bad = || String::from(t!("Escribe un nombre o una IP, con el puerto si hace falta."));
        let text = text.trim();
        let (host, port) = if let Some(rest) = text.strip_prefix('[') {
            let (host, tail) = rest.split_once(']').ok_or_else(bad)?;
            host.parse::<std::net::Ipv6Addr>().map_err(|_| bad())?;
            (host, if tail.is_empty() { None } else { Some(tail.strip_prefix(':').ok_or_else(bad)?) })
        } else if text.matches(':').count() == 1 {
            text.split_once(':').map(|(host, port)| (host, Some(port))).unwrap()
        } else {
            (text, None)
        };
        let port = port.map_or(Ok(usual), |port| port.parse().map_err(|_| bad()))?;
        if host.is_empty() || host.len() > 253 || port == 0 || !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:_".contains(c)) {
            return Err(bad());
        }
        Ok(Self { host: host.into(), port })
    }
}
impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.host.contains(':') { write!(f, "[{}]:{}", self.host, self.port) } else { write!(f, "{}:{}", self.host, self.port) }
    }
}

/// 100.64.0.0/10, which is what Tailscale gives.
fn tailnet(ip: Ipv4Addr) -> bool {
    ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64
}

/// Where this computer can be found: the address the user wrote, Tailscale, the networks at home and its own name, which goes on
/// being good when the router gives it another address. A public address is never offered.
pub(crate) fn addresses(port: u16, extra: Option<&Address>) -> Vec<Address> {
    let mut found: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|card| match card.ip() {
            IpAddr::V4(ip) if ip.is_private() || tailnet(ip) => Some(ip),
            _ => None,
        })
        .collect();
    found.sort_by_key(|ip| !tailnet(*ip));
    found.dedup();
    let mut list: Vec<Address> = extra.cloned().into_iter().collect();
    list.extend(found.into_iter().take(4).map(|ip| Address { host: ip.to_string(), port }));
    let name = gethostname::gethostname().to_string_lossy().trim_end_matches(".local").to_string();
    if !name.is_empty() && name.len() <= 63 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        list.push(Address { host: format!("{name}.local"), port });
    }
    list
}

/// What a code says, once read.
#[derive(Clone)]
pub(crate) struct Code {
    pub secret: [u8; 32],
    pub pin: [u8; 32],
    pub until: u32,
    pub addresses: Vec<Address>,
}
const MARK: &str = "bruh:";
impl Code {
    pub fn pin(&self) -> String {
        hex(&self.pin)
    }
    /// One version byte, both keys, when it ends and the addresses, with an IPv4 in six bytes.
    pub fn write(&self) -> String {
        let mut bytes = vec![1];
        bytes.extend(self.secret);
        bytes.extend(self.pin);
        bytes.extend(self.until.to_be_bytes());
        for address in &self.addresses {
            match address.host.parse::<Ipv4Addr>() {
                Ok(ip) => {
                    bytes.push(0);
                    bytes.extend(ip.octets());
                }
                Err(_) => {
                    bytes.push(address.host.len() as u8);
                    bytes.extend(address.host.as_bytes());
                }
            }
            bytes.extend(address.port.to_be_bytes());
        }
        format!("{MARK}{}", URL_SAFE_NO_PAD.encode(bytes))
    }
    pub fn read(text: &str) -> Done<Self> {
        let bad = || String::from(t!("Ese código no es de Bruh, o está incompleto."));
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let body = text.strip_prefix(MARK).ok_or_else(bad)?;
        if body.len() > 2048 {
            return Err(bad());
        }
        let bytes = URL_SAFE_NO_PAD.decode(body).map_err(|_| bad())?;
        let mut rest = bytes.as_slice();
        let mut take = |count: usize| {
            let (part, tail) = rest.split_at_checked(count)?;
            rest = tail;
            Some(part.to_vec())
        };
        match take(1).as_deref() {
            Some([1]) => {}
            Some(_) => return Err(t!("El código es de otra versión de Bruh. Actualiza la app.").into()),
            None => return Err(bad()),
        }
        let secret = take(32).and_then(|b| b.try_into().ok()).ok_or_else(bad)?;
        let pin = take(32).and_then(|b| b.try_into().ok()).ok_or_else(bad)?;
        let until = take(4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes).ok_or_else(bad)?;
        let mut addresses = Vec::new();
        while let Some(kind) = take(1) {
            let host = match kind[0] {
                0 => take(4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(|b| Ipv4Addr::from(b).to_string()),
                size => take(size as usize).and_then(|b| String::from_utf8(b).ok()),
            }
            .ok_or_else(bad)?;
            let port = take(2).and_then(|b| b.try_into().ok()).map(u16::from_be_bytes).ok_or_else(bad)?;
            // The same rules as for one written by hand: a code is something found on a screen.
            addresses.push(Address::parse(&Address { host, port }.to_string())?);
        }
        if addresses.is_empty() || addresses.len() > 8 {
            return Err(bad());
        }
        Ok(Self { secret, pin, until, addresses })
    }
    pub fn over(&self) -> bool {
        u64::from(self.until) <= now()
    }
}

/// The squares of a QR code, by rows, for whoever has to draw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    pub side: usize,
    pub dark: Vec<bool>,
}
impl Qr {
    pub fn of(text: &str) -> Done<Self> {
        let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).map_err(|_| t!("El código no cabe en un QR."))?;
        let side = code.size();
        Ok(Self { side: side as usize, dark: (0..side * side).map(|i| code.get_module(i % side, i / side)).collect() })
    }
    pub fn at(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.side + x]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_code_says_the_same_on_the_other_side_and_fits_in_a_small_square() {
        let addresses = ["192.168.1.20:38426", "100.101.102.103:38426", "mi-mac.local:38426"].map(|text| Address::parse(text).unwrap()).to_vec();
        let code = Code { secret: [7; 32], pin: [9; 32], until: now() as u32 + 300, addresses: addresses.clone() };
        let text = code.write();
        let back = Code::read(&format!("  {text}\n")).unwrap();
        assert_eq!((back.secret, back.pin, back.until, back.addresses), (code.secret, code.pin, code.until, addresses));
        let qr = Qr::of(&text).unwrap();
        assert!(qr.side <= 57, "{} squares", qr.side);
        assert!(qr.at(0, 0) && !qr.at(1, 1));
        for cut in ["", "bruh:", "https://example.com", &text[..60], &text[..text.len() - 2]] {
            assert!(Code::read(cut).is_err(), "{cut}");
        }
    }
    #[test]
    fn an_address_is_only_an_address() {
        assert_eq!(Address::parse("casa.example:4000").unwrap().port, 4000);
        assert_eq!(Address::parse("[::1]").unwrap(), Address { host: "::1".into(), port: PORT });
        for bad in ["", "host:0", "https://host", "user@host", "host/ruta", "host?a=b", "un host"] {
            assert!(Address::parse(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn tailscale_is_told_apart() {
        assert!(tailnet("100.64.0.1".parse().unwrap()) && tailnet("100.127.1.1".parse().unwrap()));
        assert!(!tailnet("100.128.0.1".parse().unwrap()) && !tailnet("100.1.1.1".parse().unwrap()));
    }
}
