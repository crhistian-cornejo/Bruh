//! The computer in the cloud of the user, with their own account of [InstaBox](https://instabox.sh): each one puts their key, which
//! stays in the keychain. Who may use it and when is said in `bruh_core::instabox`; here it is only asked for over the net.
use std::{sync::Arc, time::{Duration, Instant}};

use bruh_core::instabox::{Plan, Ran, Service};
use serde_json::{Value, json};

use crate::{Done, net::{Ask, Net, Reply}, secrets::Secrets};

const AT: &str = "https://api.instabox.sh/v1/";
/// The name of the key in the keychain.
const KEY: &str = "instabox";
/// How we know the machines that are ours: the user may have others with any name.
const MARK: &str = "bruh";
/// Linux with a browser and a desktop, which the free plan may make.
const TEMPLATE: &str = "agent-browser";
/// A machine that wakes takes a second, and a new one some more.
const PATIENCE: Duration = Duration::from_secs(180);

pub struct Account { net: Arc<dyn Net>, keys: Arc<dyn Secrets> }

fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
/// What the service did not do, in words for who reads it. What is not known is said as it came.
fn trouble(reply: &Reply) -> String {
    let said = reply.json();
    let error = &said["error"];
    match text(error, "code") {
        "card_required" | "payment_method_required" => t!("InstaBox pide añadir una tarjeta antes de crear la primera máquina. No la cobra con el plan gratis: dashboard.instabox.sh/card").into(),
        "missing_scope" | "insufficient_scope" => t!("La clave de InstaBox no tiene permiso para eso. Crea otra con «Full access».").into(),
        "machine_cooldown" => match text(error, "retryAt").get(11..16) { Some(at) => tf!("La máquina de InstaBox descansa hasta las {at} UTC: gastó su tiempo seguido.", at = at), None => t!("La máquina de InstaBox descansa: gastó su tiempo seguido.").into() },
        "quota_exceeded" => t!("Tu plan de InstaBox no deja crear otra máquina. Si tienes una que no es de Bruh, ocupa su sitio.").into(),
        "credit_exhausted" => t!("Tu plan de InstaBox gastó las horas de este mes.").into(),
        "rate_limited" | "concurrency_limit" => t!("InstaBox pide esperar un momento antes de seguir.").into(),
        _ if reply.status == 401 => t!("InstaBox no aceptó la clave.").into(),
        code => { let words = text(error, "message"); tf!("InstaBox contestó {status}: {why}", status = reply.status, why = if words.is_empty() { code } else { words }) }
    }
}
fn good(reply: Reply) -> Done<Value> { if (200..300).contains(&reply.status) { Ok(reply.json()) } else { Err(trouble(&reply)) } }

impl Account {
    pub fn new(net: Arc<dyn Net>, keys: Arc<dyn Secrets>) -> Account { Account { net, keys } }
    fn key(&self) -> Done<String> { self.keys.read(KEY).ok_or(t!("InstaBox no está conectado.").into()) }
    fn get(&self, key: &str, path: &str) -> Done<Value> { good(self.net.ask(Ask::get(format!("{AT}{path}"), 40.0).head("X-API-Key", key))?) }
    fn post(&self, key: &str, path: &str, body: Value, seconds: f64) -> Done<Value> {
        // With the same mark, asking twice does it once.
        let once = uuid::Uuid::new_v4().to_string();
        good(self.net.ask(Ask::post(format!("{AT}{path}"), "application/json", body.to_string().into(), seconds).head("X-API-Key", key).head("Idempotency-Key", &once))?)
    }
    fn plan_of(&self, key: &str) -> Done<Plan> {
        let said = self.get(key, "usage")?;
        Ok(Plan { tier: text(&said["org"], "tier").to_lowercase(), machines: said["limits"]["maxMachines"].as_u64().unwrap_or(0) })
    }
    /// Waits for a change of a machine to be done.
    fn settle(&self, key: &str, operation: &str) -> Done<Value> {
        let since = Instant::now();
        loop {
            let now = self.get(key, &format!("operations/{operation}?wait=25s"))?;
            match text(&now, "state") {
                "succeeded" => return Ok(now),
                "failed" => return Err(tf!("La máquina de InstaBox no arrancó: {why}", why = text(&now["error"], "message"))),
                _ if since.elapsed() > PATIENCE => return Err(t!("La máquina de InstaBox tarda demasiado. Prueba otra vez en un momento.").into()),
                _ => std::thread::sleep(Duration::from_millis(500)),
            }
        }
    }
}
/// A change comes alone or inside another thing, by where it was asked.
fn operation(said: &Value) -> String { [&said["operation"]["id"], &said["operationId"], &said["id"]].into_iter().find_map(|v| v.as_str()).unwrap_or("").to_owned() }

impl Service for Account {
    fn known(&self) -> bool { self.keys.has(KEY) }
    fn connect(&self, key: &str) -> Done<Plan> {
        // It goes in a header, where a line of more would be another header.
        if !key.starts_with("ibk_") || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return Err(t!("Eso no es una clave de InstaBox: empiezan por ibk_.").into()); }
        let plan = self.plan_of(key)?;
        self.keys.save(KEY, Some(key))?;
        Ok(plan)
    }
    fn plan(&self) -> Done<Plan> { self.plan_of(&self.key()?) }
    fn ready(&self, name: &str) -> Done<String> {
        let key = self.key()?;
        let all = self.get(&key, "machines")?;
        let ours = |m: &&Value| text(m, "name") == name && text(&m["metadata"], "app") == MARK;
        let Some(found) = all["machines"].as_array().into_iter().flatten().find(ours) else {
            let made = self.post(&key, "machines", json!({"name": name, "templateId": TEMPLATE, "metadata": {"app": MARK}, "vault": false}), 60.0)?;
            let done = self.settle(&key, &operation(&made))?;
            return Ok(text(&done, "machineId").to_owned());
        };
        let id = text(found, "id").to_owned();
        if let Some(busy) = found["operationId"].as_str() { self.settle(&key, busy)?; }
        let now = if found["operationId"].is_string() { self.get(&key, &format!("machines/{id}"))? } else { found.clone() };
        match text(&now, "state") {
            "suspended" => { let said = self.post(&key, &format!("machines/{id}/resume"), json!({"vault": false}), 60.0)?; self.settle(&key, &operation(&said))?; }
            "stopped" => { let said = self.post(&key, &format!("machines/{id}/start"), json!({"vault": false}), 60.0)?; self.settle(&key, &operation(&said))?; }
            _ => {}
        }
        Ok(id)
    }
    fn run(&self, machine: &str, command: &str, input: Option<&str>, seconds: u64) -> Done<Ran> {
        let mut body = json!({"cmd": command, "timeoutSeconds": seconds});
        if let Some(input) = input { body["stdin"] = input.into(); }
        // Not asked again if the line is lost: it may have been done.
        let said = self.post(&self.key()?, &format!("machines/{machine}/exec"), body, seconds as f64 + 60.0)?;
        Ok(Ran { out: text(&said, "stdout").into(), err: text(&said, "stderr").into(), code: said["exitCode"].as_i64().unwrap_or(-1), late: said["timedOut"] == true, cut: said["truncated"] == true })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::Pretend;
    use std::sync::Mutex;
    /// Answers in order, and keeps what it was asked.
    struct Fake(Mutex<Vec<(u16, Value)>>, Mutex<Vec<Ask>>);
    impl Net for Fake {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            self.1.lock().unwrap().push(ask);
            let (status, body) = self.0.lock().unwrap().remove(0);
            Ok(Reply { status, body: body.to_string().into() })
        }
    }
    fn with(all: Vec<(u16, Value)>) -> (Account, Arc<Fake>, Arc<Pretend>) {
        let (net, keys) = (Arc::new(Fake(Mutex::new(all), Mutex::default())), Arc::new(Pretend::default()));
        (Account::new(net.clone(), keys.clone()), net, keys)
    }
    #[test]
    fn a_key_is_kept_only_if_it_is_good() {
        let (account, net, keys) = with(vec![(401, json!({"error": {"code": "invalid_key"}})), (200, json!({"org": {"tier": "free"}, "limits": {"maxMachines": 1}}))]);
        assert!(account.connect("sk-otra").is_err() && account.connect("ibk_a\r\nX: y").is_err() && net.1.lock().unwrap().is_empty());
        assert!(account.connect("ibk_mala").is_err() && !keys.has(KEY));
        let plan = account.connect("ibk_buena").unwrap();
        assert!(plan.shares() && plan.machines == 1 && account.known() && keys.read(KEY).as_deref() == Some("ibk_buena"));
        // It goes in its header and never in the address.
        assert!(net.1.lock().unwrap().iter().all(|a| !a.url.contains("ibk_") && a.heads.iter().any(|h| h.0 == "X-API-Key")));
    }
    #[test]
    fn the_machine_is_made_once_and_woken_after() {
        let (account, net, keys) = with(vec![
            // One of the user with our name is not ours.
            (200, json!({"machines": [{"id": "m_suya", "name": "bruh", "metadata": {}, "state": "running"}]})), (202, json!({"id": "op_1", "machineId": "m_1", "state": "queued"})), (200, json!({"id": "op_1", "machineId": "m_1", "state": "running"})), (200, json!({"id": "op_1", "machineId": "m_1", "state": "succeeded"})),
            (200, json!({"machines": [{"id": "m_1", "name": "bruh", "metadata": {"app": "bruh"}, "state": "suspended", "operationId": null}]})), (202, json!({"id": "op_2", "machineId": "m_1"})), (200, json!({"state": "succeeded"})),
            (200, json!({"stdout": "42\n", "stderr": "", "exitCode": 0, "timedOut": false, "truncated": false}))]);
        keys.save(KEY, Some("ibk_a")).unwrap();
        assert_eq!(account.ready("bruh").unwrap(), "m_1");
        assert_eq!(account.ready("bruh").unwrap(), "m_1");
        assert_eq!(account.run("m_1", "echo 42", None, 5).unwrap(), Ran { out: "42\n".into(), ..Ran::default() });
        let asked = net.1.lock().unwrap();
        assert!(asked[5].url.ends_with("machines/m_1/resume") && asked[7].url.ends_with("machines/m_1/exec"));
        assert!(asked.iter().filter(|a| a.body.is_some()).all(|a| a.heads.iter().any(|h| h.0 == "Idempotency-Key")));
    }
    #[test]
    fn what_is_missing_is_said_in_words() {
        let (account, _, keys) = with(vec![(200, json!({"machines": []})), (403, json!({"error": {"code": "card_required", "message": "add a card"}}))]);
        keys.save(KEY, Some("ibk_a")).unwrap();
        assert!(account.ready("bruh").unwrap_err().contains("dashboard.instabox.sh/card"));
    }
}
