//! People: src/lib/components/People.svelte behind Start.svelte. Faces and a number, nothing
//! else; names wait until you talk.
use super::parts::*;
use super::start::*;
use super::*;
use crate::alerts;
use crate::app::{modal, on};

#[derive(Default)]
pub struct Find {
    start: Start,
    ready: bool,
    me: Value,
    tags: Tags,
    q: String,
    sex: String,
    from: String,
    to: String,
    p: Place,
    online: bool,
    found: Option<Vec<Value>>,
    narrowed: bool, // what is on screen answers a search, so there is no room for you or your friends in it
    failed: bool,
    busy: bool,
    filters: bool,
    open: Option<Value>,
    gone: &'static str,
    mine: bool,
    photo: &'static str, // "", busy, bad
    ringing: bool,
}
impl HasPlace for Find {
    fn place(&mut self) -> &mut Place {
        &mut self.p
    }
}
impl HasTags for Find {
    fn tags(&mut self) -> &mut Tags {
        &mut self.tags
    }
}
impl HasStart for Find {
    fn start(&mut self) -> &mut Start {
        &mut self.start
    }
}
impl Find {
    fn set(&self) -> usize {
        [&self.sex, &self.from, &self.to, &self.p.country, &self.p.region].iter().filter(|x| !x.is_empty()).count() + self.online as usize
    }
    fn load(&mut self, a: &mut App) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let q: Vec<String> = [("q", self.q.trim()), ("gender", &self.sex), ("age_min", &self.from), ("age_max", &self.to), ("country", &self.p.country), ("state", &self.p.region), ("online", if self.online { "1" } else { "" })]
            .iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!("{k}={}", net::enc(v))).collect();
        let narrowed = !q.is_empty();
        a.api::<Find>("GET", format!("/api/people?{}", q.join("&")), Value::Null, move |p, _, r| {
            (p.busy, p.failed) = (false, !r.ok());
            if r.ok() {
                (p.found, p.narrowed) = (Some(r.json()["r"].as_array().cloned().unwrap_or_default()), narrowed);
            }
        });
    }
    fn hide(&mut self, a: &mut App, report: bool) {
        let Some(id) = self.open.as_ref().map(|x| s(x, "id").to_string()) else { return };
        if report {
            net::send("POST", "/api/report".into(), net::Body::Json(json!({ "peer": id, "reason": "from the people grid" })), |_, _| {});
        }
        a.api::<Find>("POST", "/api/hide", json!({ "id": id }), move |p, _, r| {
            if !r.ok() {
                p.gone = "that didn’t work. try again.";
                return;
            }
            p.open = None;
            if let Some(v) = &mut p.found {
                v.retain(|y| s(y, "id") != id);
            }
        });
    }
    fn close_me(&mut self, a: &mut App) {
        self.mine = false;
        a.reload();
    }
    fn grid(&self, a: &App) -> Node {
        let n = if a.e.w >= 560.0 { 4 } else { 3 };
        let side = if a.e.w < 640.0 { 14.0 } else { 20.0 };
        let px = ((a.e.w - a.e.safe[1] - a.e.safe[3] - side * 2.0).min(640.0) - 16.0 * (n - 1) as f32) / n as f32;
        const CELL: &str = "flex flex-col items-center gap-2";
        const NUM: &str = "text-[17px] font-medium tracking-[-0.02em] tabular-nums";
        let hole = |i: usize, plus: bool| div(format!("flex h-[{px}px] w-[{px}px] items-center justify-center rounded-full border border-dashed border-line-2 text-ink-soft opacity-{}", 100 - i * 10), [if plus { icon("plus", 22.0, "") } else { none() }]);
        let mut cells = vec![];
        if !self.narrowed {
            let pic = s(&self.me, "p");
            cells.push(div(CELL, [
                div("relative", [
                    face(pic, &self.tags.all, px, None, false),
                    if pic.is_empty() { div("absolute right-0 bottom-0 flex h-8 w-8 items-center justify-center rounded-full border-2 border-ground bg-ink text-ground", [icon("camera", 14.0, "")]) } else { none() },
                ]),
                t("text-[17px] font-medium tracking-[-0.02em] text-mute", "you"),
            ]).label("you").tap(on(|p: &mut Find, _| p.mine = true)));
        }
        match &self.found {
            Some(v) => {
                for x in v {
                    let (m, x) = (x["m"].as_i64(), x.clone());
                    cells.push(div(CELL, [
                        face(s(&x, "p"), &list(&x["i"]), px, m, x["o"] == true),
                        match m {
                            Some(m) => rich(NUM, [run("", m.to_string()), run("text-[12px] text-ink-soft", "%")]),
                            None => t(NUM, "new"),
                        },
                    ]).label(m.map_or("someone new".into(), |m| format!("{m}% like you"))).tap(on(move |p: &mut Find, _| (p.open, p.gone) = (Some(x.clone()), ""))));
                }
                // empty circles: a small crowd still looks like a place with room in it
                for i in 0..if self.narrowed { 0 } else { 8usize.saturating_sub(v.len()) } {
                    cells.push(div(CELL, [hole(i, i == 0), t("text-[17px] text-mute", if i == 0 { "a friend?" } else { "\u{a0}" })]).label("bring a friend").tap(share));
                }
            }
            None if self.failed => {}
            None => cells.extend((0..8).map(|i| div(CELL, [hole(i, false), t(NUM, "\u{a0}")]))),
        }
        let kind = if n == 4 { "grid grid-cols-4 gap-x-4 gap-y-[22px]" } else { "grid grid-cols-3 gap-x-4 gap-y-[22px]" };
        div(format!("mt-5 {kind} {}", if self.busy && self.found.is_some() { "opacity-50" } else { "" }), cells)
    }
}
impl Page for Find {
    fn data(&mut self, a: &mut App, d: Value) {
        self.start.fill(&d["interests"], &d["age"]);
        self.ready = d["ready"] == true;
        self.me = d["me"].clone();
        if self.ready {
            self.tags.fill(&d["me"]["i"]);
            self.load(a);
        }
    }
    fn bare(&self) -> bool {
        !self.ready
    }
    fn typed(&mut self, _: &mut App, k: &str, v: &str) {
        *match k {
            "q" => &mut self.q,
            "from" => &mut self.from,
            "to" => &mut self.to,
            "tag" => &mut self.tags.tag,
            _ => return self.start.typed(k, v),
        } = v.into();
    }
    fn enter(&mut self, a: &mut App, k: &str) {
        match k {
            "q" => {
                java::hide_keys();
                self.load(a);
            }
            "tag" => add_interest(self, a),
            "word" if self.start.blank() => {}
            "word" => self.start.typed("word", ","),
            _ => save(self, a),
        }
    }
    fn picked(&mut self, a: &mut App, what: &str, _: String, kind: String, bytes: Vec<u8>) {
        if what != "face" {
            return;
        }
        self.photo = "busy";
        let uid = a.uid();
        net::send("POST", "/api/face".into(), net::Body::Raw(kind, bytes), move |a, r| a.with::<Find>(Some(uid), |p, _| {
            match r.filter(net::Reply::ok) {
                Some(r) => (p.photo, p.me["p"]) = ("", r.json()["p"].clone()),
                None => p.photo = "bad",
            }
        }));
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.mine {
            self.close_me(a);
            return true;
        }
        self.open.take().is_some() || std::mem::take(&mut self.filters)
    }
    fn over(&self, a: &App) -> Vec<Node> {
        if self.filters {
            let age = |k: &'static str, v: &str, hint: &'static str| field("field w-full", Field { key: k.into(), value: v.into(), hint: hint.into(), kind: 3, max: 3, ..Default::default() });
            return modal("filters", false, on(|p: &mut Find, _| p.filters = false), vec![
                div("filters flex flex-col gap-4", [
                    select(a, "gender", &self.sex, vec![("m".into(), "male".into()), ("f".into(), "female".into()), ("o".into(), "other".into())], "any gender", |a, v| {
                        let v = v.to_string();
                        a.with::<Find>(None, |p, _| p.sex = v);
                    }),
                    div("flex min-w-0 gap-3", [div("min-w-0 flex-1", [age("from", &self.from, "age from")]), div("min-w-0 flex-1", [age("to", &self.to, "to")])]),
                    places::<Find>(a, &self.p, "any country", false),
                    check(self.online, "online now", "min-h-11 text-[13.5px] text-ink").tap(on(|p: &mut Find, _| p.online = !p.online)),
                ]),
                div("mt-6 flex items-center gap-3 border-t border-line pt-5", [
                    t("btn", "clear").tap(on(|p: &mut Find, _| (p.sex, p.from, p.to, p.p, p.online) = Default::default())),
                    t("btn btn-amber ml-auto", "apply").tap(on(|p: &mut Find, a| {
                        p.filters = false;
                        p.load(a);
                    })),
                ]),
            ]);
        }
        let px = (a.e.w * 0.54).min(220.0);
        if let Some(x) = &self.open {
            let (words, both) = (list(&x["i"]), list(&x["b"]));
            let m = x["m"].as_i64();
            let line: Vec<String> = x["ag"].as_i64().map(|n| n.to_string()).into_iter().chain(Some(s(x, "pl").to_string()).filter(|p| !p.is_empty())).collect();
            let chips = both.iter().chain(words.iter().filter(|w| !both.contains(w))).map(|w| t(if both.contains(w) { "rounded-full px-3.5 py-1.5 text-[13.5px] bg-accent text-accent-ink" } else { "rounded-full px-3.5 py-1.5 text-[13.5px] bg-white/6 text-ink-soft" }, w.clone())).collect::<Vec<_>>();
            let to = hello(s(x, "id"), &both);
            return modal(m.map_or("someone new".into(), |m| format!("{m}% like you")), false, on(|p: &mut Find, _| p.open = None), vec![div("flex flex-col items-center gap-5 py-3 text-center", [
                face(s(x, "p"), &words, px, None, x["o"] == true),
                if line.is_empty() { none() } else { t("text-[14px] text-ink-soft", line.join(" · ")) },
                div("flex flex-wrap justify-center gap-2", chips),
                if s(x, "a").is_empty() { none() } else { t("max-w-[44ch] text-[14px] leading-[1.55] text-ink-soft", s(x, "a").to_string()) },
                t("btn btn-amber h-[52px] w-full text-[16px]", "say hi").tap(on(move |p: &mut Find, a| {
                    p.open = None;
                    a.after(0, { let to = to.clone(); move |a| a.go(&to) });
                })),
                div("flex gap-6 text-[12.5px] text-mute", [
                    t("flex min-h-9 items-center", "hide").tap(on(|p: &mut Find, a| p.hide(a, false))),
                    t("flex min-h-9 items-center", "report").tap(on(|p: &mut Find, a| p.hide(a, true))),
                ]),
                if self.gone.is_empty() { none() } else { t("text-[13px] text-danger", self.gone) },
            ])]);
        }
        if self.mine {
            let pic = s(&self.me, "p");
            let pick = |_: &mut App| java::pick("face", "image/*", false);
            return modal("you", false, on(|p: &mut Find, a| p.close_me(a)), vec![div("flex flex-col items-center gap-5 py-3", [
                div("relative", [
                    face(pic, &self.tags.all, px, None, false),
                    if self.photo == "busy" { div("absolute inset-0 flex items-center justify-center rounded-full bg-black/60", [icon("loader-circle", 26.0, "spin")]) } else { none() },
                ]).label("choose a photo").tap(pick),
                div("flex flex-wrap justify-center gap-2", [
                    div("btn h-11 text-[14px]", [icon("camera", 15.0, ""), t("", if pic.is_empty() { "add a photo" } else { "change photo" })]).off(self.photo == "busy").tap(pick),
                    if self.me["guest"] == true { t("btn h-11 text-[14px]", "use my google photo").go("/google?next=/find") } else { none() },
                ]),
                if self.photo == "bad" { t("text-[13px] text-danger", "that photo didn’t work. try another.") } else { none() },
                if self.me["guest"] == true { t("max-w-[34ch] text-center text-[13px] leading-[1.5] text-mute", "signing in with google also keeps your chats if you lose this phone.") } else { none() },
                div("w-full", [interests::<Find>(&self.tags)]),
            ])]);
        }
        vec![]
    }
    fn view(&self, a: &App) -> Node {
        if !self.ready {
            return self.start.view::<Find>(a, "what are you into?", "drop a few words. red finds the people who’d drop the same ones.", "show me my people", None);
        }
        let empty = self.found.as_ref().is_some_and(Vec::is_empty);
        div("mx-auto w-full max-w-[640px]", [
            div("flex gap-2", [
                div("relative min-w-0 flex-1", [
                    field("field h-12 w-full rounded-full pr-4 pl-11", Field { key: "q".into(), value: self.q.clone(), hint: "look for anything".into(), kind: 4, ..Default::default() }).label("look for people"),
                    icon("search", 16.0, "absolute top-1/2 left-4 -translate-y-1/2 text-mute"),
                ]),
                filter_button("btn relative h-12 w-12 px-0 py-0", self.set(), "filters").tap(on(|p: &mut Find, _| p.filters = true)),
            ]),
            self.grid(a),
            if self.failed {
                rich("mt-6 text-center text-[14px] text-ink-soft", [run("", "couldn’t load people. "), run("text-accent", "try again").tap(on(|p: &mut Find, a| p.load(a)))])
            } else if empty {
                t("mx-auto mt-7 max-w-[36ch] text-center text-[15px] leading-[1.5] text-ink-soft", if self.narrowed { "nobody like that yet. try fewer filters, or another word." } else { "you’re early. everyone who joins after this gets checked against you." })
            } else { none() },
            div("mt-9 flex flex-col gap-2.5", [
                div("btn btn-amber h-[52px] text-[15.5px]", [icon("link-2", 17.0, ""), t("", "how alike are you and a friend?")]).tap(share),
                match a.push {
                    2 => div("flex items-center justify-center gap-2 py-2 text-[13.5px] text-ink-soft", [icon("bell-ring", 14.0, ""), t("", format!("once a day at {}, only if someone new fits you.", bell()))]),
                    1 => div("btn h-[52px] text-[15.5px]", [icon("bell-ring", 16.0, ""), t("", "tell me when someone like me joins")]).off(self.ringing).tap(on(|p: &mut Find, a| {
                        p.ringing = true;
                        let uid = a.uid();
                        alerts::enable(a, move |a, _| a.with::<Find>(Some(uid), |p, _| p.ringing = false));
                    })),
                    3 => t("py-2 text-center text-[13.5px] text-ink-soft", "notifications are blocked. allow them for red in your phone’s settings."),
                    _ => none(),
                },
            ]),
        ])
    }
}
/// the sliders button, with how many filters are set
pub fn filter_button(cls: &'static str, n: usize, label: &'static str) -> Node {
    div(cls, [
        icon("sliders-horizontal", 17.0, ""),
        if n > 0 { div("absolute -right-1 -top-1 flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-accent px-1 text-[10px] font-semibold text-accent-ink", [t("", n.to_string())]) } else { none() },
    ]).label(label)
}
