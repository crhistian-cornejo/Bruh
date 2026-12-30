//! The line to the internet, behind a trait so the tests put their own.
use std::time::Duration;

use crate::Done;

/// A request, with everything it may carry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub url: String,
    /// With a body it is a POST.
    pub body: Option<Vec<u8>>,
    pub heads: Vec<(String, String)>,
    pub seconds: f64,
    /// The most bytes that are taken. A longer answer is an error.
    pub most: usize,
    /// Of a longer answer its beginning is enough, as with the head of a page.
    pub cut: bool,
    /// It does not go where the address leads: the body of the answer is that other address.
    pub stay: bool,
}

impl Ask {
    pub fn get(url: impl Into<String>, seconds: f64) -> Self { Self { url: url.into(), seconds, most: 6_000_000, ..Self::default() } }
    pub fn post(url: impl Into<String>, kind: &str, body: Vec<u8>, seconds: f64) -> Self {
        Self { body: Some(body), ..Self::get(url, seconds) }.head("Content-Type", kind)
    }
    pub fn head(mut self, name: &str, value: &str) -> Self { self.heads.push((name.into(), value.into())); self }
    /// Only its first bytes, whatever its length.
    pub fn start(mut self, bytes: usize) -> Self { (self.most, self.cut) = (bytes, true); self }
    pub fn stay(mut self) -> Self { self.stay = true; self }
    pub fn most(mut self, bytes: usize) -> Self { self.most = bytes; self }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply { pub status: u16, pub body: Vec<u8> }

impl Reply {
    pub fn text(&self) -> String { String::from_utf8_lossy(&self.body).into_owned() }
    pub fn json(&self) -> serde_json::Value { serde_json::from_slice(&self.body).unwrap_or_default() }
}

/// Who takes the requests. It waits for the answer, so it is called away from the thread that draws.
pub trait Net: Send + Sync {
    fn ask(&self, ask: Ask) -> Done<Reply>;
    /// The same, with one of the headers of the answer. Hardly anyone reads them, so the rest of the lines need not say them.
    fn ask_head(&self, ask: Ask, _name: &str) -> Done<(Reply, Option<String>)> { self.ask(ask).map(|reply| (reply, None)) }
}

/// The real one. It keeps neither cookies nor anything on disk.
#[derive(Default)]
pub struct Internet;

impl Net for Internet {
    fn ask(&self, ask: Ask) -> Done<Reply> { self.ask_head(ask, "").map(|(reply, _)| reply) }
    fn ask_head(&self, ask: Ask, name: &str) -> Done<(Reply, Option<String>)> {
        if !ask.url.starts_with("https://") { return Err(t!("Solo direcciones https.").into()) }
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let agent = ureq::Agent::config_builder();
        let agent: ureq::Agent = if ask.stay { agent.max_redirects(0).max_redirects_will_error(false) } else { agent }
            .timeout_global(Some(Duration::from_secs_f64(ask.seconds.max(1.0))))
            .http_status_as_error(false)
            .https_only(true)
            .tls_config(tls)
            .build()
            .into();
        // The address may carry a key, so it never goes into the error.
        let lost = |error: ureq::Error| match error { ureq::Error::Timeout(_) => t!("Se acabó el tiempo.").to_string(), _ => t!("No hay conexión.").to_string() };
        let mut answer = match &ask.body {
            Some(body) => ask.heads.iter().fold(agent.post(&ask.url), |r, (n, v)| r.header(n, v)).send(&body[..]),
            None => ask.heads.iter().fold(agent.get(&ask.url), |r, (n, v)| r.header(n, v)).call(),
        }.map_err(lost)?;
        let status = answer.status().as_u16();
        let head = (!name.is_empty()).then(|| answer.headers().get(name)?.to_str().ok().map(String::from)).flatten();
        if ask.stay { return Ok((Reply { status, body: answer.headers().get("location").map(|l| l.as_bytes().to_vec()).unwrap_or_default() }, head)) }
        let body = if ask.cut {
            let mut body = vec![];
            // What came before the line was lost serves too.
            let read = std::io::Read::read_to_end(&mut std::io::Read::take(answer.body_mut().as_reader(), ask.most as u64), &mut body);
            if read.is_err() && body.is_empty() { return Err(t!("No hay conexión.").into()) }
            body
        } else { answer.body_mut().with_config().limit(ask.most as u64).read_to_vec().map_err(lost)? };
        Ok((Reply { status, body }, head))
    }
}

/// No line at all: for tests and for whoever wants none.
pub struct Offline;
impl Net for Offline { fn ask(&self, _: Ask) -> Done<Reply> { Err(t!("No hay conexión.").into()) } }
