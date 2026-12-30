//! The games: truth or dare for two (src/lib/tod_client.svelte.ts, TodPanel.svelte), the seat in a
//! room (seat_client.svelte.ts, SeatBar.svelte), card games (GameCard.svelte) and tic-tac-toe.
use super::talk::Talk;
use super::*;
use crate::app::{modal, on};
use crate::tod::{self, ANSWER_MAX, FORFEIT, OPEN_MS, RULES, TURNS, dot, emoji, int};

#[derive(Default)]
pub struct Tod {
    pub on: bool,
    g: Value,
    all: Value, // the last whole answer: b book, k streak, n nerve, x takes custom cards
    pub custom: String,
    loaded: bool,
    busy: bool,
    fault: &'static str,
    reason: &'static str,
    pub draft: String,
    pub image: String,
    uploading: bool,
    rewrites: u32,
    len: usize,
    burst: usize,
    counted: bool,
    typing: String,
    heard: u32,
    told: &'static str,
    idle: u32,
    off: f64,
    pending: Value,
    auto: String,
    sheet: u8, // 1 end, 2 skip, 3 dodge
    writing: bool,
    ticking: bool,
}
#[derive(Default)]
pub struct Seat {
    pub open: bool,
    v: Value,
    busy: bool,
    fault: &'static str,
    pub draft: String,
    off: f64,
    asked: f64, // when the clock last ran out and the server was asked
    ticking: bool,
}
#[derive(Default)]
pub struct Ttt {
    pub open: bool,
    g: Value,
    loaded: bool,
    busy: bool,
    err: &'static str,
}

type Do = fn(&mut Talk, &mut App);
fn b(cls: &str, name: impl Into<Str>, off: bool, f: impl Fn(&mut Talk, &mut App) + Clone + 'static) -> Node {
    t(format!("btn {cls} disabled:opacity-50"), name).tap(on(f)).off(off)
}
fn mid(x: impl Into<Str>) -> Node {
    t("text-center font-display text-3xl", x)
}
fn soft(x: impl Into<Str>) -> Node {
    t("text-center text-sm text-ink-soft", x)
}
fn turn_key(g: &Value) -> String {
    if g["n"].is_i64() { format!("{}:{}:{}", s(g, "i"), g["n"], tod::step(g)) } else { s(g, "i").into() }
}

// ---- truth or dare: what it does ----

impl Tod {
    fn me(&self, me: &str) -> Option<usize> {
        self.g["p"].as_array()?.iter().position(|x| x == me)
    }
    fn mine(&self, me: &str) -> bool {
        let m = self.me(me);
        m.is_some() && tod::actor(&self.g) == m
    }
    pub fn can_type(&self, me: &str) -> bool {
        self.mine(me) && matches!(tod::step(&self.g), 'a' | 'h') && !self.busy
    }
    pub fn uploading(&self) -> bool {
        self.uploading
    }
    pub fn step(&self) -> char {
        tod::step(&self.g)
    }
    /// an answer to a card, not one the other player wrote, may carry a picture
    pub fn can_draw(&self, me: &str) -> bool {
        self.can_type(me) && self.step() == 'a' && self.g["x"].is_null()
    }
    pub fn can_send(&self, me: &str) -> bool {
        self.can_type(me) && !self.uploading && (!self.draft.trim().is_empty() || !self.image.is_empty())
    }
    pub fn hint(&self, me: &str) -> &'static str {
        match (self.mine(me), self.step()) { (true, 'a') => "type it. no edits.", (true, 'h') => "answer why, or pass", _ => "wait for your move" }
    }
    fn left(&self) -> f64 {
        let o = self.g["o"].as_f64().unwrap_or(0.0);
        if o == 0.0 { 0.0 } else { (o + OPEN_MS - now() - self.off).clamp(0.0, OPEN_MS) }
    }
    pub fn notice(&self, me: &str) -> Option<String> {
        if self.g["s"] == "i" {
            return (int(&self.g["a"]) as usize != self.me(me)?).then(|| "they dared you".into());
        }
        self.mine(me).then(|| if self.g["c"].is_null() { "your move in truth or dare".into() } else { format!("{} card waiting for you", dot(&self.g["c"])) })
    }
    /// is this message part of the game still being played?
    pub fn live(&self, m: &Value) -> bool {
        m["gd"].is_object() && m["gd"]["i"] == self.g["i"] && matches!(s(&self.g, "s"), "i" | "p" | "o")
    }
    fn clear(&mut self) {
        self.image.clear();
        self.draft.clear();
        (self.rewrites, self.len, self.burst, self.counted) = (0, 0, 0, false);
    }
}
impl Talk {
    fn tod_url(&self) -> String {
        format!("/api/tod/{}", self.id)
    }
    fn tod_apply(&mut self, a: &mut App, r: Value) {
        let k = &mut self.tod;
        if let Some(t) = r["s"].as_f64() {
            k.off = t - now();
        }
        let g = &r["g"];
        if k.g.is_object() && (g.is_null() || (k.g["i"] == g["i"] && int(&k.g["v"]) > int(&g["v"]))) {
            return;
        }
        if turn_key(&k.g) != turn_key(g) {
            k.clear();
            k.reason = "";
            k.custom.clear();
        }
        if k.g["v"] != g["v"] {
            k.typing.clear();
        }
        k.g = g.clone();
        k.loaded = true;
        if !k.all.is_object() {
            k.all = json!({});
        }
        for x in ["b", "k", "n", "x"] {
            if let Some(v) = r.get(x) {
                k.all[x] = v.clone();
            }
        }
        self.tod_tick(a);
    }
    pub fn tod_fresh(&mut self, a: &mut App) {
        a.api::<Talk>("GET", self.tod_url(), Value::Null, |p, a, r| {
            let v = r.json();
            if !r.ok() || v.get("g").is_none() || !v["e"].is_null() {
                p.tod.fault = "game status unavailable; retry when connected";
                return;
            }
            p.tod.fault = "";
            p.tod_apply(a, v);
            p.recent(a);
        });
    }
    /// what was said lately, since every move leaves a line in the chat
    fn recent(&mut self, a: &mut App) {
        a.api::<Talk>("GET", format!("/api/messages?u={}", net::enc(&self.id)), Value::Null, |p, a, r| {
            let mut v = r.json()["r"].as_array().cloned().unwrap_or_default();
            let Some(d0) = v.first().and_then(|m| m["d"].as_f64()).filter(|_| r.ok()) else { return };
            p.msgs.retain(|m| s(m, "id").is_empty() || m["d"].as_f64().unwrap_or(0.0) < d0);
            p.msgs.append(&mut v);
            p.msgs.sort_by(|x, y| x["d"].as_f64().unwrap_or(0.0).total_cmp(&y["d"].as_f64().unwrap_or(0.0)));
            p.quotes(a);
        });
    }
    fn tod_post(&mut self, a: &mut App, act: Value) {
        const GONE: &str = "connection unavailable; retry the same action";
        let k = &mut self.tod;
        if k.busy {
            return;
        }
        (k.busy, k.fault, k.pending) = (true, "", act.clone());
        a.api::<Talk>("POST", self.tod_url(), act, |p, a, r| {
            let v = r.json();
            p.tod.busy = false;
            if r.code == 0 || r.code >= 500 || v.get("g").is_none() {
                p.tod.fault = GONE;
                return;
            }
            let act = std::mem::take(&mut p.tod.pending);
            let e = s(&v, "e").to_string();
            if r.ok() || v["g"].is_object() {
                p.tod_apply(a, v);
            }
            if !r.ok() {
                p.tod.fault = match &*e {
                    "e" => "this account can’t play adult games",
                    "s" | "p" => "the game moved on; showing the latest",
                    "l" => "too many moves; wait a moment",
                    _ => "that move didn’t go through",
                };
                return;
            }
            p.tod.reason = "";
            if matches!(s(&act, "k"), "a" | "h") {
                p.tod.clear();
            }
            p.recent(a);
        });
    }
    fn act_tod(&mut self, a: &mut App, k: &str, more: Value) {
        if !self.tod.loaded || self.tod.busy || !self.tod.pending.is_null() {
            return;
        }
        let mut v = json!({ "k": k, "i": self.tod.g["i"], "v": int(&self.tod.g["v"]), "j": net::uuid() });
        for (k, x) in more.as_object().into_iter().flatten() {
            v[k] = x.clone();
        }
        self.tod_post(a, v);
    }
    fn tod_colour(&mut self, a: &mut App, c: &str) {
        let x = self.tod.custom.trim();
        let more = if x.is_empty() { json!({ "c": c }) } else { json!({ "c": c, "x": x }) };
        self.act_tod(a, "c", more);
    }
    pub fn tod_send(&mut self, a: &mut App) {
        let k = &mut self.tod;
        if !k.can_type(&self.me) || k.uploading {
            return;
        }
        let (x, card) = (k.draft.trim().to_string(), k.step() == 'a');
        if x.is_empty() && (!card || k.image.is_empty()) {
            k.reason = "write something first";
            return;
        }
        let m = if k.image.is_empty() { Value::Null } else { k.image.clone().into() };
        let z = k.rewrites;
        if card { self.act_tod(a, "a", json!({ "x": x, "z": z, "m": m })) } else { self.act_tod(a, "h", json!({ "x": x })) }
    }
    pub fn tod_attach(&mut self, a: &mut App, name: String, ty: String, b: Vec<u8>) {
        if !self.tod.can_draw(&self.me) || self.tod.uploading {
            return;
        }
        if !ty.starts_with("image/") {
            self.tod.reason = "images only";
            return;
        }
        self.tod.uploading = true;
        let uid = a.uid();
        net::upload("/api/upload", net::Body::Files(vec![("file", name, ty, b)]), |_| {}, move |a, r| a.with::<Talk>(Some(uid), |p, _| {
            let v = r.filter(|r| r.ok()).map_or(Value::Null, |r| r.json());
            p.tod.uploading = false;
            if s(&v, "key").is_empty() { p.tod.reason = "image didn’t upload" } else { p.tod.image = s(&v, "key").into() }
        }));
    }
    pub fn tod_typed(&mut self, a: &mut App, v: &str) {
        let k = &mut self.tod;
        k.draft = v.into();
        let len = v.encode_utf16().count();
        let less = len < k.len;
        if less {
            k.burst += k.len - len;
            if k.burst >= 5 && !k.counted {
                k.counted = true;
                k.rewrites = (k.rewrites + 1).min(99);
            }
        } else {
            (k.burst, k.counted) = (0, false);
        }
        k.len = len;
        if !k.can_type(&self.me) {
            return;
        }
        self.tod_tell(if less { "d" } else { "t" });
        a.cancel(self.tod.idle);
        self.tod.idle = a.after_page::<Talk>(2500, |p, _| p.tod_tell("i"));
    }
    fn tod_tell(&mut self, tt: &'static str) {
        if self.tod.told != tt {
            self.tod.told = tt;
            net::ws_send(json!({ "type": "signal", "to": self.id, "ctx": "tod", "tt": tt }), false);
        }
    }
    /// the clock runs only while an open card is on the screen
    fn tod_tick(&mut self, a: &mut App) {
        let k = &mut self.tod;
        if k.ticking || !a.shown || k.step() != 'a' || (!k.on && !k.mine(&self.me)) {
            return;
        }
        let left = k.left();
        if left == 0.0 {
            let key = turn_key(&k.g);
            if k.can_type(&self.me) && !k.draft.trim().is_empty() && !k.uploading && k.auto != key {
                k.auto = key;
                self.tod_send(a);
            }
            return;
        }
        k.ticking = true;
        a.after_page::<Talk>((left % 1000.0) as u32 + 20, |p, a| {
            p.tod.ticking = false;
            p.tod_tick(a);
        });
    }
    pub fn tod_flip(&mut self, a: &mut App) {
        self.tod.on ^= true;
        java::hide_keys();
        self.tod_tick(a);
    }
    pub fn games_heard(&mut self, a: &mut App, m: &Value) {
        let ty = s(m, "type");
        if self.room {
            let ours = s(m, "group") == self.id && (ty == "seat" || (ty == "msg" && m["sg"].is_object()));
            if self.member() && (ours || ty == "ws_up") {
                self.seat_fresh(a);
            }
            return;
        }
        let both = || m["p"].as_array().is_some_and(|p| p.iter().any(|x| *x == self.me) && p.iter().any(|x| *x == self.id));
        if ty == "ws_up" || (ty == "t" && both()) {
            self.tod_fresh(a);
        } else if ty == "signal" && m["ctx"] == "tod" && s(m, "from") == self.id {
            self.tod.typing = s(m, "tt").into();
            a.cancel(self.tod.heard);
            self.tod.heard = a.after_page::<Talk>(4000, |p, _| p.tod.typing.clear());
        }
    }
    pub fn games_seen(&mut self, a: &mut App) {
        if self.id.is_empty() {
            return;
        }
        if !self.room { self.tod_fresh(a) } else if self.member() { self.seat_fresh(a) }
    }
    /// after a quiet hour, once a week at most
    pub fn quiet(&self) -> bool {
        let k = &self.tod;
        let Some(last) = self.msgs.last().and_then(|m| m["d"].as_f64()) else { return false };
        let said = |who: &str| self.msgs.iter().any(|m| s(m, "f") == who);
        !k.on && k.loaded && k.notice(&self.me).is_none() && !matches!(s(&k.g, "s"), "i" | "p" | "o")
            && now() - last > 3_600_000.0 && said(&self.me) && said(&self.id) && now() - self.hushed > 604_800_000.0
    }
    fn hush_file(&self) -> std::path::PathBuf {
        net::file(&format!("quiet-{}", self.id.replace(|c: char| !c.is_ascii_alphanumeric(), "")))
    }
    pub fn hushed_at(&mut self) {
        self.hushed = std::fs::read_to_string(self.hush_file()).ok().and_then(|x| x.parse().ok()).unwrap_or(0.0);
    }
    pub fn hush(&mut self) {
        self.hushed = now();
        let _ = std::fs::write(self.hush_file(), self.hushed.to_string());
    }
}

// ---- truth or dare: how it looks ----

impl Talk {
    fn dare_link(&self, a: &App) -> String {
        format!("{}/d/{}", net::ORIGIN, s(&a.user, "username"))
    }
    pub fn tod_panel(&self, a: &App) -> Node {
        let (k, n) = (&self.tod, &self.name);
        let g = &k.g;
        let me = k.me(&self.me);
        let off = k.busy || !k.pending.is_null() || !k.loaded;
        let book = &k.all["b"];
        let games = int(&book["n"]);
        let rules = || div("space-y-1 text-sm text-ink-soft", RULES.map(|r| t("", r)));
        let link = || {
            let l = self.dare_link(a);
            div("flex flex-col gap-2", [t("text-xs text-mute", "your dare link"), t("font-mono text-xs", l.clone()), b("mx-auto", "copy link", false, move |p, _| {
                java::up("copy", &[&l], &[]);
                p.tod.reason = "link copied";
            })])
        };
        let custom = || match me {
            Some(i) if games >= 3 => {
                let yes = k.all["x"][i] == true;
                super::parts::check(yes, format!("take custom cards from {n}"), "text-sm").tap(on(move |p: &mut Talk, a| p.act_tod(a, "o", json!({ "o": !yes })))).off(off)
            }
            _ => none(),
        };
        let score = || match me {
            Some(i) if games > 0 => t("text-xs text-mute", format!("game {} · you {}–{}", games + (g["s"] == "p") as i64, book["w"][i], book["w"][1 - i])),
            _ => none(),
        };
        let pair = |f: Do, h: Do| div("grid grid-cols-2 gap-3", [b("btn-amber min-h-16 text-lg", "🔵 real", off, f), b("btn-amber min-h-16 text-lg", "🔴 spicy", off, h)]);
        let ask = |p: &mut Talk, a: &mut App| p.act_tod(a, "i", Value::Null);
        const MID: &str = "m-auto flex w-full flex-col gap-6 text-center";
        let mut out = vec![];
        if !k.fault.is_empty() {
            out.push(div("flex items-center justify-between gap-3 rounded-xl border border-line p-3 text-sm", [
                t("min-w-0", k.fault),
                b("shrink-0", "retry", k.busy, |p, a| if p.tod.pending.is_null() { p.tod_fresh(a) } else { p.tod_post(a, p.tod.pending.clone()) }),
            ]));
        }
        out.push(if !k.loaded {
            t("m-auto text-sm text-ink-soft", "loading game…")
        } else if g.is_null() || g["s"] == "x" || (g["s"] == "f" && g["r"] == "e") {
            div(MID, [
                t("font-display text-5xl", "truth or dare"),
                rules(),
                if g["s"] == "x" { t("text-sm text-mute", if g["r"] == "d" { "they declined" } else { "dare withdrawn" }) } else { none() },
                if g["s"] == "f" { t("text-sm text-mute", "game ended · no winner") } else { none() },
                b("btn-amber mx-auto", format!("dare {n}"), off, ask),
                link(),
                custom(),
            ])
        } else if g["s"] == "i" {
            div(MID, if Some(int(&g["a"]) as usize) == me {
                vec![t("font-display text-3xl", format!("{n} hasn’t answered your dare yet.")), b("mx-auto", "withdraw", off, |p, a| p.act_tod(a, "w", Value::Null))]
            } else {
                vec![
                    t("font-display text-3xl", format!("{n} dared you.")),
                    rules(),
                    t("text-sm text-ink-soft", "you pick their first card:"),
                    pair(|p, a| p.act_tod(a, "j", json!({ "c": "b" })), |p, a| p.act_tod(a, "j", json!({ "c": "r" }))),
                    b("btn-ghost mx-auto", "decline", off, |p, a| p.act_tod(a, "d", Value::Null)),
                ]
            })
        } else if let Some(me) = me {
            let them = 1 - me;
            let head = if g["w"].is_null() { "draw".to_string() } else if int(&g["w"]) as usize == me { "you won".into() } else { format!("{n} won") };
            if g["s"] == "f" {
                let owed = if g["w"].is_null() { &Value::Null } else { &g["h"][1 - int(&g["w"]) as usize] };
                let past = |p: usize| g["g"][p].as_str().map_or(0, str::len);
                let line = tod::result_line(g, me, &self.dare_link(a).replace("https://", ""), &k.all["n"][me]);
                let l2 = line.clone();
                div(MID, [
                    div("flex flex-col gap-2", [t("font-display text-5xl", head), t("text-sm text-ink-soft", format!("{}–{} lives · round {}", g["l"][me], g["l"][them], past(0).max(past(1))))]),
                    if int(&owed["n"]) == FORFEIT {
                        div("flex flex-col gap-3 rounded-2xl border border-line bg-panel-solid p-5 text-left", [
                            t("eyebrow", "forfeit"), t("font-display text-xl leading-snug", s(&owed["q"], "x").to_string()),
                            t("whitespace-pre-wrap", if owed["k"] == "a" { s(owed, "x").to_string() } else { "forfeit skipped".into() }),
                        ])
                    } else { none() },
                    t("rounded-xl border border-line p-3 text-left font-mono text-xs", line),
                    b("mx-auto", "share", off, move |_, _| java::up("share", &["", &l2], &[])),
                    score(), custom(),
                    b("btn-amber mx-auto", "rematch", off, ask),
                    link(),
                ])
            } else {
                self.tod_table(me, &head, off, score(), custom())
            }
        } else { none() });
        if !k.reason.is_empty() {
            out.push(t("text-center text-xs text-mute", k.reason));
        }
        div("flex min-h-0 w-full flex-1 flex-col overflow-y-auto", [div("mx-auto flex min-h-full w-full max-w-md flex-col gap-6 px-4 py-6", out)]).key("tod")
    }
    /// the table while cards are still being played
    fn tod_table(&self, me: usize, head: &str, off: bool, score: Node, custom: Node) -> Node {
        let (k, n) = (&self.tod, &self.name);
        let (g, them) = (&k.g, 1 - me);
        let turn = int(&g["n"]);
        let round = tod::round(turn.min(TURNS));
        let forfeit = g["s"] == "o";
        let step = k.step();
        let mine = k.mine(&self.me);
        let c = dot(&g["c"]);
        let by = if g["x"].is_null() { String::new() } else { format!(" · written by {}", if int(&g["t"]) as usize == me { n } else { "you" }) };
        let skip = self.skip_name();
        let days = tod::streak_days(&k.all["k"], now() + k.off);
        let row = |p: usize| {
            let l = int(&g["l"][p]);
            div("flex items-center gap-3", [
                div("flex w-32 shrink-0 flex-col", [t("truncate text-sm text-ink-soft", if p == me { "you".into() } else { n.clone() }), t("text-[11px] leading-tight text-mute", tod::nerve_line(&k.all["n"][p]))]),
                div("flex min-w-0 flex-1 gap-1 text-sm leading-none", (0..9).map(|i| t("", if i < l { "●" } else { "○" })).collect::<Vec<_>>()),
                t("font-display text-3xl tabular-nums", l.to_string()),
            ])
        };
        let mut main = vec![];
        if mine && emoji(&g["h"][me]["e"]) != "" {
            main.push(soft(format!("{n} reacted {}", emoji(&g["h"][me]["e"]))));
        }
        const CARD: &str = "rounded-2xl border border-line bg-panel-solid p-5";
        let pic = |m: &Value, who: Option<&str>, cls: &'static str| match m.as_str() {
            Some(m) => img(cls, format!("/media/{m}{}", who.map_or(String::new(), |u| format!("?u={}", net::enc(u))))),
            None => none(),
        };
        match (step, mine) {
            ('c', true) => {
                main.push(t("text-center font-display text-4xl", format!("pick {n}’s {}", if forfeit { "forfeit" } else { "card" })));
                let games = int(&k.all["b"]["n"]);
                if games >= 3 && !forfeit && k.all["x"][them] == true {
                    main.push(if k.writing {
                        field("rounded-xl border border-line bg-panel-solid p-3 text-sm", Field { key: "tod-card".into(), value: k.custom.clone(), hint: "write their card. they can skip it free.".into(), max: 200, rows: 3, lines: true, ..Default::default() })
                    } else {
                        t("mx-auto text-sm text-ink-soft underline underline-offset-4", "write it yourself").tap(on(|p: &mut Talk, _| p.tod.writing = true))
                    });
                } else if !forfeit && games < 3 {
                    main.push(t("text-center text-xs text-mute", "custom cards unlock after 3 games together."));
                }
                main.push(div("grid grid-cols-2 gap-3", [
                    b("btn-amber min-h-16 text-lg", "🔵 real", off, |p, a| p.tod_colour(a, "b")),
                    b("btn-amber min-h-16 text-lg", "🔴 spicy", off, |p, a| p.tod_colour(a, "r")),
                ]));
                if !forfeit {
                    main.push(soft("whatever you pick, skipping costs them a life."));
                }
            }
            ('c', _) => main.push(mid(format!("{n} is picking your {}…", if forfeit { "forfeit" } else { "card" }))),
            ('h', true) => {
                let h = &g["h"][me];
                main.extend([
                    soft(format!("{n} asked why.")),
                    div(format!("flex flex-col gap-3 {CARD}"), [t("text-sm text-mute", format!("“{}”", s(&h["q"], "x"))), t("whitespace-pre-wrap", format!("“{}”", s(h, "x")))]),
                    soft("answer below, or pass."),
                    b("mx-auto", "pass", off, |p, a| p.act_tod(a, "h", json!({ "x": "" }))),
                ]);
            }
            ('h', _) => main.push(mid(format!("{n} is answering why…"))),
            ('r', true) => {
                let h = &g["h"][them];
                let truth = h["q"]["k"] == "t";
                let z = int(&h["z"]);
                let react = |e: i64| b("min-h-14 min-w-0 text-xl", emoji(&e.into()), off, move |p, a| p.act_tod(a, "r", json!({ "r": 1, "e": e })));
                let dodges = int(&g["y"][me]);
                main.extend([
                    t("eyebrow text-center", format!("{} {} · round {}", dot(&h["c"]), if truth { "truth" } else { "dare" }, tod::round(int(&h["n"])))),
                    t("px-2 text-center font-display text-2xl leading-snug", s(&h["q"], "x").to_string()),
                    div(CARD, [t("text-lg whitespace-pre-wrap", s(h, "x").to_string()), pic(&h["m"], Some(&self.id), "mx-auto w-full h-80 rounded-xl")]),
                    rich("text-center text-xs text-mute", [
                        run("", format!("answered in {}s · {}", (int(&h["d"]) as f64 / 1000.0).round(), if z > 0 { format!("rewrote {z}×") } else { "no rewrites".into() })),
                        run("text-danger", if int(&h["b"]) == 1 { " · broke the rule · −1 life" } else { "" }),
                    ]),
                    div("flex flex-col gap-2", [
                        div("grid grid-cols-4 gap-2", [react(1), react(2), react(3), b("btn-amber min-h-14 min-w-0", "ok", off, |p, a| p.act_tod(a, "r", json!({ "r": 1 })))]),
                        div("flex gap-2", [
                            if truth && turn <= TURNS { b("min-w-0 flex-1", "why?", off, |p, a| p.act_tod(a, "r", json!({ "r": 2 }))) } else { none() },
                            if dodges > 0 { b("min-w-0 flex-1", format!("dodge · −1 life for {n} ({dodges} left)"), off, |p, _| p.tod.sheet = 3) } else { none() },
                        ]),
                    ]),
                ]);
            }
            ('r', _) => {
                let h = &g["h"][me];
                main.extend([mid(format!("{n} is reading your answer…")), div(CARD, [t("whitespace-pre-wrap", s(h, "x").to_string()), pic(&h["m"], Some(&self.id), "mx-auto w-full h-60 rounded-xl")])]);
            }
            ('k', true) => {
                let m = ((g["e"].as_f64().unwrap_or(0.0) - now() - k.off).max(0.0) / 60_000.0) as i64;
                main.extend([
                    div("flex flex-col items-center gap-3 rounded-3xl border border-line bg-panel-solid px-6 py-12 text-center", [
                        t("text-7xl leading-none", c), t("eyebrow", format!("sealed{by}")), t("text-sm text-ink-soft", format!("round {round} · picked by {n}")),
                    ]),
                    mid("truth or dare?"),
                    if forfeit { b("btn-amber min-h-16 text-lg", "open your forfeit", off, |p, a| p.act_tod(a, "k", json!({ "d": "d" }))) } else {
                        div("grid grid-cols-2 gap-3", [
                            b("min-h-16 text-lg", "truth", off, |p, a| p.act_tod(a, "k", json!({ "d": "t" }))),
                            b("btn-amber min-h-16 text-lg", "dare", off, |p, a| p.act_tod(a, "k", json!({ "d": "d" }))),
                        ])
                    },
                    t("text-center text-xs text-mute", format!("burns in {}h {}m", m / 60, m % 60)),
                    b("btn-ghost mx-auto", skip, off, |p, _| p.tod.sheet = 2),
                ]);
            }
            ('k', _) => main.push(mid(format!("{n}’s {c} card is sealed. waiting for them to open it."))),
            ('a', _) => {
                let held: Vec<&str> = [g["u"][int(&g["t"]) as usize].as_str(), g["q"]["r"].as_str().filter(|_| g["q"]["y"] == "c")].into_iter().flatten().collect();
                let left = k.left();
                main.extend([
                    t("eyebrow text-center", format!("{c} {} · round {round}{by}", if g["q"]["k"] == "t" { "truth" } else { "dare" })),
                    t("px-2 text-center font-display text-3xl leading-snug", s(&g["q"], "x").to_string()),
                ]);
                main.extend(held.iter().map(|r| soft(format!("rule: {}", tod::rule(r)))));
                if mine && !k.draft.trim().is_empty() && held.iter().any(|r| !tod::keeps(r, &k.draft)) {
                    main.push(t("text-center text-sm text-danger", "breaks the rule"));
                }
                let sec = (left / 1000.0).ceil() as usize;
                main.push(div("relative mx-auto h-24 w-24", [
                    ring(90, 96.0, "absolute inset-0 stroke-[0.96] text-line"),
                    if sec > 0 { ring(sec, 96.0, if left < 10_000.0 { "absolute inset-0 stroke-[0.96] text-danger" } else { "absolute inset-0 stroke-[0.96] text-accent" }) } else { none() },
                    div("absolute inset-0 flex items-center justify-center", [t("font-display text-3xl tabular-nums", sec.to_string())]),
                ]));
                if mine {
                    main.extend([soft("type below. send is final."), b("btn-ghost mx-auto", skip, off, |p, _| p.tod.sheet = 2)]);
                } else {
                    main.push(soft(format!("{n} is {}…", match &*k.typing { "t" => "typing", "d" => "deleting", _ => "thinking" })));
                }
            }
            _ => main.push(soft(format!("waiting for {n}…"))),
        }
        div("flex flex-col gap-6", [
            div("flex flex-col gap-4 border-b border-line pb-5", [
                if forfeit { t("eyebrow text-center", format!("forfeit · {head}")) } else { none() },
                div("flex flex-wrap justify-between gap-x-4 gap-y-1 text-xs text-mute", [if days > 0 { t("", format!("🔥 {days}")) } else { none() }, score]),
                row(me), row(them),
                t("text-xs text-mute", format!("dodges {}", g["y"][me])),
                div("flex flex-col gap-2", [
                    t("text-xs text-mute", format!("round {round} of 9 · {}", tod::heat(round))),
                    div("flex gap-1", (1..=9).map(|i| div(if i <= round { "h-1.5 flex-1 rounded-full bg-accent" } else { "h-1.5 flex-1 rounded-full bg-line" }, [])).collect::<Vec<_>>()),
                ]),
            ]),
            div("flex flex-col gap-6", main),
            if forfeit { none() } else { div("flex flex-col items-center gap-3 border-t border-line pt-4", [custom, b("btn-ghost", "end game", off, |p, _| p.tod.sheet = 1)]) },
        ])
    }
    fn skip_name(&self) -> &'static str {
        let g = &self.tod.g;
        if g["s"] == "o" { "skip forfeit" } else if !g["x"].is_null() { "skip · free" } else { "skip · you lose a life" }
    }
    pub fn games_back(&mut self) -> bool {
        std::mem::take(&mut self.tod.sheet) != 0 || std::mem::take(&mut self.ttt.open) || std::mem::take(&mut self.games) || std::mem::take(&mut self.tod.on)
    }
    pub fn games_over(&self) -> Vec<Node> {
        let k = &self.tod;
        let yes = |title: &'static str, line: String, go: &'static str, keep: &'static str, f: Do| modal(title, false, on(|p: &mut Talk, _| p.tod.sheet = 0), vec![
            t("mb-4 text-sm text-ink-soft", line),
            div("flex gap-2", [b("btn-amber", go, false, move |p, a| {
                p.tod.sheet = 0;
                f(p, a);
            }), b("", keep, false, |p, _| p.tod.sheet = 0)]),
        ]);
        match k.sheet {
            1 => return yes("end this game?", "no winner. no forfeit.".into(), "end game", "keep playing", |p, a| p.act_tod(a, "e", Value::Null)),
            2 => return yes("skip this card?", format!("{}. no answer is sent.", self.skip_name()), "skip", "keep it", |p, a| p.act_tod(a, "s", Value::Null)),
            3 => return yes("call dodge?", format!("they lose a life. you have {} dodges left.", k.me(&self.me).map_or(0, |m| int(&k.g["y"][m]))), "dodge", "keep it", |p, a| p.act_tod(a, "r", json!({ "r": 3 }))),
            _ => {}
        }
        if self.ttt.open {
            return modal("tic-tac-toe", false, on(|p: &mut Talk, _| p.ttt.open = false), vec![self.ttt_box()]);
        }
        if !self.games {
            return vec![];
        }
        let one = |name: &'static str, line: &'static str, f: Do| div("card", [t("font-display text-[16px]", name), t("text-[12.5px] text-ink-soft", line)]).tap(on(move |p: &mut Talk, a| {
            p.games = false;
            f(p, a);
        }));
        modal("games", false, on(|p: &mut Talk, _| p.games = false), vec![div("flex flex-col gap-2", [
            one("truth or dare", "nine rounds from warm to wild, with lives, dares and rules.", |p, a| if !p.tod.on { p.tod_flip(a) }),
            one("never have i ever", "tap i have or never. find out where you overlap.", |p, a| p.deal(a, "n")),
            one("closer", "questions that go a little deeper every few cards.", |p, a| p.deal(a, "q")),
            one("tic-tac-toe", "take turns. get three in a row.", |p, a| {
                p.ttt = Ttt { open: true, ..Default::default() };
                p.ttt_poll(a);
            }),
        ])])
    }

    // ---- card games ----

    fn deal(&mut self, a: &mut App, g: &str) {
        let n = self.msgs.iter().filter(|m| m["gc"]["g"] == g).map(|m| int(&m["gc"]["n"]) + 1).max().unwrap_or(0);
        a.api::<Talk>("POST", format!("/api/games/{}", self.id), json!({ "g": g, "n": n }), |p, a, r| {
            let m = &r.json()["m"];
            if r.ok() && m["dup"] != true {
                let row = json!({ "id": m["id"], "f": p.me, "x": m["x"], "gc": m["gc"], "d": m["ts"] });
                p.add(a, row);
            }
        });
    }
    pub fn card_row(&self, m: &Value) -> Node {
        let (g, id) = (s(&m["gc"], "g"), s(m, "id"));
        let said: Vec<&Value> = self.msgs.iter().filter(|x| s(x, "rp") == id && !x["dx"].is_number()).collect();
        let done = said.iter().any(|x| s(x, "f") == self.me);
        let last = self.msgs.iter().filter(|x| x["gc"]["g"] == g).max_by_key(|x| int(&x["gc"]["n"])).is_some_and(|x| s(x, "id") == id);
        let say = |x: &'static str| {
            let card = m.clone();
            b("", x, false, move |p, a| {
                // what was being typed stays in the box
                let kept = std::mem::replace(&mut p.text, x.into());
                p.replying = card.clone();
                p.send(a);
                p.text = kept;
            })
        };
        let (card, g2) = (m.clone(), g.to_string());
        div("card my-2 flex w-full max-w-[420px] flex-col gap-2.5 self-center text-center", [
            t("eyebrow", if g == "n" { "never have i ever" } else { "closer" }),
            t("font-display text-[17px] leading-[1.4] text-ink", s(m, "x").to_string()),
            if said.is_empty() { none() } else {
                div("flex flex-col gap-0.5 text-[12.5px] text-ink-soft", said.iter().map(|x| rich("", [run("text-mute", format!("{}:", if s(x, "f") == self.me { "you" } else { &self.name })), run("", format!(" {}", s(x, "x")))])).collect::<Vec<_>>())
            },
            div("flex flex-wrap justify-center gap-2", [
                if g == "n" && !done { say("i have") } else { none() },
                if g == "n" && !done { say("never") } else { none() },
                if g != "n" && !done { b("", "answer", false, move |p, _| {
                    p.replying = card.clone();
                    java::focus("say", -1);
                }) } else { none() },
                if last { b("btn-ghost text-mute", "next card", false, move |p, a| p.deal(a, &g2)) } else { none() },
            ]),
        ])
    }

    // ---- tic-tac-toe ----

    fn ttt_poll(&mut self, a: &mut App) {
        if !self.ttt.open {
            return;
        }
        if a.shown && !self.ttt.busy {
            a.api::<Talk>("GET", format!("/api/ttt/{}", self.id), Value::Null, |p, _, r| {
                let v = r.json();
                p.ttt.loaded = true;
                if r.ok() && !v.is_null() {
                    // an answer that left before my own move must not undo it
                    if !p.ttt.busy && (v["g"]["i"] != p.ttt.g["i"] || int(&v["g"]["v"]) >= int(&p.ttt.g["v"])) {
                        p.ttt.g = v["g"].clone();
                    }
                    p.ttt.err = "";
                } else {
                    p.ttt.err = "could not load the game. try again.";
                }
            });
        }
        a.after_page::<Talk>(2500, |p, a| p.ttt_poll(a));
    }
    fn ttt_act(&mut self, a: &mut App, k: &'static str, cell: Option<usize>) {
        let q = &mut self.ttt;
        if q.busy {
            return;
        }
        (q.busy, q.err) = (true, "");
        let mut v = json!({ "k": k });
        if k != "s" {
            (v["i"], v["v"]) = (q.g["i"].clone(), q.g["v"].clone());
        }
        if let Some(c) = cell {
            v["c"] = c.into();
        }
        a.api::<Talk>("POST", format!("/api/ttt/{}", self.id), v, move |p, a, r| {
            let v = r.json();
            p.ttt.busy = false;
            if v["g"].is_object() {
                p.ttt.g = v["g"].clone();
            }
            if r.ok() && v["e"].is_null() {
                if k == "s" || k == "r" {
                    a.api_any("POST", "/api/send", json!({ "to": p.id, "text": "i invited you to play tic-tac-toe. open games in our chat to join." }), |_, _| {});
                }
                return;
            }
            p.ttt.err = match r.code {
                0 => "you are offline. try again when you reconnect.",
                409 => "the board changed. it is up to date now.",
                _ => "that move could not be saved. try again.",
            };
        });
    }
    fn ttt_box(&self) -> Node {
        let (q, n) = (&self.ttt, &self.name);
        let g = &q.g;
        let me = (g["p"][0] != *self.me) as i64;
        let mark = if int(&g["x"]) == me { "x" } else { "o" };
        let st = s(g, "s");
        let mine = st == "p" && int(&g["t"]) == me;
        let line = if !q.loaded { "checking the game…".into() }
            else if !q.err.is_empty() { q.err.to_string() }
            else if g.is_null() { format!("invite {n} to a quick game of x and o.") }
            else if st == "i" && mark == "x" { format!("you are x. waiting for {n} to join.") }
            else if st == "i" { format!("{n} invited you. join to play as {mark}.") }
            else if mine && !q.busy { format!("your turn · you are {mark}") }
            else if st == "p" { format!("{n}'s turn · you are {mark}") }
            else if g["w"] == 2 { "it is a draw.".into() }
            else if g["w"] == me { "you win.".into() } else { format!("{n} wins.") };
        let pic = if !q.loaded { icon("loader-circle", 15.0, "shrink-0 text-mute") } else if !q.err.is_empty() { icon("circle-alert", 15.0, "shrink-0 text-danger") } else if st == "f" { icon("circle-check", 15.0, "shrink-0 text-accent") } else { icon("circle-dot", 15.0, "shrink-0 text-ink-soft") };
        let go = |name: &'static str, wait: &'static str, k: &'static str| b("btn-amber min-h-11", if q.busy { wait } else { name }, q.busy, move |p, a| p.ttt_act(a, k, None));
        div("flex flex-col items-center gap-4 py-2 text-center", [
            div("flex items-center justify-center gap-2 text-[13px] leading-relaxed text-ink-soft", [pic, t("", line)]),
            if st == "p" || st == "f" {
                div("grid w-64 grid-cols-3 gap-2", (0..9).map(|i| {
                    let c = int(&g["b"][i]);
                    let name = ["", "x", "o"][c.clamp(0, 2) as usize];
                    div(if c == 1 { "flex aspect-square items-center justify-center rounded-xl border border-line-2 bg-panel text-[32px] font-medium uppercase text-accent" } else { "flex aspect-square items-center justify-center rounded-xl border border-line-2 bg-panel text-[32px] font-medium uppercase text-ink" }, [t("", name)])
                        .label(format!("row {}, column {}, {}", i / 3 + 1, i % 3 + 1, if name.is_empty() { "empty" } else { name }))
                        .tap(on(move |p: &mut Talk, a| p.ttt_act(a, "m", Some(i)))).off(!mine || q.busy || c != 0)
                }).collect::<Vec<_>>())
            } else { none() },
            if q.loaded && q.err.is_empty() && g.is_null() { go("invite to play", "starting…", "s") }
            else if st == "i" && mark == "o" { go("join game", "joining…", "j") }
            else if st == "f" { go("play again", "starting…", "r") }
            else { none() },
        ])
    }

    // ---- the seat ----

    fn seat_apply(&mut self, a: &mut App, v: &Value) {
        let k = &mut self.seat;
        if v.is_object() && (k.v.is_null() || int(&v["v"]) >= int(&k.v["v"])) {
            k.off = v["e"].as_f64().unwrap_or(0.0) - now();
            k.v = v.clone();
            self.seat_tick(a);
        }
    }
    fn seat_fresh(&mut self, a: &mut App) {
        a.api::<Talk>("GET", format!("/api/seat/{}", self.id), Value::Null, |p, a, r| {
            let v = r.json();
            if r.ok() && v["v"].is_object() {
                p.seat.fault = "";
                p.seat_apply(a, &v["v"]);
            } else {
                p.seat.fault = "game status unavailable; retry when connected";
            }
        });
    }
    fn seat_send(&mut self, a: &mut App, mut m: Value) {
        let k = &mut self.seat;
        if k.busy || k.v.is_null() {
            return;
        }
        (k.busy, k.fault) = (true, "");
        m["v"] = k.v["v"].clone();
        a.api::<Talk>("POST", format!("/api/seat/{}", self.id), m, |p, a, r| {
            p.seat.busy = false;
            p.seat_apply(a, &r.json()["v"]);
            match r.code {
                200..=299 => p.seat.draft.clear(),
                0 => p.seat.fault = "connection unavailable",
                409 => p.seat.fault = "the game moved on",
                _ => p.seat.fault = "that move didn’t go through",
            }
        });
    }
    /// milliseconds left to choose or to answer
    fn seat_left(&self) -> f64 {
        let t = &self.seat.v["s"];
        let (o, a) = (t["o"].as_f64().unwrap_or(0.0), t["a"].as_f64().unwrap_or(0.0));
        (if a > 0.0 { a + 90_000.0 } else { o + 120_000.0 }) - now() - self.seat.off
    }
    fn seat_tick(&mut self, a: &mut App) {
        if self.seat.ticking || !a.shown || !self.seat.v["s"].is_object() {
            return;
        }
        let left = self.seat_left();
        // the server settles a seat whose time ran out when someone next asks
        let grace = if self.seat.v["s"]["a"].as_f64().unwrap_or(0.0) > 0.0 { 5000.0 } else { 0.0 };
        if left + grace <= 0.0 && now() - self.seat.asked > 5000.0 {
            self.seat.asked = now();
            self.seat_fresh(a);
        }
        self.seat.ticking = true;
        let wait = if left > 0.0 { left % 1000.0 + 20.0 } else { 1000.0 };
        a.after_page::<Talk>(wait as u32, |p, a| {
            p.seat.ticking = false;
            p.seat_tick(a);
        });
    }
    pub fn seat_answer(&mut self, a: &mut App) {
        let x = self.seat.draft.trim().to_string();
        if !x.is_empty() {
            self.seat_send(a, json!({ "k": "a", "x": x }));
        }
    }
    pub fn my_turn(&self) -> bool {
        self.seat.v["s"]["t"] == *self.me
    }
    pub fn seat_bar(&self) -> Node {
        let k = &self.seat;
        let (seat, off) = (&k.v["s"], k.busy || k.v.is_null());
        let circle: Vec<&str> = k.v["c"].as_array().into_iter().flatten().filter_map(|x| x[0].as_str()).collect();
        let n = circle.len();
        let name = |u: &str| self.names.get(u).cloned().unwrap_or("someone".into());
        let clock = (self.seat_left().max(0.0) / 1000.0).ceil();
        let c = dot(&seat["c"]);
        let q = s(&seat["q"], "x");
        let pass = || b("btn-ghost", "pass", off, |p, a| p.seat_send(a, json!({ "k": "s" })));
        const ROW: &str = "flex flex-wrap items-center gap-x-3 gap-y-2";
        const TEXT: &str = "font-display text-[15px] text-ink";
        let body = if k.v.is_null() {
            t("text-mute", "loading the seat…")
        } else if !circle.contains(&&*self.me) {
            div(ROW, [t(TEXT, format!("truth or dare · {n} in")), b("btn-amber", "i’m in", off, |p, a| p.seat_send(a, json!({ "k": "j" })))])
        } else if seat.is_null() {
            div(ROW, [
                if n < 3 { t("", "need 3 in the circle") } else { b("btn-amber", "deal", off, |p, a| p.seat_send(a, json!({ "k": "d", "c": "b" }))) },
                b("btn-ghost", "i’m out", off, |p, a| p.seat_send(a, json!({ "k": "l" }))),
            ])
        } else if s(seat, "t") != self.me {
            div(ROW, [
                t("", format!("{c} {} is in the seat · {clock}s", name(s(seat, "t")))),
                if seat["k"] == "p" { t("", "took paranoia") } else if !q.is_empty() { t(TEXT, q.to_string()) } else { none() },
            ])
        } else if int(&seat["a"]) == 0 {
            let take = |cls: &str, x: &'static str| b(cls, x, off, move |p, a| p.seat_send(a, json!({ "k": "k", "o": x[..1] })));
            div(ROW, [t("", format!("{c} you’re in the seat · {clock}s")), take("btn-amber", "truth"), take("btn-amber", "dare"), take("", "paranoia"), pass()])
        } else if seat["k"] == "p" {
            let mut v = vec![t("", format!("name someone · {clock}s"))];
            v.extend(circle.iter().filter(|u| **u != self.me).map(|u| {
                let id = u.to_string();
                b("", name(u), off, move |p, a| p.seat_send(a, json!({ "k": "n", "m": id })))
            }));
            v.push(pass());
            div("flex flex-col gap-2", [t(TEXT, format!("🤫 only you see this: {q}")), div("flex flex-wrap items-center gap-2", v)])
        } else {
            div("flex flex-col gap-2", [
                t(TEXT, format!("{c} {q}")),
                div("flex flex-wrap items-center gap-2", [
                    t("", format!("{clock}s")),
                    field("min-w-0 flex-1 rounded-xl border border-line bg-panel-solid p-2 text-sm", Field { key: "seat".into(), value: k.draft.clone(), hint: "your answer".into(), max: ANSWER_MAX, rows: 2, lines: true, ..Default::default() }),
                    b("btn-amber", "send", off || k.draft.trim().is_empty(), |p, a| p.seat_answer(a)),
                    pass(),
                ]),
            ])
        };
        div("flex shrink-0 flex-col gap-2 border-b border-line py-2.5 text-[13px] text-ink-soft", [
            body,
            if k.fault.is_empty() { none() } else { div("flex flex-wrap items-center gap-2 text-danger", [t("", k.fault), b("btn-ghost", "retry", k.busy, |p, a| p.seat_fresh(a))]) },
        ])
    }
}

/// the small print above a message that came out of a game: src/lib/components/MessageRow.svelte
pub fn small_print(m: &Value, me: &str) -> Node {
    let (g, z) = (&m["gd"], &m["sg"]);
    let kind = |k: &Value| match k.as_str() { Some("t") => "truth", Some("d") => "dare", _ => "paranoia" };
    let mut card = "";
    let line = if g.is_object() {
        let (c, n) = (dot(&g["c"]), int(&g["n"]));
        let what = if g["q"]["k"] == "t" { "truth" } else { "dare" };
        let by = if int(&g["u"]) == 1 { if s(m, "t") == me { " · written by you" } else { " · written by them" } } else { "" };
        match s(g, "k") {
            "a" => {
                card = s(&g["q"], "x");
                format!("{c} {what} · {}{by}", if n == FORFEIT { "forfeit".into() } else { format!("round {}", tod::round(n)) })
            }
            k @ ("s" | "t" | "x") => {
                card = s(&g["q"], "x");
                let cost = if n == FORFEIT || c.is_empty() || int(&g["u"]) == 1 { "" } else { " · −1 life" };
                format!("{}{}{}{cost}{by}", match k { "s" => "skipped", "t" => "out of time", _ => "expired unopened" }, if c.is_empty() { String::new() } else { format!(" {c}") }, if card.is_empty() { String::new() } else { format!(" {what}") })
            }
            "y" => "why?".into(),
            "o" => "dodge · −1 life".into(),
            "h" => {
                if s(m, "x").is_empty() {
                    card = "passed on why";
                }
                "why".into()
            }
            "e" => emoji(&g["e"]).into(),
            _ => {
                let i = s(m, "c").split('|').position(|x| x == me).unwrap_or(0);
                let end = if g["r"] == "e" { "game ended" } else if g["w"].is_null() { "draw" } else if s(g, "w") == me { "you won" } else { "they won" };
                let lives = if g["l"].is_array() { format!(" · {}–{} lives", g["l"][i], g["l"][1 - i.min(1)]) } else { String::new() };
                format!("truth or dare · {end}{lives}")
            }
        }
    } else if z.is_object() {
        match s(z, "k") {
            "d" => "🎲 truth or dare".into(),
            "k" | "a" => {
                card = s(&z["q"], "x");
                format!("{} {}", dot(&z["c"]), kind(if z["o"].is_null() { &z["q"]["k"] } else { &z["o"] }))
            }
            "n" => {
                card = z["q"]["x"].as_str().unwrap_or("the question stays buried");
                format!("🤫 paranoia · {}", if z["f"] == "h" { "heads" } else { "tails" })
            }
            "s" => "passed".into(),
            "o" => "out of time".into(),
            _ => "wasn't around".into(),
        }
    } else {
        return none();
    };
    div("mb-2 text-[11px] opacity-70", [t("", line), if card.is_empty() { none() } else { t(if s(g, "k") == "h" { "mt-0.5 italic" } else { "mt-0.5 whitespace-pre-wrap" }, card.to_string()) }])
}
/// "answered in 12s · no rewrites", under an answer
pub fn timing(m: &Value) -> Node {
    let g = &m["gd"];
    if g["k"] != "a" {
        return none();
    }
    let z = int(&g["z"]);
    t("mt-1 text-[10.5px] opacity-70", format!("answered in {}s · {}{}", (int(&g["d"]) as f64 / 1000.0).round(), if z > 0 { format!("rewrote {z}×") } else { "no rewrites".into() }, if int(&g["b"]) == 1 { " · broke the rule · −1 life" } else { "" }))
}
