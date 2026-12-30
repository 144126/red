//! The front door: src/lib/components/Start.svelte, Face.svelte and lib/alike.ts.
//! Your words fill a circle, and the circle is who you are here until you add a picture.
use super::*;
use crate::app::on;

const WORDS: usize = 3;
const ADULT: i64 = 18;
/// the hour, in utc, when the daily bell rings
const BELL: f64 = 18.0;

pub const SAY: &str = "how alike are we? add a few words and see.";
const IDEAS: &str = "football,anime,night owl,music,overthinker,gym,cooking,introvert,movies,gaming,faith,coding,voice notes,fashion,reading,business,dancing,bad jokes,photography,travel,art,early bird,dogs,cats,crypto,singing,k-drama,basketball,writing,long walks,extrovert,cars,design,memes,nursing,hair,3d animation,poetry";

pub fn list(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| Some(x.as_str()?.to_string())).collect()
}
/// the sheet that sends "how alike are we?" to a friend
pub fn share(a: &mut App) {
    java::up("share", &["red", &format!("{SAY} {}/m/{}", net::ORIGIN, s(&a.user, "username"))], &[]);
}
/// "7:00 pm", where this phone is
pub fn bell() -> String {
    clock((now() / 86_400_000.0).floor() * 86_400_000.0 + BELL * 3_600_000.0)
}
/// where a first message to someone starts, already written when there is something to say
pub fn hello(id: &str, both: &[String]) -> String {
    match both.first() {
        Some(w) => format!("/chat/{id}?say={}", net::enc(&format!("we both said {w}. you first."))),
        None => format!("/chat/{id}"),
    }
}

/// type that fills the circle: fewer letters, bigger letters
fn size(words: &[String], px: f32) -> f32 {
    let all: usize = words.iter().map(|w| w.chars().count() + 2).sum();
    let long = words.iter().map(|w| w.chars().count()).max().unwrap_or(0).max(4);
    (118.0 / long as f32).min(62.0 / (all.max(6) as f32).sqrt()).min(20.0) * px / 100.0
}
/// one person, `px` across: their picture, or their own words. The less alike, the less colour
pub fn face(pic: &str, words: &[String], px: f32, m: Option<i64>, online: bool) -> Node {
    let grey = m.map_or(0.0, |m| ((85 - m) as f32 / 55.0).clamp(0.0, 1.0));
    let mix = |c: f32| (c + (40.0 - c) * grey) as u8;
    let some = &words[..words.len().min(5)];
    let (fs, dot) = (size(some, px), (px * 0.13).min(16.0));
    div(format!("relative h-[{px}px] w-[{px}px] shrink-0"), [
        div(format!("flex h-full w-full flex-wrap content-center items-center justify-center overflow-hidden rounded-full p-[{}px] gap-x-[{}px] bg-[#{:02x}{:02x}{:02x}] text-[{fs}px] leading-[1.22] tracking-[-0.02em] text-ink", px * 0.11, fs * 0.55, mix(116.0), mix(19.0), mix(31.0)),
            if pic.is_empty() { some.iter().map(|w| t("max-w-full truncate", w.clone())).collect::<Vec<_>>() } else { vec![] }),
        if pic.is_empty() { none() } else { img(format!("absolute inset-0 h-full w-full rounded-full object-cover grey-{}", (grey * 100.0) as i32), pic.to_string()) },
        if online { div(format!("absolute right-[{}px] bottom-[{}px] h-[{dot}px] w-[{dot}px] rounded-full border-2 border-ground bg-emerald-400", px * 0.07, px * 0.07), []).label("online") } else { none() },
    ])
}

#[derive(Default)]
pub struct Start {
    pub mine: Vec<String>,
    word: String,
    age: String,
    grown: bool, // the server already knows an age, and it is enough
    known: bool,
    ideas: Vec<&'static str>,
    busy: bool,
    minor: bool,
    err: &'static str,
}
pub trait HasStart: Page {
    fn start(&mut self) -> &mut Start;
}
impl Start {
    /// the first answer from the server fills the circle; later ones must not undo what was typed since
    pub fn fill(&mut self, words: &Value, age: &Value) {
        self.busy = false;
        if !std::mem::replace(&mut self.known, true) {
            self.mine = list(words);
            self.grown = age.as_i64().is_some_and(|n| n >= ADULT);
            // a different handful each time, or everyone ends up the same six words
            let mut all: Vec<&str> = IDEAS.split(',').collect();
            while !all.is_empty() {
                self.ideas.push(all.swap_remove(net::rnd() as usize % all.len()));
            }
        }
    }
    fn has(&self, w: &str) -> bool {
        self.mine.iter().any(|x| x.to_lowercase() == w.to_lowercase())
    }
    fn add(&mut self, raw: &str) {
        for w in raw.split([',', '\n']) {
            let w: String = w.trim().chars().take(40).collect();
            if !w.is_empty() && !self.has(&w) && self.mine.len() < 30 {
                self.mine.push(w);
            }
        }
    }
    fn commit(&mut self) {
        let w = std::mem::take(&mut self.word);
        self.add(&w);
    }
    pub fn blank(&self) -> bool {
        self.word.trim().is_empty()
    }
    pub fn typed(&mut self, k: &str, v: &str) {
        match k {
            "word" => {
                // enter arrives as a lone comma: keep what was typed
                if v != "," {
                    self.word = v.into();
                }
                if v.contains([',', '\n']) {
                    self.commit();
                }
            }
            "years" => self.age = v.into(),
            _ => {}
        }
    }
    /// `beside` is someone to be compared with, drawn touching your circle
    pub fn view<P: HasStart>(&self, a: &App, title: &'static str, line: &'static str, go: &'static str, beside: Option<&Value>) -> Node {
        if self.minor {
            return div("flex flex-col items-center gap-3 py-24 text-center", [
                t("display text-[30px]", "red is for adults."),
                t("text-[14px] text-ink-soft", "you have to be 18 to meet people here. come back then."),
            ]);
        }
        let left = WORDS.saturating_sub(self.mine.len());
        let px = if beside.is_some() { (a.e.w * 0.44).min(190.0) } else { (a.e.w * 0.54).min(220.0) };
        // the words are tapped away here, so they keep a finger's size
        let fs = size(&self.mine, px).max(px * 0.062).min(px * 0.13);
        let word = |w: &String| {
            let x = w.clone();
            t("max-w-full truncate", w.clone()).label(format!("remove {w}")).tap(on(move |p: &mut P, _| p.start().mine.retain(|y| *y != x)))
        };
        let mut orb: Vec<Node> = self.mine.iter().map(word).collect();
        if orb.is_empty() {
            orb.push(t("text-[17px] text-mute", "you"));
        }
        let chips: Vec<Node> = self.ideas.iter().filter(|w| !self.has(w)).take(if left > 0 { 11 } else { 5 }).map(|w| {
            let w = *w;
            t("btn min-h-10 text-[13.5px]", w).tap(on(move |p: &mut P, _| p.start().add(w)))
        }).collect();
        let ask = left == 0 && !self.grown;
        let button = t(if left > 0 { "btn btn-amber h-[52px] w-full text-[16px] opacity-50" } else { "btn btn-amber h-[52px] w-full text-[16px]" },
            if left > 0 { Str::from(format!("{left} more to go")) } else if self.busy { "one second…".into() } else { go.into() }).off(self.busy || left > 0).tap(on(save::<P>));
        let chips = div("flex flex-wrap justify-center gap-2", chips);
        div("mx-auto flex w-full max-w-[460px] flex-col items-center gap-4", [
            div("text-center", [
                t("display text-[clamp(30px,8.4vw,44px)]", title),
                t("mx-auto mt-3 max-w-[34ch] text-[14.5px] leading-[1.5] text-ink-soft", line),
            ]),
            div("flex w-full justify-center", [
                div(format!("flex h-[{px}px] w-[{px}px] flex-wrap content-center items-center justify-center overflow-hidden rounded-full border p-[{}px] gap-x-[{}px] text-[{fs}px] leading-[1.25] tracking-[-0.02em] {}", px * 0.11, fs * 0.6,
                    if left > 0 { "border-dashed border-line-2 text-ink" } else { "border-accent bg-accent text-accent-ink" }), orb),
                match beside {
                    Some(b) => face(s(b, "p"), &list(&b["i"]), px, None, false),
                    None => none(),
                },
            ]),
            div("relative w-full", [
                field("field h-[52px] rounded-full px-5 text-[16px]", Field { key: "word".into(), value: self.word.clone(), hint: "type anything about you".into(), max: 200, ..Default::default() }).label("a word about you"),
                if self.word.trim().is_empty() { none() } else { t("btn btn-amber absolute top-[6px] right-[6px] h-10", "add").tap(on(|p: &mut P, _| p.start().commit())).keep() },
            ]),
            if ask {
                div("flex items-center gap-3 text-[14.5px] text-ink-soft", [
                    t("", "your age"),
                    div("w-20", [field("field h-[52px] rounded-full px-5 text-center text-[16px]", Field { key: "years".into(), value: self.age.clone(), kind: 3, max: 3, ..Default::default() }).label("your age")]),
                ])
            } else { none() },
            if self.err.is_empty() { none() } else { t("text-center text-[13px] text-danger", self.err) },
            // once there is enough, the last question and the button come before more ideas
            if left > 0 { div("w-full", [chips, div("h-4", []), button]) } else { div("w-full", [button, div("h-4", []), chips]) },
            if a.signed_in() && a.user["is_device"] != true { none() } else { t("min-h-9 text-[13px] text-mute underline underline-offset-4", "i have an account").go("/login") },
        ])
    }
}
pub fn save<P: HasStart>(p: &mut P, a: &mut App) {
    let k = p.start();
    k.commit();
    k.err = "";
    if k.mine.len() < WORDS {
        return java::focus("word", -1);
    }
    let age = k.age.trim().parse::<i64>().ok();
    let mut b = json!({ "interests": k.mine, "tz": java::text_of("here", &[], &[]) });
    if !k.grown {
        match age {
            None if k.age.trim().is_empty() => return java::focus("years", -1),
            Some(n) if (1..=120).contains(&n) => b["age"] = n.into(),
            _ => return k.err = "how old are you?",
        }
    }
    k.busy = true;
    java::hide_keys();
    a.api::<P>("POST", "/api/profile", b, move |p, a, r| {
        let k = p.start();
        if r.ok() {
            return a.reload();
        }
        k.busy = false;
        if r.json()["message"] == "minor" { k.minor = true } else { k.err = "that didn’t save. check your connection and try again." }
    });
}
