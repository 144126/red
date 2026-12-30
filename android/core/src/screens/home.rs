//! The front page: a call with someone new (src/lib/components/Talk.svelte) or with red's ai
//! (src/lib/components/Chatbot.svelte), which is all that /chatbot shows.
use super::parts::*;
use super::start::{self, HasStart, Start};
use super::*;
use crate::app::on;
use crate::call::{self, Stranger};
use crate::net::Sock;
use crate::{alerts, live as voice};

#[derive(PartialEq, Clone, Copy, Default)]
enum Phase {
    #[default]
    Idle,
    Searching,
    Call,
    Ended,
}
#[derive(PartialEq, Clone, Copy, Default)]
enum Ai {
    #[default]
    Idle,
    Connecting,
    Live,
    Ended,
}

#[derive(Default)]
pub struct Home {
    only: bool,
    ai: bool,
    ready: bool,
    shut: bool, // nobody is met before they said who they are and how old
    start: Start,
    auto: bool,
    // the lobby
    phase: Phase,
    sock: Option<Sock>,
    me: String,
    waiting: i64,
    peer: Option<(String, String)>,
    err: String,
    no_cam: bool,
    want: String,
    place: Place,
    gender: String,
    asking: bool,
    gender_err: bool,
    parked: bool,
    parking: bool,
    park_err: &'static str,
    paused: bool, // the app was put away mid-search
    tags: Tags,
    // the ai
    talk: Ai,
    key: (String, String),
    rows: Vec<(bool, String)>,
    ai_err: &'static str,
    muted: bool,
    loud: bool,
    learned: bool,
    facts: Vec<String>,
    about: String,
    sent: String,
    status: &'static str,
    timer: u32,
}
fn kept(name: &str) -> String {
    std::fs::read_to_string(net::file(name)).unwrap_or_default()
}
impl HasPlace for Home {
    fn place(&mut self) -> &mut Place {
        &mut self.place
    }
}
impl HasStart for Home {
    fn start(&mut self) -> &mut Start {
        &mut self.start
    }
}
impl HasTags for Home {
    fn tags(&mut self) -> &mut Tags {
        &mut self.tags
    }
}

/// what the call says back to the page that found it
pub fn failed(a: &mut App, page: u32, why: &'static str) {
    a.with::<Home>(Some(page), |p, _| {
        (p.phase, p.sock, p.peer, p.err) = (Phase::Idle, None, None, why.into());
    });
}
pub fn ended(a: &mut App, page: u32) {
    a.with::<Home>(Some(page), |p, _| p.stop());
}
pub fn again(a: &mut App, page: u32, skip: &str, report: Option<&str>) {
    if let Some(conv) = report {
        net::send("POST", "/api/report".into(), net::Body::Json(json!({ "peer": skip, "conv": conv })), |_, _| {});
    }
    let mut m = json!({ "type": "again", "skip": skip });
    if report.is_some() {
        m["report"] = 1.into();
    }
    a.with::<Home>(Some(page), |p, _| {
        (p.peer, p.phase) = (None, Phase::Searching);
        match &p.sock {
            Some(s) => s.say(m.to_string()),
            None => (p.phase, p.err) = (Phase::Idle, LOST.into()),
        }
    });
}
const LOST: &str = "lost connection — try again.";

impl Home {
    pub fn new(path: &str) -> Home {
        let p = path.split('?').next().unwrap();
        Home { only: p != "/talk", ai: p == "/chatbot", auto: !net::param(path, "talk").is_empty(), no_cam: kept("talk-cam") == "0", want: Some(kept("talk-want")).filter(|w| w == "f" || w == "m").unwrap_or("a".into()), ..Default::default() }
    }
    fn stop(&mut self) {
        if let Some(s) = self.sock.take() {
            s.say(r#"{"type":"stop"}"#.into());
        }
        self.phase = if self.peer.is_some() { Phase::Ended } else { Phase::Idle };
    }
    fn begin(&mut self, a: &mut App) {
        if self.want != "a" && self.gender.is_empty() {
            self.asking = true;
            return;
        }
        (self.err, self.phase, self.waiting, self.parked, self.park_err, self.peer) = (String::new(), Phase::Searching, 0, false, "", None);
        let known = a.signed_in();
        a.api::<Home>("POST", "/api/wstoken", Value::Null, move |p, a, r| {
            if p.phase != Phase::Searching {
                return;
            }
            if !r.ok() {
                (p.err, p.phase) = ("couldn’t connect right now — try again.".into(), Phase::Idle);
                return;
            }
            let v = r.json();
            p.me = s(&v, "uid").into();
            if !known {
                a.reload(); // an account was just made for this phone
            }
            net::ws_open();
            let url = format!("{}?w={}&country={}&state={}", s(&v, "match"), p.want, net::enc(&p.place.country), net::enc(&p.place.region));
            let uid = a.uid();
            p.sock = Sock::open(url, Some(format!("x2.{}.{}.{}", p.me, v["exp"], s(&v, "t"))), move |m| {
                crate::app::post(Box::new(move |a| a.with::<Home>(Some(uid), |p, a| p.told(a, uid, m))));
            });
        });
    }
    /// the lobby spoke, or broke
    fn told(&mut self, a: &mut App, uid: u32, m: Option<String>) {
        let Some(m) = m else {
            self.sock = None;
            if self.phase == Phase::Searching {
                (self.err, self.phase) = (LOST.into(), Phase::Idle);
            }
            return;
        };
        let m: Value = serde_json::from_str(&m).unwrap_or_default();
        match s(&m, "type") {
            "searching" | "waiting" => self.waiting = m["n"].as_i64().unwrap_or(0),
            "parked" => self.parked = true,
            "matched" if self.phase == Phase::Searching && a.call.is_none() => {
                let id = s(&m, "peer").to_string();
                let name = if s(&m, "peer_name").is_empty() { "someone" } else { s(&m, "peer_name") }.to_string();
                let shared: Vec<&str> = m["shared"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let sub = if shared.is_empty() { String::new() } else { format!("you both like {}", shared.join(", ")) };
                (self.peer, self.phase) = (Some((id.clone(), name.clone())), Phase::Call);
                let st = Stranger { page: uid, me: self.me.clone(), sub, conv: s(&m, "conv").into(), step: 0, wrapped: false };
                call::meet(a, id.clone(), name, st, !self.no_cam);
                // never waited for: the call is already connecting
                a.api_any("GET", &format!("/api/match/blurb?peer={}", net::enc(&id)), Value::Null, move |a, r| {
                    let t = s(&r.json(), "t").to_string();
                    if r.ok() && !t.is_empty() {
                        call::blurb(a, &id, t);
                    }
                });
            }
            _ => {}
        }
    }
    fn park(&mut self, a: &mut App) {
        (self.park_err, self.parking) = ("", true);
        let uid = a.uid();
        alerts::enable(a, move |a, ok| a.with::<Home>(Some(uid), |p, a| {
            p.parking = false;
            match &p.sock {
                Some(k) if ok => k.say(json!({ "type": "park", "tz": java::text_of("here", &[], &[]) }).to_string()),
                _ => p.park_err = if a.push == 4 { "notifications are not supported on this phone." } else { "notifications are blocked — turn them on in your phone’s settings." },
            }
        }));
    }
    fn set_gender(&mut self, a: &mut App, g: &'static str) {
        self.gender_err = false;
        a.api::<Home>("POST", "/api/profile", json!({ "gender": g }), move |p, a, r| {
            if !r.ok() {
                p.gender_err = true;
                return;
            }
            (p.gender, p.asking) = (g.into(), false);
            p.begin(a);
        });
    }

    // ---- the ai ----

    fn chat(&mut self, a: &mut App) {
        (self.ai_err, self.talk) = ("", Ai::Connecting);
        self.rows.clear();
        a.put("ai", a.uid().to_string());
        a.api::<Home>("POST", "/api/bot/live?p=gemini", Value::Null, |p, _, r| {
            if p.talk != Ai::Connecting {
                return;
            }
            if !r.ok() {
                (p.ai_err, p.talk) = (if r.code == 401 { "sign in first" } else { "voice down" }, Ai::Ended);
                return;
            }
            let v = r.json();
            p.key = (s(&v, "token").into(), s(&v, "model").into());
            java::up("mayCall", &[], &[0]);
        });
    }
    fn hang(&mut self, a: &mut App) {
        if matches!(self.talk, Ai::Connecting | Ai::Live) {
            voice::stop();
            java::up("callOver", &[], &[]);
            (self.talk, self.muted, self.loud) = (Ai::Ended, false, false);
            self.flush(a);
        }
    }
    /// what red learned is merged in batches, because the model that does it is shared by everyone
    fn flush(&mut self, a: &mut App) {
        if self.facts.is_empty() {
            return;
        }
        let some: Vec<String> = self.facts.drain(..self.facts.len().min(9)).collect();
        a.api::<Home>("POST", "/api/me/learn", json!({ "facts": some }), move |p, _, r| {
            if !r.ok() {
                p.facts.splice(0..0, some);
            } else if let Some(x) = r.json()["a"].as_str() {
                // never pull the words from under someone typing
                if p.about == p.sent {
                    p.about = x.into();
                }
                (p.sent, p.learned) = (x.into(), true);
            }
        });
    }
    fn every(&mut self, a: &mut App) {
        a.after_page::<Home>(20_000, |p, a| if p.talk == Ai::Live {
            p.flush(a);
            p.every(a);
        });
    }
    fn save(&mut self, a: &mut App) {
        a.cancel(self.timer);
        if self.about == self.sent {
            return;
        }
        self.status = "saving…";
        let x = self.about.clone();
        a.api::<Home>("POST", "/api/profile", json!({ "about": x }), move |p, _, r| {
            if r.ok() {
                p.sent = x;
            }
            p.status = if r.ok() { "saved" } else { "not saved — check your connection" };
        });
    }

    fn lobby(&self, a: &App) -> Node {
        let on_stage = |kids| div("flex flex-col items-center justify-center py-6 text-center", [kids]);
        if self.phase == Phase::Searching {
            return on_stage(div("flex flex-col items-center gap-5", [
                div("relative flex h-20 w-20 items-center justify-center", [
                    div("absolute inset-0 animate-pulse rounded-full bg-accent/20", []),
                    div("flex h-20 w-20 items-center justify-center rounded-full border border-accent/40", [icon("loader-circle", 24.0, "spin text-accent")]),
                ]),
                t("h1", "finding someone…"),
                t("text-[13px] text-mute", if self.waiting > 1 { format!("{} people looking right now", self.waiting) } else { "you’re first in line — hang tight".into() }),
                if self.parked {
                    div("flex items-center gap-1.5 text-[12.5px] text-accent", [icon("check", 13.0, ""), t("", "we’ll notify you as soon as someone joins — feel free to close the app.")])
                } else {
                    div("btn disabled:opacity-50", [icon("bell-ring", 13.0, ""), t("", if self.parking { "setting up…" } else { "notify me when someone’s ready" })]).tap(on(|p: &mut Home, a| p.park(a))).off(self.parking)
                },
                if self.park_err.is_empty() { none() } else { t("max-w-[320px] text-[12px] text-danger", self.park_err) },
                t("btn btn-ghost !text-mute", "cancel").tap(on(|p: &mut Home, _| p.stop())),
            ]));
        }
        let wants = [("a", "anyone"), ("f", "girls"), ("m", "guys")].map(|(w, l)| t(if self.want == w { "btn btn-ghost !px-2.5 !py-1 !text-accent" } else { "btn btn-ghost !px-2.5 !py-1 !text-mute" }, l).tap(on(move |p: &mut Home, _| {
            p.want = w.into();
            let _ = std::fs::write(net::file("talk-want"), w);
        })));
        on_stage(div("flex w-full max-w-[520px] flex-col items-center gap-5", [
            rich("display text-[clamp(30px,6vw,54px)] whitespace-pre-line", [run("", "talk to someone\n"), run("text-accent", "new"), run("", ".")]),
            t("max-w-[34ch] text-[14px] leading-[1.6] text-ink-soft", "a quick voice or video call with someone who likes what you like."),
            if self.asking {
                div("card flex w-full flex-col items-center gap-2", [
                    t("text-[13px] text-ink", "what about you?"),
                    div("flex gap-2", [("f", "a girl", "btn"), ("m", "a guy", "btn"), ("o", "neither", "btn btn-ghost")].map(|(g, l, c)| t(c, l).tap(on(move |p: &mut Home, a| p.set_gender(a, g))))),
                    if self.gender_err { t("text-[12px] text-danger", "could not save that — try again.") } else { none() },
                ])
            } else { none() },
            match &self.peer {
                Some((id, name)) if self.phase == Phase::Ended => div("card flex w-full items-center gap-3 text-left", [
                    div("min-w-0 flex-1", [t("text-[13px] text-ink", format!("you talked to {name}")), t("text-[11.5px] text-mute", "want to keep talking?")]),
                    div("btn shrink-0", [icon("message-square", 13.0, ""), t("", "message")]).go(format!("/chat/{id}")),
                ]),
                _ => none(),
            },
            div("flex items-center gap-2", [
                div(if self.no_cam { "btn !h-[52px] !w-[52px] !p-0 !text-mute" } else { "btn !h-[52px] !w-[52px] !p-0" }, [icon(if self.no_cam { "video-off" } else { "video" }, 18.0, "")]).label(if self.no_cam { "camera off" } else { "camera on" }).tap(on(|p: &mut Home, _| {
                    p.no_cam = !p.no_cam;
                    let _ = std::fs::write(net::file("talk-cam"), if p.no_cam { "0" } else { "1" });
                })),
                div("btn btn-amber min-h-[52px] !px-7 !text-[15px]", [icon("mic", 16.0, ""), t("", if self.phase == Phase::Ended { "talk to someone else" } else { "start talking" })]).tap(on(|p: &mut Home, a| p.begin(a))),
            ]),
            if self.err.is_empty() { none() } else { t("text-[12px] text-danger", self.err.clone()) },
            div("w-full text-left", [over("", "your interests"), interests::<Home>(&self.tags)]),
            div("flex items-center gap-1 text-[12.5px]", std::iter::once(t("mr-1 text-mute", "meet:")).chain(wants).collect::<Vec<_>>()),
            div("w-full text-left", [
                over("", "where to meet"),
                places::<Home>(a, &self.place, "any country", false),
                t("mt-1 text-[12px] text-ink-soft", "matches use the location people set in their profiles."),
            ]),
            if a.signed_in() && a.user["is_device"] != true { none() } else { t("text-[11.5px] text-mute", "no signup needed — just tap to start. you can save your account later.") },
        ]))
    }
    fn bot(&self, a: &App) -> Node {
        const BTN: &str = "btn btn-amber !min-h-11 !px-5 !py-2 !text-sm disabled:opacity-50";
        let known = a.signed_in();
        let live = self.talk == Ai::Live;
        div("mx-auto flex w-full max-w-3xl flex-col gap-6 py-6", [
            t("h1", "talk to red"),
            t("max-w-prose leading-relaxed text-ink-soft", if live { "go ahead and talk — you can interrupt anytime." } else { "have a quick voice chat with red. it’ll get to know you and help write your bio so you get better matches — and it always asks before adding anything personal." }),
            if known {
                let mut rows: Vec<Node> = self.rows.iter().map(|(me, x)| div(if *me { "text-sm text-ink" } else { "text-sm text-ink-soft" }, [
                    t("text-[10px] uppercase tracking-[0.2em] text-ink-soft", if *me { "you" } else { "red" }),
                    t("mt-1 whitespace-pre-wrap", x.clone()),
                ])).collect();
                if live && rows.is_empty() {
                    rows.push(t("text-sm text-ink-soft", "say something."));
                }
                div("flex min-h-32 flex-col gap-3", rows)
            } else { none() },
            if known {
                div("border-t border-line pt-3", [
                    over("!text-ink-soft", "your description"),
                    if self.learned { t("text-sm text-ink", "updated from your chat") } else { none() },
                    field("field min-h-24 leading-[1.6]", Field { key: "about".into(), value: self.about.clone(), hint: "what are you like? what do you care about, what do you believe, how do you see things? the more you say, the closer your match.".into(), max: 1800, lines: true, ..Default::default() }),
                    div("mt-[11.6px] flex min-h-4 justify-between text-[11.5px] text-mute", [
                        t(if self.status.starts_with("not") { "text-danger" } else { "" }, self.status),
                        if self.about.encode_utf16().count() > 1500 { t("", format!("{}/1800", self.about.encode_utf16().count())) } else { none() },
                    ]),
                ])
            } else { none() },
            if self.ai_err.is_empty() { none() } else { t("text-sm text-danger", self.ai_err) },
            div("flex items-center gap-2", if !known {
                vec![t(BTN, "sign in to talk").go("/login?next=%2F")]
            } else {
                match self.talk {
                    Ai::Live => vec![
                        div("btn min-h-11 min-w-11 !px-0", [icon(if self.muted { "mic-off" } else { "mic" }, 16.0, "")]).label(if self.muted { "unmute" } else { "mute" }).tap(on(|p: &mut Home, _| {
                            p.muted = !p.muted;
                            java::up("mic", &[], &[!p.muted as i32]);
                        })),
                        div(BTN, [icon("phone-off", 16.0, ""), t("", "end")]).tap(on(|p: &mut Home, a| p.hang(a))),
                        if self.loud { div("flex items-center gap-1 text-xs text-ink-soft", [icon("audio-lines", 14.0, ""), t("", "speaking")]) } else { none() },
                    ],
                    Ai::Connecting => vec![div(BTN, [icon("loader-circle", 16.0, "spin"), t("", "connecting")]).off(true)],
                    _ => vec![div(BTN, [icon("mic", 16.0, ""), t("", if self.talk == Ai::Ended { "talk again" } else { "talk" })]).tap(on(|p: &mut Home, a| p.chat(a)))],
                }
            }),
        ])
    }
}

/// true when the microphone answer was for the ai and not for a call
pub fn mic(a: &mut App, v: &str) -> bool {
    if a.call.is_some() {
        return false;
    }
    let (Ok(uid), ok) = (a.get("ai").parse(), v != "0") else { return false };
    a.with::<Home>(Some(uid), |p, _| {
        if p.talk != Ai::Connecting {
        } else if ok {
            voice::start(&p.key.0, &p.key.1, live);
        } else {
            (p.ai_err, p.talk) = ("no mic access", Ai::Ended);
        }
    });
    true
}
/// news from the ai's line
pub fn live(a: &mut App, k: &'static str, v: String) {
    let Ok(uid) = a.get("ai").parse() else { return };
    a.with::<Home>(Some(uid), |p, a| match k {
        _ if !matches!(p.talk, Ai::Connecting | Ai::Live) => {}
        "open" => {
            p.talk = Ai::Live;
            java::up("callOpen", &[], &[]);
            p.every(a);
        }
        "end" => {
            p.ai_err = "voice dropped";
            p.hang(a);
        }
        "learn" => p.facts.push(v),
        "loud" => p.loud = true,
        "hush" => p.loud = false,
        _ => {
            let me = k == "u";
            // words come in pieces, so the same speaker goes on in the same row
            match p.rows.last_mut() {
                Some(r) if r.0 == me => r.1.push_str(&v),
                _ => p.rows.push((me, v)),
            }
        }
    });
}

impl Page for Home {
    fn data(&mut self, a: &mut App, d: Value) {
        if self.gender.is_empty() {
            self.gender = s(&d, "gender").into();
        }
        if self.about == self.sent {
            self.about = s(&d, "about").into();
            self.sent = self.about.clone();
        }
        if d["interests"].is_array() {
            self.tags.fill(&d["interests"]);
        }
        self.start.fill(&d["interests"], &d["age"]);
        (self.ready, self.shut) = (true, !self.only && d["ready"] != true);
        // back from the "someone wants to talk" alert: a button here would waste the moment
        if std::mem::take(&mut self.auto) && !self.shut {
            self.begin(a);
        }
    }
    fn typed(&mut self, a: &mut App, k: &str, v: &str) {
        if k == "tag" {
            self.tags.tag = v.into();
            return;
        }
        if k != "about" {
            return self.start.typed(k, v);
        }
        (self.about, self.status) = (v.into(), "");
        a.cancel(self.timer);
        self.timer = a.after_page::<Home>(2160, |p, a| p.save(a));
    }
    fn enter(&mut self, a: &mut App, k: &str) {
        match k {
            "tag" => add_interest(self, a),
            "word" if self.start.blank() => {}
            "word" => self.start.typed("word", ","),
            "years" => start::save(self, a),
            _ => {}
        }
    }
    fn leave(&mut self, a: &mut App) {
        self.stop();
        self.hang(a);
        if self.about != self.sent {
            net::send("POST", "/api/profile".into(), net::Body::Json(json!({ "about": self.about })), |_, _| {});
        }
    }
    fn seen(&mut self, a: &mut App, is: bool) {
        // out of sight there is no one to answer, and a parked person is only called back once their line is closed
        if !is && self.phase == Phase::Searching {
            self.stop();
            self.paused = !a.shown;
        } else if is && std::mem::take(&mut self.paused) && self.phase == Phase::Idle {
            self.begin(a);
        }
        if !is && a.shown {
            self.hang(a); // another page opened over the ai
        }
    }
    fn view(&self, a: &App) -> Node {
        if self.only {
            return if self.ai { self.bot(a) } else { self.lobby(a) };
        }
        let tab = |ai: bool, l: &'static str| t(if self.ai == ai { "btn btn-amber min-h-11" } else { "btn min-h-11" }, l).tap(on(move |p: &mut Home, a| {
            // the site throws the other half away
            if ai { p.stop() } else { p.hang(a) }
            p.ai = ai;
        }));
        div("mx-auto w-full max-w-3xl", [
            div("grid grid-cols-2 gap-2", [tab(false, "meet someone"), tab(true, "chat with ai")]),
            if self.ai { self.bot(a) } else if self.shut { div("pt-6", [self.start.view::<Home>(a, "what are you into?", "drop a few words. red finds the people who’d drop the same ones.", "find me someone to talk to", None)]) } else { self.lobby(a) },
        ])
    }
}
