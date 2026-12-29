//! Finding people: src/routes/find/+page.svelte
use super::parts::*;
use super::*;
use crate::app::{modal, on};

#[derive(Default)]
pub struct Find {
    q: String,
    sex: String,
    from: String,
    to: String,
    p: Place,
    found: Vec<Value>,
    busy: bool,
    online: bool,
    blind: bool,
    filters: bool,
}
impl HasPlace for Find {
    fn place(&mut self) -> &mut Place {
        &mut self.p
    }
}
impl Find {
    pub fn search(&mut self, a: &mut App) {
        self.busy = true;
        let q: Vec<String> = [("q", self.q.trim()), ("gender", &self.sex), ("age_min", &self.from), ("age_max", &self.to), ("country", &self.p.country), ("state", &self.p.region), ("online", if self.online { "1" } else { "" })]
            .iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!("{k}={}", net::enc(v))).collect();
        a.api::<Find>("GET", format!("/api/search?{}", q.join("&")), Value::Null, |p, _, r| {
            let v = r.json();
            p.busy = false;
            p.found = v["r"].as_array().cloned().unwrap_or_default();
            p.blind = p.online && v["filtered"] == false;
        });
    }
}
impl Page for Find {
    fn typed(&mut self, _: &mut App, k: &str, v: &str) {
        *match k {
            "q" => &mut self.q,
            "from" => &mut self.from,
            _ => &mut self.to,
        } = v.into();
    }
    fn enter(&mut self, a: &mut App, k: &str) {
        if k == "q" {
            java::hide_keys();
            self.search(a);
        }
    }
    fn back(&mut self, _: &mut App) -> bool {
        std::mem::take(&mut self.filters)
    }
    fn over(&self, a: &App) -> Vec<Node> {
        if !self.filters {
            return vec![];
        }
        let age = |k: &'static str, v: &str, hint: &'static str| field("field w-full", Field { key: k.into(), value: v.into(), hint: hint.into(), kind: 3, max: 3, ..Default::default() });
        modal("filters", false, on(|p: &mut Find, _| p.filters = false), vec![
            div("filters flex flex-col gap-4", [
                select(a, "gender", &self.sex, vec![("m".into(), "male".into()), ("f".into(), "female".into()), ("o".into(), "other".into())], "any gender", |a, v| {
                    let v = v.to_string();
                    a.with::<Find>(None, |p, _| p.sex = v);
                }),
                div("flex min-w-0 gap-3", [div("min-w-0 flex-1", [age("from", &self.from, "age min")]), div("min-w-0 flex-1", [age("to", &self.to, "age max")])]),
                places::<Find>(a, &self.p, "any country", false),
            ]),
            div("mt-6 flex items-center gap-3 border-t border-line pt-5", [
                t("btn", "clear").tap(on(|p: &mut Find, _| (p.sex, p.from, p.to, p.p) = Default::default())),
                t("btn btn-amber ml-auto", "apply").tap(on(|p: &mut Find, a| {
                    p.filters = false;
                    p.search(a);
                })),
            ]),
        ])
    }
    fn view(&self, _: &App) -> Node {
        let n = [&self.sex, &self.from, &self.to, &self.p.country, &self.p.region].iter().filter(|x| !x.is_empty()).count();
        let people: Vec<Node> = self.found.iter().map(|u| {
            let (id, name) = (s(u, "id"), s(u, "n"));
            let line: Vec<String> = u["g"].as_i64().filter(|g| *g > 0).map(|g| g.to_string()).into_iter().chain(["r", "ci", "st", "co"].iter().map(|k| s(u, k).to_string())).filter(|x| !x.is_empty()).collect();
            // without an age the site still starts the line with its dot
            let line = if u["g"].as_i64().unwrap_or(0) == 0 && !line.is_empty() { format!("· {}", line.join(" · ")) } else { line.join(" · ") };
            div("card person", [
                div("flex flex-col gap-1", [
                    div("flex items-center gap-2", [
                        t("text-[16px] font-medium tracking-[-0.01em]", name.to_string()),
                        if u["online"] == true { div("h-[7px] w-[7px] rounded-full bg-emerald-400", []).label("online") } else { none() },
                    ]),
                    if line.is_empty() { none() } else { t("text-[12px] tracking-[0.04em] text-mute", line) },
                ]),
                if s(u, "a").is_empty() { none() } else { t("max-w-[60ch] text-[13px] leading-[1.5] text-ink-soft", s(u, "a").to_string()) },
                div("mt-3 flex flex-wrap items-center justify-end gap-3 self-end", [
                    t("btn", "message").go(chat_url(name, id)),
                    t("btn btn-ghost", "posts").go(format!("/@{name}#posts")),
                    if s(u, "wu").is_empty() { none() } else { div("btn", [icon("message-circle", 13.0, ""), t("", "chat on whatsapp")]).go(s(u, "wu")) },
                    match u["s"].as_f64() {
                        Some(v) => rich("text-[13px] tracking-[0.02em] text-accent", [run("", format!("{:.0}", v * 100.0)), run("text-[10px] opacity-70", "%"), run("", " match")]),
                        None => none(),
                    },
                ]),
            ]).go(format!("/chat/{id}"))
        }).collect();
        div("", [
            div("flex gap-2 sm:gap-3", [
                div("relative min-w-0 flex-1", [
                    field("field w-full py-2.5 pr-3 pl-9 !text-[13px]", Field { key: "q".into(), value: self.q.clone(), hint: "search by interests, hobbies, or keywords…".into(), kind: 4, ..Default::default() }),
                    icon("search", 15.0, "absolute top-1/2 left-3 -translate-y-1/2 text-faint"),
                ]),
                div("btn btn-amber disabled:opacity-50", [icon("search", 15.0, "")]).label("search").tap(on(|p: &mut Find, a| p.search(a))).off(self.busy),
                filter_button(n, "search filters").tap(on(|p: &mut Find, _| p.filters = true)),
            ]),
            div("mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1.5", [
                div(if self.online { "btn border-accent bg-accent/12 !gap-2" } else { "btn !text-mute !gap-2" }, [
                    div(if self.online { "h-[7px] w-[7px] rounded-full bg-emerald-400" } else { "h-[7px] w-[7px] rounded-full bg-line-2" }, []),
                    t("", "online now"),
                ]).tap(on(|p: &mut Find, a| {
                    p.online = !p.online;
                    p.search(a);
                })),
                if self.blind { t("text-[12px] text-mute", "couldn't check who's online — showing everyone.") } else { none() },
            ]),
            if people.is_empty() { none() } else { div("mt-4 grid grid-cols-1 gap-2.5", people) },
        ])
    }
}
/// the sliders button, with how many filters are set
pub fn filter_button(n: usize, label: &'static str) -> Node {
    div("btn btn-icon relative", [
        icon("sliders-horizontal", 16.0, ""),
        if n > 0 { div("absolute -right-1 -top-1 flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-accent px-1 text-[10px] font-semibold text-accent-ink", [t("", n.to_string())]) } else { none() },
    ]).label(label)
}
