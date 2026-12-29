//! The board (src/routes/board) and one thread of it (src/routes/p/[id])
use super::*;
use crate::app::on;
use std::collections::{HashMap, HashSet};

const LONG: usize = 1000;
const FAST: &str = "too fast — wait a moment";
const FAIL: &str = "could not post, try again";
fn left(x: &str, err: &str) -> Node {
    t(if err.is_empty() { "text-[11px] text-mute" } else { "text-[11px] text-danger" }, if err.is_empty() { (LONG as i64 - x.encode_utf16().count() as i64).to_string() } else { err.into() })
}
fn replies(p: &Value) -> String {
    let n = p["rc"].as_i64().unwrap_or(0);
    format!("{n} {}", if n == 1 { "reply" } else { "replies" })
}
/// the writer's name, when they signed it
fn by(p: &Value) -> &str {
    if p["an"] == true || p["an"] == 1 { "" } else { s(p, "u") }
}

#[derive(Default)]
pub struct Board {
    d: Value,
    x: String,
    signed: bool,
    q: String,
    found: Option<Vec<Value>>,
    note: &'static str,
    timer: u32,
    busy: bool,
    err: &'static str,
}
impl Board {
    fn find(&mut self, a: &mut App, q: String) {
        self.note = "";
        a.api::<Board>("GET", format!("/api/posts/search?{q}"), Value::Null, |p, _, r| {
            p.note = match r.code { 409 => "no_profile", _ if !r.ok() => "down", _ => "" };
            p.found = Some(if r.ok() { r.json()["posts"].as_array().cloned().unwrap_or_default() } else { vec![] });
        });
    }
    fn post(&mut self, a: &mut App) {
        (self.busy, self.err) = (true, "");
        a.api::<Board>("POST", "/api/posts", json!({ "x": self.x, "anon": !self.signed }), |p, a, r| {
            p.busy = false;
            if r.ok() {
                p.x.clear();
                a.reload();
            } else {
                p.err = if r.code == 429 { FAST } else { FAIL };
            }
        });
    }
}
impl Page for Board {
    fn data(&mut self, _: &mut App, d: Value) {
        self.d = d;
    }
    fn typed(&mut self, a: &mut App, k: &str, v: &str) {
        if k == "post" {
            self.x = v.into();
            return;
        }
        self.q = v.into();
        a.cancel(self.timer);
        if v.trim().is_empty() {
            self.found = None;
        } else {
            self.timer = a.after_page::<Board>(540, |p, a| {
                let q = format!("q={}", net::enc(p.q.trim()));
                p.find(a, q);
            });
        }
    }
    fn view(&self, a: &App) -> Node {
        let none_yet = vec![];
        let shown = self.found.as_ref().or(self.d["posts"].as_array()).unwrap_or(&none_yet);
        let me = s(&a.user, "username");
        let empty = |n: Node| div("mt-10 text-center text-[13px] text-mute", [n]);
        let mut list = vec![];
        for p in shown {
            let (id, u) = (s(p, "id"), by(p));
            list.push(div("card", [
                t("whitespace-pre-wrap text-[14.5px] leading-relaxed text-ink", s(p, "x").to_string()),
                div("mt-1.5 flex items-center gap-2 text-[11px] text-mute", [
                    if u.is_empty() { none() } else { t("text-ink", format!("@{u}")) },
                    t("", format!("· {}", ago(p["d"].as_f64().unwrap_or(0.0)))),
                    t(if p["rc"].as_i64().unwrap_or(0) > 0 { "text-accent" } else { "" }, replies(p)),
                ]),
            ]).go(format!("/p/{id}")));
            if !u.is_empty() && s(p, "au") != a.me() {
                list.push(t("mt-1 pl-4 text-[11px] text-mute", format!("message @{u}")).go(format!("/@chat/{u}?q={id}")));
            }
        }
        div("mx-auto w-full max-w-[640px]", [
            div("card", [
                field("field text-[15px] leading-relaxed", Field { key: "post".into(), rows: 3, value: self.x.clone(), hint: "say what’s on your mind…".into(), max: LONG as i32, lines: true, ..Default::default() }),
                div("mt-[13.6px] flex items-center justify-between", [
                    t(if self.signed { "text-[12px] text-ink" } else { "text-[12px] text-mute" }, if self.signed { format!("post as @{}", if me.is_empty() { "you" } else { me }) } else { "anonymous".into() }).tap(on(|p: &mut Board, _| p.signed = !p.signed)),
                    div("flex items-center gap-2", [
                        left(&self.x, self.err),
                        t("btn btn-amber disabled:opacity-50", if self.busy { "posting…" } else { "post" }).tap(on(|p: &mut Board, a| p.post(a))).off(self.busy || self.x.trim().is_empty()),
                    ]),
                ]),
            ]),
            div("mt-4 flex items-center gap-2", [
                field("field min-w-0 flex-1", Field { key: "q".into(), value: self.q.clone(), hint: "search posts: moved cities, can’t sleep, good day…".into(), kind: 4, ..Default::default() }),
                t("btn shrink-0", "posts like me").tap(on(|p: &mut Board, a| p.find(a, "me=1".into()))),
            ]),
            if self.found.is_some() {
                t("mt-2 w-fit text-[12px] text-mute", "back to latest").tap(on(|p: &mut Board, a| {
                    a.cancel(p.timer);
                    (p.q, p.found, p.note) = (String::new(), None, "");
                }))
            } else { none() },
            match self.note {
                "no_profile" => empty(rich("", [run("text-accent", "tell red a bit about yourself first").go("/"), run("", " so it can find posts like yours.")])),
                "down" => empty(t("", "search is busy right now — try again in a minute.")),
                _ if shown.is_empty() => empty(t("", if self.found.is_some() { "nothing like that yet — want to post it?" } else { "nothing here yet — be the first to post." })),
                _ => none(),
            },
            div("mt-3 space-y-2", list),
            match self.d["next"].as_f64() {
                Some(n) if self.found.is_none() => t("btn mt-3 w-full", "older").go(format!("/board?c={n}")),
                _ => none(),
            },
        ])
    }
}

#[derive(Default)]
pub struct Thread {
    d: Value,
    /// what is being written under each post; the first post's own box is ""
    x: HashMap<String, String>,
    busy: Option<String>,
    err: &'static str,
    flagged: HashSet<String>,
}
impl Thread {
    fn reply(&mut self, a: &mut App, under: &str, secret: bool) {
        let x = self.x.get(under).cloned().unwrap_or_default();
        if x.trim().is_empty() || self.busy.is_some() {
            return;
        }
        (self.busy, self.err) = (Some(under.into()), "");
        let root = under.is_empty();
        let mut b = json!({ "x": x, "pid": if root { s(&self.d["t"]["p"], "id") } else { under } });
        if secret {
            b["pv"] = true.into();
        }
        a.api::<Thread>("POST", "/api/posts", b, |p, a, r| {
            let under = p.busy.take().unwrap_or_default();
            if r.ok() {
                p.x.remove(&under);
                a.reload();
            } else {
                p.err = if r.code == 429 { FAST } else { FAIL };
            }
        });
    }
    fn row(&self, a: &App, n: &Value, deep: usize) -> Node {
        let (p, me) = (&n["p"], a.me());
        let (id, u) = (s(p, "id").to_string(), by(p));
        let (mine, secret, gone) = (s(p, "au") == me && !me.is_empty(), p["pv"].as_bool() == Some(true) || p["pv"] == 1, !(p["dl"].is_null() || p["dl"] == false));
        let i = id.clone();
        let mut foot = vec![
            if u.is_empty() { none() } else { t("text-ink", format!("@{u}")).go(format!("/@{u}")) },
            t("", format!("· {}", ago(p["d"].as_f64().unwrap_or(0.0)))),
            if secret { t("text-accent", "only you two can see this") } else { none() },
            if secret && self.d["mine"] == true && !s(p, "au").is_empty() { t("text-ink", "message them").go(chat_url(s(p, "u"), s(p, "au"))) } else { none() },
            t("", "reply").tap(on(move |p: &mut Thread, _| if p.x.remove(&i).is_none() { p.x.insert(i.clone(), String::new()); })),
        ];
        let i = id.clone();
        if !gone && mine {
            foot.push(t("", "delete").tap(move |a| {
                let (uid, i) = (a.uid(), i.clone());
                confirm("delete this post?", move |a| a.with::<Thread>(Some(uid), |_, a| a.api::<Thread>("DELETE", format!("/api/posts/{i}"), Value::Null, |_, a, r| if r.ok() { a.reload() })));
            }));
        } else if !gone {
            let done = self.flagged.contains(&id);
            foot.push(t("", if done { "reported" } else { "report" }).tap(on(move |_: &mut Thread, a| {
                let i = i.clone();
                a.api::<Thread>("POST", "/api/report", json!({ "post": i.clone() }), move |p, _, r| if r.ok() { p.flagged.insert(i); });
            })).off(done));
        }
        if !u.is_empty() && !secret && !mine {
            foot.push(t("", "message").go(format!("/@chat/{u}?q={id}")));
        }
        let mut out = vec![
            t("whitespace-pre-wrap text-[13.5px] leading-relaxed text-ink", s(p, "x").to_string()),
            div("mt-0.5 flex flex-wrap items-center gap-x-2 text-[11px] text-mute", foot),
        ];
        if let Some(x) = self.x.get(&id) {
            let busy = self.busy.as_ref() == Some(&id);
            let i = id.clone();
            out.push(div("mt-2 pl-4", [
                field("field !rounded-[10px] !bg-panel !p-2.5 !text-[13px] leading-relaxed", Field { key: id.clone().into(), rows: 2, value: x.clone(), hint: "write a reply…".into(), max: LONG as i32, lines: true, ..Default::default() }),
                div("mt-1 flex items-center justify-end", [t("btn !px-2.5 !py-1 !text-[11px] disabled:opacity-50", if busy { "…" } else { "reply" }).tap(on(move |p: &mut Thread, a| p.reply(a, &i, false))).off(busy || x.trim().is_empty())]),
            ]));
        }
        out.extend(n["c"].as_array().into_iter().flatten().map(|c| self.row(a, c, deep + 1)));
        div(if deep == 0 { "" } else if deep >= 6 { "mt-2 border-l border-line pl-4 -ml-4" } else { "mt-2 border-l border-line pl-4" }, out)
    }
}
impl Page for Thread {
    fn data(&mut self, _: &mut App, d: Value) {
        self.d = d;
    }
    fn typed(&mut self, _: &mut App, k: &str, v: &str) {
        self.x.insert(if k == "root" { String::new() } else { k.into() }, v.into());
    }
    fn view(&self, a: &App) -> Node {
        let (p, kids) = (&self.d["t"]["p"], self.d["t"]["c"].as_array().map(Vec::as_slice).unwrap_or_default());
        let (u, x, busy) = (by(p), self.x.get("").cloned().unwrap_or_default(), self.busy.as_deref() == Some(""));
        let empty = x.trim().is_empty();
        div("mx-auto w-full max-w-[640px]", [
            div("card", [
                t("whitespace-pre-wrap text-[16px] leading-relaxed text-ink", s(p, "x").to_string()),
                div("mt-2 flex items-center gap-2 text-[11px] text-mute", [
                    if u.is_empty() { none() } else { t("text-ink", format!("@{u}")).go(format!("/@{u}")) },
                    if u.is_empty() || s(p, "au") == a.me() { none() } else { t("", "message").go(format!("/@chat/{u}?q={}", s(p, "id"))) },
                    t("", format!("· {} · {}", ago(p["d"].as_f64().unwrap_or(0.0)), replies(p))),
                ]),
            ]),
            div("mt-3", [
                field("field !rounded-[12px] !bg-panel !p-3 !text-[14px] leading-relaxed", Field { key: "root".into(), rows: 2, value: x.clone(), hint: "write a reply…".into(), max: LONG as i32, lines: true, ..Default::default() }),
                div("mt-[9.6px] flex items-center justify-end gap-2", [
                    left(&x, self.err),
                    if self.d["mine"] == true { none() } else { t("btn disabled:opacity-50", "reply privately").tap(on(|p: &mut Thread, a| p.reply(a, "", true))).off(empty || busy) },
                    t("btn btn-amber disabled:opacity-50", if busy { "posting…" } else { "reply" }).tap(on(|p: &mut Thread, a| p.reply(a, "", false))).off(empty || busy),
                ]),
            ]),
            if kids.is_empty() { t("mt-8 text-center text-[13px] text-mute", "no replies yet.") } else { div("mt-3", kids.iter().map(|c| self.row(a, c, 0)).collect::<Vec<_>>()) },
        ])
    }
}
