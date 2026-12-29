//! Voice and video calls, by the rules in src/lib/call.ts: everyone in a call is connected straight
//! to everyone else, and for each pair the lower id makes the offer. The wires are in line.rs.
use crate::app::{App, post, s};
use crate::line::{self, Do};
use crate::net::{self, Data};
use crate::ui::*;
use crate::screens::home;
use crate::{java, voice};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    /// waiting for the phone to allow the microphone, or to learn who is ringing
    Ask,
    Calling,
    Ringing,
    On,
}

pub struct Call {
    room: bool,
    id: String,
    name: String,
    members: Vec<String>,
    names: HashMap<String, String>,
    phase: Phase,
    live: bool, // microphone and wires are open
    links: HashSet<String>,
    peers: Vec<String>, // people whose voice is here, in the order they came
    early: Vec<(String, String)>,
    offer: String,
    want: bool,
    mic: bool,
    cam: bool,
    small: bool,
    err: String,
    since: Option<Instant>,
    pub pip: bool,
    st: Option<Stranger>,
    /// a picture of them arrived; a stranger's stays blurred until asked for
    seen: bool,
    veil: bool,
}

/// someone the talk lobby found for you
pub struct Stranger {
    pub page: u32,
    pub me: String,
    pub sub: String,
    pub conv: String,
    pub step: usize,
    pub wrapped: bool,
}

const VIDEO_FALLBACK: &str = "the camera did not start — you are in with audio only.";
const DENIED: &str = "camera/mic permission was denied — allow it in the phone's settings for this app.";

/// src/lib/prompts.ts: both people see the same three questions, picked from the conversation's name
const LADDER: [&[&str]; 3] = [
    &["what made you laugh out loud most recently?", "what's something you're weirdly good at?", "what did you do today that you would do again tomorrow?", "what were you into at fourteen that you would still defend?", "what's the best thing you've eaten this week?", "what would you be doing right now if you were not doing this?", "what's a small thing that reliably fixes your mood?"],
    &["what have you changed your mind about recently?", "what does everyone around you seem to want that you don't?", "what's a risk you're glad you took?", "what would you do with a completely free year?", "what do you believe that most people you know do not?", "what is something you are quietly proud of?", "what would you want more of, if it cost nothing?"],
    &["what's your first impression of me so far?", "what do you think we have in common that isn't obvious?", "what would you want to be asked that nobody asks you?", "if we talk again next week, what should i ask you about?", "what do you think i would be surprised to learn about you?"],
];
fn question(conv: &str, i: usize) -> &'static str {
    let seed = conv.encode_utf16().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619));
    LADDER[i][(seed >> (i * 5)) as usize % LADDER[i].len()]
}
const WRAP_AFTER: u64 = 7 * 60;
const SKIP_LOCK: u64 = 60;
/// a match that has not connected by now never will
const CONNECT_MS: u32 = 15_000;

impl Call {
    fn new(room: bool, id: String, name: String) -> Call {
        Call {
            room, id, name, members: vec![], names: HashMap::new(), phase: Phase::Ask, live: false, links: HashSet::new(), peers: vec![], early: vec![],
            offer: String::new(), want: false, mic: true, cam: false, small: false, err: String::new(), since: None, pip: false, st: None, seen: false, veil: false,
        }
    }
    pub fn is(&self, id: &str) -> bool {
        self.live && self.id == id
    }
    fn say(&self, to: &str, signal: Value) {
        let ctx = if self.room { format!("room:{}", self.id) } else { "dm".into() };
        net::ws_send(json!({ "type": "signal", "to": to, "signal": signal, "ctx": ctx }), false);
    }
    fn connect(&mut self, who: &str) {
        self.links.insert(who.into());
        line::tell(Do::Offer(who.into()));
        self.give(who);
    }
    /// addresses that came before there was a connection to use them
    fn give(&mut self, who: &str) {
        for (_, c) in self.early.extract_if(.., |e| e.0 == who) {
            line::tell(Do::Ice(who.into(), c));
        }
    }
    fn came(&mut self, who: &str) {
        if !self.peers.iter().any(|p| p == who) {
            self.peers.push(who.into());
        }
        self.phase = Phase::On;
        self.since.get_or_insert_with(Instant::now);
    }
}

pub fn meet(a: &mut App, id: String, name: String, st: Stranger, cam: bool) {
    let mut c = Call::new(false, id, name);
    (c.want, c.st, c.veil, a.call_err) = (cam, Some(st), true, None);
    a.call = Some(c);
    java::up("mayCall", &[], &[cam as i32]);
}
/// the written line about why these two, when it comes
pub fn blurb(a: &mut App, who: &str, say: String) {
    if let Some(c) = a.call.as_mut().filter(|c| c.id == who) {
        if let Some(st) = &mut c.st {
            st.sub = say;
        }
    }
}
/// the phone and camera buttons in a chat or a room
#[allow(clippy::too_many_arguments)]
pub fn begin(a: &mut App, room: bool, id: String, name: String, members: Value, names: HashMap<String, String>, online: bool, video: bool) {
    a.call_err = None;
    if !room && !online {
        a.call_err = Some(format!("{name} is offline — send a message instead."));
        return;
    }
    let mut c = Call::new(room, id, name);
    (c.names, c.want) = (names, video);
    a.call = Some(c);
    if let (Some(c), true) = (&mut a.call, room) {
        c.members = list(&members);
    }
    java::up("mayCall", &[], &[video as i32]);
}
fn list(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect()
}
pub fn members(a: &mut App, id: &str, v: &Value) {
    if let Some(c) = a.call.as_mut().filter(|c| c.room && c.id == id) {
        c.members = list(v);
    }
}

/// what the phone said about microphone, camera and window
pub fn said(a: &mut App, k: &str, v: &str) {
    let me = a.me().to_string();
    let Some(c) = &mut a.call else { return };
    match (k, v) {
        ("pip", _) => c.pip = v == "1",
        ("seen", _) => c.seen |= c.id == v,
        // the camera is taken or broken
        ("eye", _) => {
            (c.cam, c.err) = (false, VIDEO_FALLBACK.into());
            line::tell(Do::Cam(false));
        }
        // turning the camera on in the middle of a call
        ("call", "0" | "1") if c.live => c.err = DENIED.into(),
        ("call", _) if c.live => {
            c.cam = true;
            line::tell(Do::Cam(true));
        }
        ("call", "0") => {
            if let Some(st) = drop_call(a).and_then(|c| c.st) {
                return home::failed(a, st.page, DENIED);
            }
            a.call_err = Some(DENIED.into());
        }
        _ => {
            c.cam = c.want && v == "2";
            if c.want && !c.cam {
                c.err = VIDEO_FALLBACK.into();
            }
            if line::start(if c.room { format!("room:{}", c.id) } else { "dm".into() }, c.cam).is_err() {
                const NO: &str = "could not start the call.";
                if let Some(st) = a.call.take().and_then(|c| c.st) {
                    return home::failed(a, st.page, NO);
                }
                a.call_err = Some(NO.into());
                return;
            }
            java::up("callOpen", &[], &[]);
            c.live = true;
            let who = c.id.clone();
            if c.room {
                (c.phase, c.since) = (Phase::On, Some(Instant::now()));
                for m in c.members.iter().filter(|m| **m != me) {
                    c.say(m, json!({ "type": "join" }));
                }
            } else if c.st.is_some() {
                (c.phase, c.since) = (Phase::On, Some(Instant::now()));
                c.say(&who, json!({ "type": "join" }));
                let t0 = c.since;
                a.after(CONNECT_MS, move |a| if a.call.as_ref().is_some_and(|c| c.since == t0 && c.peers.is_empty()) { next(a, false) });
            } else if c.offer.is_empty() {
                c.phase = Phase::Calling;
                c.connect(&who);
            } else {
                c.links.insert(who.clone());
                line::tell(Do::Answer(who.clone(), std::mem::take(&mut c.offer)));
                c.give(&who);
                c.came(&who);
            }
            tick(a);
        }
    }
}

/// the clock on the call; it only runs while someone can see it
fn tick(a: &mut App) {
    if a.call.as_ref().is_some_and(|c| c.live) {
        a.dirty |= a.shown;
        a.after(1000, tick);
    }
}

fn end(a: &mut App) {
    if let Some(st) = drop_call(a).and_then(|c| c.st) {
        home::ended(a, st.page);
    }
}
/// hang up on this person and go straight back into the queue
fn next(a: &mut App, report: bool) {
    if let Some(c) = drop_call(a) {
        if let Some(st) = c.st {
            home::again(a, st.page, &c.id, report.then_some(&*st.conv));
        }
    }
}
fn drop_call(a: &mut App) -> Option<Call> {
    let c = a.call.take()?;
    // also said to someone still ringing here, whose site would otherwise go on "calling…" forever
    for who in c.links.iter().chain(Some(&c.id).filter(|_| !c.room && !c.offer.is_empty())) {
        c.say(who, json!({ "type": "bye" }));
    }
    line::stop();
    voice::clear();
    java::up("callOver", &[], &[]);
    a.dirty = true;
    if !a.shown {
        net::ws_close();
    }
    Some(c)
}
fn gone(a: &mut App, who: &str) {
    let Some(c) = &mut a.call else { return };
    c.links.remove(who);
    c.peers.retain(|p| p != who);
    c.early.retain(|e| e.0 != who);
    line::tell(Do::Drop(who.into()));
    voice::drop_one(who);
    if !c.room && c.id == who {
        c.offer.clear(); // they hung up first, so there is nobody to say bye to
        if c.st.is_some() { next(a, false) } else { end(a) }
    }
}
/// a connection died without a goodbye
pub fn lost(who: &str) {
    let who = who.to_string();
    post(Box::new(move |a| {
        gone(a, &who);
        a.dirty = true;
    }));
}

pub fn heard(a: &mut App, m: &Value) {
    if m["type"] == "ws_down" && a.call.as_ref().is_some_and(|c| c.phase != Phase::On) {
        return end(a);
    }
    if m["type"] != "signal" {
        return;
    }
    let (from, ctx, sig) = (s(m, "from").to_string(), s(m, "ctx"), &m["signal"]);
    let me = a.call.as_ref().and_then(|c| c.st.as_ref()).map_or(a.me(), |st| &st.me).to_string();
    let kind = s(sig, "type");
    let ours = |c: &Call| if c.room { ctx.strip_prefix("room:") == Some(&c.id) && c.members.contains(&from) } else { ctx == "dm" && c.id == from };
    let Some(c) = a.call.as_mut().filter(|c| ours(c)) else {
        if ctx == "dm" && kind == "offer" {
            if let Some(c) = &a.call {
                // on another call already
                if c.id != from {
                    net::ws_send(json!({ "type": "signal", "to": from, "signal": { "type": "bye" }, "ctx": "dm" }), false);
                }
            } else {
                ring(a, from, s(&sig["sdp"], "sdp").into());
            }
        }
        return;
    };
    let linked = c.links.contains(&from);
    match kind {
        "join" | "here" if c.live && !linked => {
            if me < from {
                c.connect(&from);
            } else if kind == "join" {
                c.say(&from, json!({ "type": "here" }));
            }
        }
        "offer" if c.live => {
            c.links.insert(from.clone());
            line::tell(Do::Answer(from.clone(), s(&sig["sdp"], "sdp").into()));
            c.give(&from);
            c.came(&from);
        }
        "offer" if !c.room => c.offer = s(&sig["sdp"], "sdp").into(),
        "answer" if linked => {
            line::tell(Do::Answered(from.clone(), s(&sig["sdp"], "sdp").into()));
            c.came(&from);
        }
        "ice" => {
            let addr = s(&sig["candidate"], "candidate").to_string();
            if linked {
                line::tell(Do::Ice(from, addr));
            } else if c.early.len() < 200 {
                c.early.push((from, addr));
            }
        }
        "bye" => gone(a, &from),
        _ => {}
    }
}

/// The site only rings while that chat is open. This rings on any page, so it first checks that the
/// two have talked before and that they are not muted: a stranger cannot make the phone ring.
fn ring(a: &mut App, from: String, sdp: String) {
    let mut c = Call::new(false, from.clone(), String::new());
    c.offer = sdp;
    a.call = Some(c);
    net::load(format!("/chat/{from}"), false, move |a, d| {
        let Some(c) = a.call.as_mut().filter(|c| c.id == from && c.phase == Phase::Ask && !c.offer.is_empty()) else { return };
        match d {
            Data::Page { d, .. } if d["muted"] != true && d["messages"].as_array().is_some_and(|m| !m.is_empty()) => {
                (c.name, c.phase) = (s(&d, "peer_name").into(), Phase::Ringing);
                java::up("ring", &[], &[1]);
                a.dirty = true;
                // nobody is there, or another phone of ours took it: go quiet, and say no bye that would cut that one off
                a.after(60_000, move |a| {
                    if let Some(c) = a.call.as_mut().filter(|c| c.phase == Phase::Ringing) {
                        c.offer.clear();
                        end(a);
                    }
                });
            }
            _ => a.call = None,
        }
    });
}

// ---- the call on the screen, src/lib/components/CallOverlay.svelte ----

/// what is behind the tile until a picture covers it
fn tile(who: &str, name: &str, chip: bool, veil: bool, cls: &str) -> Node {
    let first = |n: &str| n.chars().next().unwrap_or('?').to_lowercase().to_string();
    div(format!("relative overflow-hidden bg-black {cls}"), [
        div("absolute inset-0 flex flex-col items-center justify-center gap-2.5", [
            t("flex h-[clamp(52px,18%,104px)] w-[clamp(52px,18%,104px)] items-center justify-center rounded-full border border-line-2 bg-panel-solid text-[clamp(20px,7vw,38px)] text-ink-soft", first(name)),
        ]),
        if who.is_empty() { none() } else { video(format!("absolute inset-0 {} {}", if veil { "blur-2xl" } else { "" }, cls.split(' ').find(|c| c.starts_with("rounded")).unwrap_or("")), who) },
        if chip && !name.is_empty() { t("layer absolute bottom-1.5 left-1.5 max-w-[calc(100%-12px)] truncate rounded-full bg-black/55 px-2 py-0.5 text-[10.5px] text-ink", name.to_string()) } else { none() },
    ])
}
fn hang(size: f32, cls: &'static str) -> Node {
    div(cls, [icon("phone-off", size, "")]).label("hang up").tap(end)
}

impl Call {
    fn who(&self, p: &str) -> &str {
        if self.room { self.names.get(p).map_or("someone", String::as_str) } else { &self.name }
    }
    fn change(f: impl Fn(&mut Call) + 'static) -> impl Fn(&mut App) + 'static {
        move |a| {
            if let Some(c) = &mut a.call {
                f(c);
            }
        }
    }
    fn first(&self, cls: &str) -> Node {
        let p = self.peers.first();
        tile(p.map_or("", |p| p), p.map_or(&self.name, |p| self.who(p)), false, self.veil, cls)
    }
    /// the whole app shrunk to a corner of the screen, over other apps
    pub fn tiny(&self) -> Node {
        div("relative w-full h-screen bg-black", [self.first("h-full w-full")])
    }
    pub fn view(&self, a: &App) -> Vec<Node> {
        let sec = self.since.map_or(0, |t| t.elapsed().as_secs());
        let status = match self.phase {
            Phase::Ask => return vec![],
            Phase::Calling => "calling…".into(),
            Phase::Ringing => "incoming call".into(),
            Phase::On if sec >= 3600 => format!("{:02}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60),
            Phase::On => format!("{}:{:02}", sec / 60, sec % 60),
        };
        if self.phase == Phase::Ringing {
            return vec![div("layer absolute inset-0 flex flex-col items-center justify-center gap-8 bg-ground/98", [
                div("flex flex-col items-center gap-3", [
                    t("flex h-24 w-24 items-center justify-center rounded-full border border-line-2 bg-panel-solid text-[36px] text-ink-soft", self.name.chars().next().unwrap_or('?').to_lowercase().to_string()),
                    t("display text-[26px]", self.name.clone()),
                    t("eyebrow animate-pulse", status),
                ]),
                div("flex items-center gap-10", [
                    div("ctl ctl-end", [icon("phone-off", 22.0, "")]).label("decline").tap(end),
                    div("ctl border-transparent bg-emerald-500 text-white", [icon("phone", 22.0, "")]).label("answer").tap(|_| {
                        java::up("ring", &[], &[0]);
                        java::up("mayCall", &[], &[0]);
                    }),
                ]),
            ]).tap(|_| {}).key("call")];
        }
        if self.small {
            return vec![div("layer absolute bottom-3 right-3 w-[152px] overflow-hidden rounded-[14px] border border-line-2 bg-panel-solid shadow-2xl max-sm:bottom-[calc(58px+env(safe-area-inset-bottom))]", [
                self.first("h-[96px] w-full"),
                div("flex items-center gap-1 px-2 py-1.5", [
                    t("min-w-0 flex-1 truncate text-[11px] text-ink-soft", status),
                    div("text-mute", [icon("maximize-2", 13.0, "")]).label("expand call").tap(Call::change(|c| c.small = false)),
                    hang(14.0, "text-danger"),
                ]),
            ]).tap(Call::change(|c| c.small = false)).key("call small")];
        }
        let n = self.peers.len();
        let grid = if n <= 1 { "grid-cols-1" } else if n == 2 { "grid-cols-1 sm:grid-cols-2" } else { "grid-cols-2" };
        let mut tiles: Vec<Node> = if n == 0 { vec![self.first("h-full w-full rounded-[14px]")] } else {
            self.peers.iter().map(|p| tile(p, self.who(p), n > 1, self.veil, "h-full w-full rounded-[14px]")).collect()
        };
        if self.veil && self.seen {
            tiles.push(div("layer absolute inset-0 flex items-center justify-center text-[13px] text-ink", [t("rounded-full bg-black/55 px-3 py-1.5", "tap to see")]).tap(Call::change(|c| c.veil = false)).key("veil"));
        }
        if let Some(st) = &self.st {
            tiles.push(st.help(&self.id));
        }
        let left = SKIP_LOCK.saturating_sub(sec);
        let flip = |on: bool, icons: [&'static str; 2], says: [&'static str; 2]| div(if on { "ctl" } else { "ctl ctl-off" }, [icon(icons[!on as usize], 20.0, "")]).label(says[!on as usize]);
        let mut v = vec![div("layer absolute inset-0 flex flex-col bg-ground pt-[env(safe-area-inset-top)]", [
            div("flex shrink-0 items-center gap-3 px-4 py-3", [
                div("-m-3 p-3 text-mute", [icon("minimize-2", 16.0, "")]).label("minimize call").tap(Call::change(|c| c.small = true)),
                div("min-w-0", [
                    t("truncate text-[16px]", self.name.clone()),
                    t("truncate text-[11px] tabular-nums text-mute", status),
                ]),
                div("-m-3 ml-auto p-3 text-mute", [icon("picture-in-picture-2", 16.0, "")]).label("picture in picture").tap(|_| java::up("pip", &[], &[])),
            ]),
            if self.err.is_empty() { none() } else { t("shrink-0 px-4 pb-2 text-[12px] text-danger", self.err.clone()) },
            div(format!("relative grid min-h-0 flex-1 gap-1.5 px-1.5 {grid}"), tiles),
            if self.st.as_ref().is_some_and(|st| !st.wrapped && sec > WRAP_AFTER) {
                div("flex shrink-0 items-center justify-center gap-2 px-4 pb-1 text-[12.5px] text-ink-soft", [
                    t("", "been a while — keep going?"),
                    t("btn", "keep going").tap(Call::change(|c| if let Some(st) = &mut c.st { st.wrapped = true })),
                    t("btn", "wrap up").tap(end),
                ])
            } else { none() },
            div("flex shrink-0 items-center justify-center gap-3.5 px-4 py-5 pb-[calc(20px+env(safe-area-inset-bottom))]", [
                flip(self.mic, ["mic", "mic-off"], ["mute microphone", "unmute microphone"]).tap(Call::change(|c| {
                    c.mic = !c.mic;
                    java::up("mic", &[], &[c.mic as i32]);
                })),
                flip(self.cam, ["video", "video-off"], ["turn camera off", "turn camera on"]).tap(Call::change(|c| {
                    c.err.clear();
                    if c.cam {
                        c.cam = false;
                        line::tell(Do::Cam(false));
                    } else {
                        java::up("mayCall", &[], &[1]);
                    }
                })),
                match &self.st {
                    None => none(),
                    Some(_) if left > 0 => div("ctl relative", [icon("lock", 16.0, ""), div("absolute -bottom-5 inset-x-0 flex justify-center", [t("text-[10px] tabular-nums text-mute whitespace-nowrap", format!("{left}s"))])]).label(format!("next person — available in {left}s")),
                    Some(_) => div("ctl", [icon("skip-forward", 20.0, "")]).label("next person").tap(|a| next(a, false)),
                },
                // never locked: leaving because of harm must always be free
                if self.st.is_some() { div("ctl !h-9 !w-9 !border-transparent !bg-transparent !text-mute", [icon("flag", 15.0, "")]).label("report and leave").tap(|a| next(a, true)) } else { none() },
                hang(20.0, "ctl ctl-end"),
            ]),
        ]).tap(|_| {}).key("call big")];
        if self.cam {
            // Java lets a finger drag this one around
            v.push(div(format!("layer absolute right-3 top-[{}px] h-[132px] w-[99px] overflow-hidden rounded-[14px] border border-line-2 bg-black shadow-xl", 64.0 + a.e.safe[0]), [
                video("absolute inset-0 rounded-[13px]", "me"),
            ]).key("call me"));
        }
        v
    }
}

impl Stranger {
    /// the shared question is the third participant: it removes the "who talks first" freeze
    fn help(&self, id: &str) -> Node {
        // the site's fade from the ground colour up to nothing
        let fade = (0..32).map(|i| {
            let y = (i as f32 + 0.5) / 32.0;
            let a = if y < 0.5 { y * 2.0 * 85.0 } else { 85.0 + (y - 0.5) * 30.0 };
            div(format!("flex-1 bg-ground/{a:.0}"), [])
        }).collect::<Vec<_>>();
        div("layer absolute inset-x-0 bottom-0 flex flex-col items-center gap-2.5 px-4 pb-4 pt-12", [
            div("absolute inset-0 flex flex-col", fade),
            if self.sub.is_empty() { none() } else { t("relative rounded-full border border-accent/40 bg-accent-soft px-3 py-1 text-[11.5px] text-accent", self.sub.clone()) },
            t("relative max-w-[30ch] text-center text-[clamp(17px,4.5vw,23px)] leading-[1.25]", question(if self.conv.is_empty() { id } else { &self.conv }, self.step)),
            if self.step < 2 {
                div("relative btn btn-ghost !text-mute", [t("", "next question"), icon("arrow-right", 13.0, "")]).tap(Call::change(|c| if let Some(st) = &mut c.st { st.step += 1 }))
            } else { none() },
        ]).key("help")
    }
}

#[cfg(test)]
mod test {
    /// the same picks src/lib/prompts.ts makes
    #[test]
    fn same_questions() {
        assert_eq!([0, 1, 2].map(|i| super::question("a:b", i)), WANT);
    }
    const WANT: [&str; 3] = ["what did you do today that you would do again tomorrow?", "what do you believe that most people you know do not?", "what do you think we have in common that isn't obvious?"];
}
