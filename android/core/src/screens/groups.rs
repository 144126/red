//! Groups on whatsapp: src/routes/whatsapp/+page.svelte
use super::*;
use crate::app::{modal, on};

#[derive(Default)]
pub struct Groups {
    all: Vec<Value>,
    q: String,
    asked: String,
    busy: bool,
    form: bool,
    x: [String; 4], // link, name, about, tags
    adding: bool,
    err: &'static str,
}
const KEYS: [&str; 4] = ["u", "n", "a", "l"];
impl Groups {
    fn search(&mut self, a: &mut App) {
        self.busy = true;
        let q = self.q.trim().to_string();
        a.api::<Groups>("GET", format!("/api/whatsapp?q={}", net::enc(&q)), Value::Null, move |p, _, r| {
            p.all = r.json().as_array().cloned().filter(|_| r.ok()).unwrap_or_default();
            (p.asked, p.busy) = (q, false);
        });
    }
    fn add(&mut self, a: &mut App) {
        if self.adding {
            return;
        }
        (self.err, self.adding) = ("", true);
        let [u, n, about, l] = &self.x;
        let b = json!({ "u": u, "n": n, "a": about, "l": l.split(',').collect::<Vec<_>>() });
        a.api::<Groups>("POST", "/api/whatsapp", b, |p, _, r| {
            p.adding = false;
            if r.ok() {
                p.all.insert(0, r.json());
                (p.x, p.form) = Default::default();
            } else {
                p.err = match s(&r.json(), "message") {
                    "bad_link" => "paste a chat.whatsapp.com invite link",
                    "name_required" => "give it a name",
                    "already_listed" => "that group is already listed",
                    _ => "couldn't add it, try again",
                };
            }
        });
    }
}
impl Page for Groups {
    fn data(&mut self, _: &mut App, d: Value) {
        if self.asked.is_empty() {
            self.all = d["w"].as_array().cloned().unwrap_or_default();
        }
    }
    fn typed(&mut self, _: &mut App, k: &str, v: &str) {
        match KEYS.iter().position(|x| *x == k) {
            Some(i) => self.x[i] = v.into(),
            None => self.q = v.into(),
        }
    }
    fn enter(&mut self, a: &mut App, k: &str) {
        if k == "q" { self.search(a) } else { self.add(a) }
    }
    fn back(&mut self, _: &mut App) -> bool {
        std::mem::take(&mut self.form)
    }
    fn over(&self, _: &App) -> Vec<Node> {
        if !self.form {
            return vec![];
        }
        let one = |i: usize, hint: &'static str, max, rows| field("field", Field { key: KEYS[i].into(), value: self.x[i].clone(), hint: hint.into(), max, rows, lines: rows > 0, ..Default::default() });
        modal("add a whatsapp group", false, on(|p: &mut Groups, _| p.form = false), vec![div("flex flex-col gap-3", [
            one(0, "invite link (https://chat.whatsapp.com/…)", 0, 0),
            one(1, "name", 80, 0),
            one(2, "about (what's the group for?)", 500, 3),
            one(3, "tags (comma separated, e.g. running, lagos)", 0, 0),
            div("btn btn-amber self-start disabled:opacity-50", [icon("plus", 15.0, ""), t("", "add")]).tap(on(|p: &mut Groups, a| p.add(a))).off(self.adding),
            if self.err.is_empty() { none() } else { t("text-[13px] text-red-400", self.err) },
        ])])
    }
    fn view(&self, _: &App) -> Node {
        let list: Vec<Node> = self.all.iter().map(|w| div("card", [
            div("flex flex-wrap items-baseline justify-between gap-2", [
                t("text-[16px] font-medium tracking-[-0.01em]", s(w, "n").to_string()),
                match w["m"].as_f64() {
                    Some(v) => rich("text-[13px] text-accent", [run("", format!("{:.0}", v * 100.0)), run("text-[10px] opacity-70", "%")]),
                    None => none(),
                },
            ]),
            if s(w, "a").is_empty() { none() } else { t("mt-1.5 text-[13px] text-mute", s(w, "a").to_string()) },
            match w["l"].as_array() {
                Some(l) => div("mt-2 flex flex-wrap gap-1.5", l.iter().filter_map(Value::as_str).map(|x| t("rounded-full border border-line px-2.5 py-0.5 text-[11.5px] text-mute", x.to_string())).collect::<Vec<_>>()),
                None => none(),
            },
            div("mt-3 flex", [t("btn ml-auto", "open in whatsapp").go(s(w, "u"))]),
        ])).collect();
        div("mb-8", [
            t("display mb-2 text-[clamp(24px,4vw,34px)] leading-[0.98]", "whatsapp groups"),
            t("mb-5 text-[13px] text-mute", "find whatsapp groups by what they're about, or add yours."),
            div("flex flex-col gap-3 sm:flex-row", [
                div("relative min-w-0 sm:flex-1", [
                    field("field w-full py-2.5 pr-3 pl-9 !text-[13px]", Field { key: "q".into(), value: self.q.clone(), hint: "search by topic, e.g. lagos runners".into(), kind: 4, ..Default::default() }),
                    icon("search", 15.0, "absolute top-1/2 left-3 -translate-y-1/2 text-faint"),
                ]),
                div("btn btn-amber disabled:opacity-50", [icon("search", 15.0, "")]).label("search whatsapp groups").tap(on(|p: &mut Groups, a| p.search(a))).off(self.busy),
                div("btn", [icon("plus", 15.0, ""), t("", "add a group")]).tap(on(|p: &mut Groups, _| (p.err, p.form) = ("", true))),
            ]),
            if !list.is_empty() { div("mt-4 grid grid-cols-1 gap-2.5", list) }
            else if self.busy { none() }
            else { t("mt-6 text-[13px] text-faint", if self.asked.is_empty() { "no groups yet. add the first one." } else { "no matches" }) },
        ])
    }
}
