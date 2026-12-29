//! Talking with red's ai: src/lib/live.ts. Microphone at 16,000 samples a second up a socket,
//! speech at 24,000 back. The phone's own sound runs at 48,000, so it is squeezed and stretched here.
use crate::app::{App, post};
use crate::net::{self, Sock};
use crate::voice::STEP;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Mutex;

const URL: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContentConstrained?access_token=";

struct Talk {
    sock: Option<Sock>,
    up: Vec<u8>,
    down: VecDeque<i16>,
    last: i16,
    loud: bool,
}
static TALK: Mutex<Option<Talk>> = Mutex::new(None);

/// what the page hears about: open, end, u (you said), b (red said), learn, loud, hush
pub type Tell = fn(&mut App, &'static str, String);

pub fn start(token: &str, model: &str, tell: Tell) {
    let url = format!("{URL}{}", net::enc(token));
    let hello = json!({ "setup": { "model": format!("models/{model}") } }).to_string();
    let say = move |k: &'static str, v: String| post(Box::new(move |a| tell(a, k, v)));
    let mut talk = TALK.lock().unwrap(); // held until the socket has a home, so its first word waits
    let sock = Sock::open(url, None, move |m| match m.as_deref() {
        None => say("end", String::new()),
        Some("") => {
            put(&hello);
            say("open", String::new());
        }
        Some(m) => {
            if let Ok(v) = serde_json::from_str(m) {
                frame(&v, &say);
            }
        }
    });
    *talk = Some(Talk { sock, up: vec![], down: VecDeque::new(), last: 0, loud: false });
}
pub fn stop() {
    *TALK.lock().unwrap() = None;
}
fn put(s: &str) {
    if let Some(Talk { sock: Some(k), .. }) = &*TALK.lock().unwrap() {
        k.say(s.into());
    }
}
fn frame(m: &Value, say: &dyn Fn(&'static str, String)) {
    if let Some(calls) = m["toolCall"]["functionCalls"].as_array().filter(|c| !c.is_empty()) {
        // answered at once: the voice waits until it is
        let said: Vec<Value> = calls.iter().map(|c| {
            let ours = c["name"] == "learn";
            if let Some(f) = c["args"]["fact"].as_str().map(str::trim).filter(|f| ours && !f.is_empty()) {
                say("learn", f.into());
            }
            json!({ "id": c["id"], "name": c["name"], "response": { "result": if ours { "saved" } else { "unknown tool" } } })
        }).collect();
        return put(&json!({ "toolResponse": { "functionResponses": said } }).to_string());
    }
    let c = &m["serverContent"];
    // you spoke over it, so what is still waiting to be heard is stale
    if c["interrupted"] == true {
        if let Some(t) = &mut *TALK.lock().unwrap() {
            t.down.clear();
        }
    }
    for (k, w) in [("u", "inputTranscription"), ("b", "outputTranscription")] {
        if let Some(x) = c[w]["text"].as_str().filter(|x| !x.is_empty()) {
            say(k, x.into());
        }
    }
    let mut loud = false;
    for p in c["modelTurn"]["parts"].as_array().into_iter().flatten() {
        if let (Some(b), Some(t)) = (p["inlineData"]["data"].as_str(), &mut *TALK.lock().unwrap()) {
            t.down.extend(net::unb64(b).chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])));
            loud |= !std::mem::replace(&mut t.loud, true);
        }
    }
    if loud {
        say("loud", String::new());
    }
}

/// 20 ms from the microphone; false when no ai is listening
pub fn mouth(b: &[i16]) -> bool {
    let mut t = TALK.lock().unwrap();
    let Some(t) = &mut *t else { return false };
    t.up.extend(b.chunks_exact(3).flat_map(|c| ((c.iter().map(|v| *v as i32).sum::<i32>() / 3) as i16).to_le_bytes()));
    if t.up.len() >= 1280 {
        let data = net::b64(&t.up).replace('-', "+").replace('_', "/");
        t.up.clear();
        if let Some(s) = &t.sock {
            s.say(json!({ "realtimeInput": { "audio": { "mimeType": "audio/pcm;rate=16000", "data": data } } }).to_string());
        }
    }
    true
}
pub fn ear(out: &mut [i16]) -> bool {
    let mut t = TALK.lock().unwrap();
    let Some(t) = &mut *t else { return false };
    for o in out[..STEP].chunks_exact_mut(2) {
        let v = t.down.pop_front().unwrap_or(0);
        o[0] = ((t.last as i32 + v as i32) / 2) as i16;
        (o[1], t.last) = (v, v);
    }
    if t.loud && t.down.is_empty() {
        t.loud = false;
        post(Box::new(|a| crate::screens::home::live(a, "hush", String::new())));
    }
    true
}
