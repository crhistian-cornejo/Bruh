//! The languages of the two services. No state and no network, so the tests can check them.
use crate::tools;
use bruh_lang::Lang;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Phonic,
    Gemini,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Phonic => "Phonic",
            Self::Gemini => "Gemini",
        }
    }
    pub(crate) fn wire(self) -> &'static dyn Wire {
        match self {
            Self::Phonic => &Phonic,
            Self::Gemini => &Gemini,
        }
    }
}

/// The voices of Phonic: how it calls them and how Bruh does.
#[rustfmt::skip]
pub const VOICES: [(&str, &str); 6] = [("valeria", "Valeria"), ("eduardo", "Eduardo"), ("roberto", "Roberto"), ("sabrina", "Sabrina"), ("grant", "Grant"), ("jackson", "Jackson")];

/// What a service says, in one shape for all.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Ready,
    /// Sixteen bits, one channel, 24 kHz.
    Audio(Vec<u8>),
    /// What the user said. A partial one adds to the previous.
    Heard {
        text: String,
        partial: bool,
    },
    Said(String),
    UserSpeaking,
    /// The user stopped, or the service took the turn.
    UserQuiet,
    /// The user spoke over Bruh. Carries what was really heard of the answer, if the service knows.
    Interrupted(Option<String>),
    TurnEnd,
    Call {
        id: String,
        name: String,
        input: String,
    },
    CallOff(Vec<String>),
    /// A token to continue after the connection is renewed.
    Ticket(String),
    Leaving,
    Ended,
    Failed(String),
}

/// What the conversation needs to begin.
#[derive(Debug, Clone, Default)]
pub struct Greeting {
    pub prompt: String,
    pub voice: String,
    pub tools: Vec<Value>,
    /// Words to listen for.
    pub names: Vec<String>,
    /// Continues an earlier connection.
    pub ticket: Option<String>,
}

/// Where the services are. The tests put their own.
#[derive(Debug, Clone)]
pub struct Places {
    pub phonic: String,
    pub gemini: String,
}

impl Default for Places {
    fn default() -> Self {
        Self {
            phonic: "wss://api.phonic.ai/v1/sts/ws".into(),
            gemini: "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent".into(),
        }
    }
}

/// How to knock. The key goes in a header and never in the address, which ends up in records. It is not `Debug` for the same reason.
#[derive(Clone)]
pub struct Request {
    pub url: String,
    pub header: (&'static str, String),
}

pub trait Wire: Sync {
    fn request(&self, places: &Places, key: &str, greeting: &Greeting) -> Request;
    fn hello(&self, greeting: &Greeting) -> Value;
    /// Sixteen bits, one channel, 16 kHz.
    fn audio(&self, sound: &[u8]) -> Value;
    fn result(&self, id: &str, name: &str, text: &str) -> Value;
    /// News from Bruh that should be told aloud.
    fn tell(&self, text: &str) -> Value;
    fn read(&self, message: &Value) -> Vec<News>;
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
fn sound(value: &Value) -> Option<News> {
    STANDARD.decode(value.as_str()?).ok().filter(|sound| !sound.is_empty()).map(News::Audio)
}
/// The input of a tool, or an empty one.
fn input(value: &Value) -> String {
    if value.is_object() { value.to_string() } else { "{}".into() }
}

pub struct Phonic;

/// Phonic only takes strict tools: every field is required, and what was optional may be null.
pub fn strict(schema: &Value) -> Value {
    let needed: Vec<&str> = schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut fields = schema["properties"].as_object().cloned().unwrap_or_default();
    for (_, field) in fields.iter_mut().filter(|(name, _)| !needed.contains(&name.as_str())) {
        let Some(kind) = field["type"].as_str().map(str::to_owned) else { continue };
        field["type"] = json!([kind, "null"]);
        if let Some(options) = field.get_mut("enum").and_then(Value::as_array_mut) {
            options.push(Value::Null);
        }
    }
    let mut names: Vec<&String> = fields.keys().collect();
    names.sort();
    json!({"type": "object", "required": names, "additionalProperties": false, "properties": fields})
}

impl Wire for Phonic {
    fn request(&self, places: &Places, key: &str, greeting: &Greeting) -> Request {
        let ticket = greeting.ticket.as_ref().map_or(String::new(), |ticket| format!("?reconnect_conv_id={}", escape(ticket)));
        Request { url: format!("{}{ticket}", places.phonic), header: ("Authorization", format!("Bearer {key}")) }
    }
    fn hello(&self, greeting: &Greeting) -> Value {
        let tools: Vec<Value> = greeting
            .tools
            .iter()
            .map(|tool| {
                let name = tools::name(tool);
                json!({"type": "custom_websocket", "execution_mode": "sync", "tool_call_output_timeout_ms": tools::patience(name), "require_speech_before_tool_call": false,
                       "tool_schema": {"type": "function", "function": {"name": name, "description": text(&tool["description"]), "strict": true, "parameters": strict(&tool["inputSchema"])}}})
            })
            .collect();
        let (language, others) = match bruh_lang::spoken() {
            Lang::Es => ("es", ["en", "zh"]),
            Lang::En => ("en", ["es", "zh"]),
            Lang::Zh => ("zh", ["en", "es"]),
        };
        json!({"type": "config", "model": "phonic-1.1", "system_prompt": greeting.prompt, "voice_id": greeting.voice, "default_language": language, "additional_languages": others, "multilingual_mode": "auto",
               "input_format": "pcm_16000", "output_format": "pcm_24000", "generate_welcome_message": false, "no_input_end_conversation_sec": 120, "max_conversation_duration_sec": 7200,
               "boosted_keywords": greeting.names, "tools": tools})
    }
    fn audio(&self, sound: &[u8]) -> Value {
        json!({"type": "audio_chunk", "audio": STANDARD.encode(sound)})
    }
    fn result(&self, id: &str, _: &str, text: &str) -> Value {
        json!({"type": "tool_call_output", "tool_call_id": id, "output": text})
    }
    fn tell(&self, text: &str) -> Value {
        json!({"type": "generate_reply", "system_message": text})
    }
    fn read(&self, message: &Value) -> Vec<News> {
        let of = |key: &str| text(&message[key]);
        match message["type"].as_str().unwrap_or_default() {
            "ready_to_start_conversation" | "conversation_reconnected" => vec![News::Ready],
            "conversation_created" => vec![News::Ticket(of("conversation_id"))],
            "input_text" => vec![News::Heard { text: of("text"), partial: false }],
            "audio_chunk" => Some(of("text")).filter(|text| !text.is_empty()).map(News::Said).into_iter().chain(sound(&message["audio"])).collect(),
            "user_started_speaking" => vec![News::UserSpeaking],
            "user_finished_speaking" | "assistant_started_speaking" => vec![News::UserQuiet],
            "interrupted_response" => vec![News::Interrupted(Some(of("text")))],
            "assistant_finished_speaking" => vec![News::TurnEnd],
            "tool_call" => vec![News::Call { id: of("tool_call_id"), name: of("tool_name"), input: input(&message["parameters"]) }],
            "tool_call_interrupted" => vec![News::CallOff(vec![of("tool_call_id")])],
            "assistant_ended_conversation" => vec![News::Ended],
            "error" => vec![News::Failed(message["error"]["message"].as_str().unwrap_or(t!("Error de Phonic")).into())],
            _ => vec![],
        }
    }
}

/// For a value inside an address.
fn escape(text: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~".contains(&b);
    text.bytes().map(|b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub struct Gemini;

/// Gemini takes the language from the prompt. Phonic has its own fields for it.
/// What it is told, and the codes of the languages it may hear, the one the user speaks most first. No code for its own voice:
/// that would tie its answers to one.
fn tongue() -> (String, [&'static str; 3]) {
    // Google names Mandarin by its own code, not by «zh».
    let (usual, codes) = match bruh_lang::spoken() {
        Lang::Es => ("español latino", ["es-US", "en-US", "cmn-CN"]),
        Lang::En => ("inglés", ["en-US", "es-US", "cmn-CN"]),
        Lang::Zh => ("chino mandarín", ["cmn-CN", "en-US", "es-US"]),
    };
    (format!("Responde siempre en el idioma en que te hable el usuario, aunque la app o el equipo estén en otro, y cambia cuando él cambie. Suele hablar {usual} y usa nombres en inglés: si una frase corta suena dudosa, entiéndela en {usual}."), codes)
}

impl Wire for Gemini {
    fn request(&self, places: &Places, key: &str, _: &Greeting) -> Request {
        Request { url: places.gemini.clone(), header: ("x-goog-api-key", key.into()) }
    }
    fn hello(&self, greeting: &Greeting) -> Value {
        let (told, codes) = tongue();
        let mut body = json!({"model": "models/gemini-4-live", "systemInstruction": {"parts": [{"text": format!("{}\n{told}", greeting.prompt)}]},
            "generationConfig": {"responseModalities": ["AUDIO"]},
            // Without the languages it guesses, and takes short phrases for another language.
            "inputAudioTranscription": {"languageCodes": codes, "customVocabulary": greeting.names}, "outputAudioTranscription": {}, "contextWindowCompression": {"slidingWindow": {}},
            "sessionResumption": greeting.ticket.as_ref().map_or(json!({}), |ticket| json!({"handle": ticket}))});
        if !greeting.tools.is_empty() {
            let rows: Vec<Value> = greeting
                .tools
                .iter()
                .map(|tool| {
                    let mut row = json!({"name": tools::name(tool), "description": text(&tool["description"]), "behavior": "BLOCKING"});
                    if tool["inputSchema"]["properties"].as_object().is_some_and(|fields| !fields.is_empty()) {
                        row["parameters"] = tool["inputSchema"].clone();
                    }
                    row
                })
                .collect();
            body["tools"] = json!([{"functionDeclarations": rows}]);
        }
        json!({"setup": body})
    }
    fn audio(&self, sound: &[u8]) -> Value {
        json!({"realtimeInput": {"audio": {"data": STANDARD.encode(sound), "mimeType": "audio/pcm;rate=16000"}}})
    }
    fn result(&self, id: &str, name: &str, text: &str) -> Value {
        json!({"toolResponse": {"functionResponses": [{"id": id, "name": name, "response": {"result": text}}]}})
    }
    fn tell(&self, text: &str) -> Value {
        json!({"realtimeInput": {"text": text}})
    }
    fn read(&self, message: &Value) -> Vec<News> {
        let mut news = Vec::new();
        if message.get("setupComplete").is_some() {
            news.push(News::Ready);
        }
        let content = &message["serverContent"];
        let words = |key: &str| Some(text(&content[key]["text"])).filter(|text| !text.is_empty());
        news.extend(words("inputTranscription").map(|text| News::Heard { text, partial: true }));
        news.extend(words("outputTranscription").map(News::Said));
        news.extend(content["modelTurn"]["parts"].as_array().into_iter().flatten().filter_map(|part| sound(&part["inlineData"]["data"])));
        if content["interrupted"] == true {
            news.push(News::Interrupted(None));
        }
        if content["turnComplete"] == true {
            news.push(News::TurnEnd);
        }
        for call in message["toolCall"]["functionCalls"].as_array().into_iter().flatten() {
            news.push(News::Call { id: text(&call["id"]), name: text(&call["name"]), input: input(&call["args"]) });
        }
        if let Some(ids) = message["toolCallCancellation"]["ids"].as_array() {
            news.push(News::CallOff(ids.iter().map(text).collect()));
        }
        let update = &message["sessionResumptionUpdate"];
        if update["resumable"] == true && !text(&update["newHandle"]).is_empty() {
            news.push(News::Ticket(text(&update["newHandle"])));
        }
        if message.get("goAway").is_some() {
            news.push(News::Leaving);
        }
        news
    }
}

/// The input that a service wrote, without the fields it left empty.
pub(crate) fn filled(input: &str) -> Map<String, Value> {
    let fields = serde_json::from_str::<Value>(input).ok().and_then(|value| value.as_object().cloned()).unwrap_or_default();
    fields.into_iter().filter(|(_, value)| !value.is_null()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tool() -> Value {
        json!({"name": "open_app", "description": "Abre", "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}, "how": {"type": "string", "enum": ["x"]}}, "required": ["name"]}})
    }
    fn greeting() -> Greeting {
        Greeting {
            prompt: "hola".into(),
            voice: "valeria".into(),
            tools: vec![tool(), json!({"name": "nada"})],
            names: crate::boosted(&[]),
            ticket: None,
        }
    }

    #[test]
    fn the_key_goes_in_a_header_and_never_in_the_address() {
        for wire in [&Phonic as &dyn Wire, &Gemini] {
            let mut greeting = greeting();
            greeting.ticket = Some("a b&c".into());
            let request = wire.request(&Places::default(), "SECRETO", &greeting);
            assert!(!request.url.contains("SECRETO") && request.header.1.contains("SECRETO") && request.url.starts_with("wss://"));
        }
        let back = Phonic.request(&Places::default(), "", &Greeting { ticket: Some("a b&c".into()), ..Default::default() });
        assert!(back.url.ends_with("/v1/sts/ws?reconnect_conv_id=a%20b%26c"));
    }
    /// Phonic refuses the whole conversation when one tool is not strict.
    #[test]
    fn phonic_gets_strict_tools() {
        let hello = Phonic.hello(&greeting());
        for tool in hello["tools"].as_array().unwrap() {
            let (function, schema) = (&tool["tool_schema"]["function"], &tool["tool_schema"]["function"]["parameters"]);
            assert!(function["strict"] == true && schema["additionalProperties"] == false && tool["execution_mode"] == "sync");
            let mut names: Vec<&str> = schema["properties"].as_object().unwrap().keys().map(String::as_str).collect();
            names.sort();
            assert_eq!(schema["required"], json!(names));
        }
        let loose = strict(&json!({"properties": {"a": {"type": "string"}, "b": {"type": "string", "enum": ["x"]}}, "required": ["a"]}));
        assert_eq!(loose["properties"], json!({"a": {"type": "string"}, "b": {"type": ["string", "null"], "enum": ["x", null]}}));
    }
    #[test]
    fn both_know_which_language_to_expect() {
        let words = &Gemini.hello(&greeting())["setup"]["inputAudioTranscription"];
        assert!(words["languageCodes"][0] == json!("es-US") && words["customVocabulary"].as_array().unwrap().contains(&json!("Claude")));
        assert_eq!(Phonic.hello(&greeting())["default_language"], "es");
    }
    #[test]
    fn gemini_says_hello() {
        let mut greeting = greeting();
        let setup = Gemini.hello(&greeting)["setup"].clone();
        assert_eq!(setup["sessionResumption"], json!({}));
        let rows = &setup["tools"][0]["functionDeclarations"];
        assert!(rows[0]["parameters"].is_object() && rows[0]["behavior"] == "BLOCKING" && rows[1].get("parameters").is_none());
        (greeting.ticket, greeting.tools) = (Some("h".into()), vec![]);
        let setup = Gemini.hello(&greeting)["setup"].clone();
        assert!(setup["sessionResumption"]["handle"] == "h" && setup.get("tools").is_none());
    }
    #[test]
    fn what_gemini_says() {
        let coded = STANDARD.encode([1, 0, 2, 0]);
        let row = json!({"serverContent": {"outputTranscription": {"text": "Hola"}, "modelTurn": {"parts": [{"inlineData": {"data": coded}}]}, "turnComplete": true}});
        assert_eq!(Gemini.read(&row), [News::Said("Hola".into()), News::Audio(vec![1, 0, 2, 0]), News::TurnEnd]);
        assert_eq!(Gemini.read(&json!({"setupComplete": {}})), [News::Ready]);
        assert_eq!(
            Gemini.read(&json!({"serverContent": {"interrupted": true, "inputTranscription": {"text": "a "}}})),
            [News::Heard { text: "a ".into(), partial: true }, News::Interrupted(None)]
        );
        assert_eq!(
            Gemini.read(&json!({"toolCall": {"functionCalls": [{"id": "1", "name": "x", "args": {"b": 1}}]}})),
            [News::Call { id: "1".into(), name: "x".into(), input: r#"{"b":1}"#.into() }]
        );
        assert_eq!(
            Gemini.read(&json!({"toolCallCancellation": {"ids": ["1"]}, "goAway": {"timeLeft": "10s"}})),
            [News::CallOff(vec!["1".into()]), News::Leaving]
        );
        assert_eq!(Gemini.read(&json!({"sessionResumptionUpdate": {"newHandle": "h1", "resumable": true}})), [News::Ticket("h1".into())]);
        assert!(Gemini.read(&json!({"sessionResumptionUpdate": {"newHandle": "h1", "resumable": false}})).is_empty());
    }
    #[test]
    fn what_phonic_says() {
        let one = |row: Value| Phonic.read(&row);
        assert_eq!(one(json!({"type": "conversation_created", "conversation_id": "c1"})), [News::Ticket("c1".into())]);
        assert_eq!(
            one(json!({"type": "audio_chunk", "text": "Ya", "audio": STANDARD.encode([1, 0])})),
            [News::Said("Ya".into()), News::Audio(vec![1, 0])]
        );
        assert_eq!(one(json!({"type": "audio_chunk", "text": "", "audio": ""})), []);
        assert_eq!(one(json!({"type": "error", "error": {"message": "x"}})), [News::Failed("x".into())]);
        assert_eq!(one(json!({"type": "error"})), [News::Failed("Error de Phonic".into())]);
        assert_eq!(one(json!({"type": "assistant_ended_conversation"})), [News::Ended]);
        assert_eq!(
            one(json!({"type": "tool_call", "tool_call_id": "t", "tool_name": "n"})),
            [News::Call { id: "t".into(), name: "n".into(), input: "{}".into() }]
        );
        assert_eq!(one(json!({"type": "otra"})), []);
        assert_eq!(filled(r#"{"a":1,"b":null}"#).keys().collect::<Vec<_>>(), ["a"]);
    }
}
