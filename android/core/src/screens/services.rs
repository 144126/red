//! Services, and the form to offer one: src/routes/services/+page.svelte
use super::*;
use crate::app::on;

#[derive(Default)]
pub struct Services {
    d: Value,
    q: String,
    /// the service being changed, null for a new one
    form: Option<Value>,
    x: [String; 3], // name, about, price
    busy: bool,
    err: String,
    ok: bool,
}
const KEYS: [&str; 3] = ["n", "a", "p"];
impl Services {
    pub fn new(path: &str) -> Services {
        Services { q: net::param(path, "q"), ..Default::default() }
    }
    fn edit(&mut self, l: Value) {
        self.x = KEYS.map(|k| s(&l, k).into());
        self.form = Some(l);
    }
    fn send(&mut self, a: &mut App, what: &'static str, body: Vec<(&'static str, String)>) {
        (self.busy, self.ok, self.err) = (true, false, String::new());
        let uid = a.uid();
        net::action(format!("/services?/{what}"), net::Body::Form(body), move |a, r| a.with::<Services>(Some(uid), |p, a| {
            p.busy = false;
            match r {
                Ok(_) => {
                    p.ok = true;
                    if what == "save" {
                        p.form = None;
                    }
                    a.reload();
                }
                Err(e) => p.err = e,
            }
        }));
    }
    fn save(&mut self, a: &mut App) {
        if self.x[0].trim().is_empty() || self.x[1].trim().is_empty() {
            self.err = "say what you offer and what's included.".into();
            return;
        }
        let mut b = vec![("i", self.form.as_ref().map_or("", |f| s(f, "i")).to_string())];
        b.extend(KEYS.iter().zip(&self.x).map(|(k, v)| (*k, v.clone())));
        self.send(a, "save", b);
    }
    fn editor(&self) -> Node {
        let Some(l) = &self.form else { return none() };
        let one = |i: usize, head: Node, hint: &'static str, max, rows| div("space-y-2", [head, field(if rows > 0 { "field leading-relaxed" } else { "field min-h-11" }, Field { key: KEYS[i].into(), value: self.x[i].clone(), hint: hint.into(), max, rows, lines: rows > 0, ..Default::default() })]);
        let head = |x: &'static str| t("text-sm text-ink-soft", x);
        div("card space-y-5 !p-6", [
            div("flex items-center justify-between gap-4", [
                t("text-xl", if l.is_null() { "offer a service" } else { "edit service" }),
                div("btn min-h-11", [icon("x", 18.0, "")]).label("close service editor").tap(on(|p: &mut Services, _| p.form = None)).off(self.busy),
            ]),
            one(0, head("what do you offer?"), "e.g. i build fast websites", 80, 0),
            one(1, head("what's included?"), "say what you do, who it's for, and what they get", 2000, 5),
            one(2, head("price or terms (optional)"), "e.g. from $150, or let's discuss", 80, 0),
            div("flex flex-wrap gap-3", [
                t("btn btn-amber min-h-11 disabled:opacity-50", if self.busy { "saving…" } else { "save service" }).tap(on(|p: &mut Services, a| p.save(a))).off(self.busy),
                t("btn min-h-11 disabled:opacity-50", "cancel").tap(on(|p: &mut Services, _| p.form = None)).off(self.busy),
            ]),
        ])
    }
}
impl Page for Services {
    fn data(&mut self, _: &mut App, d: Value) {
        self.d = d;
    }
    fn typed(&mut self, _: &mut App, k: &str, v: &str) {
        match KEYS.iter().position(|x| *x == k) {
            Some(i) => self.x[i] = v.into(),
            None => self.q = v.into(),
        }
    }
    fn enter(&mut self, a: &mut App, k: &str) {
        if k == "q" {
            let q = net::enc(self.q.trim());
            a.after(0, move |a| a.go(&format!("/services?q={q}")));
        }
    }
    fn back(&mut self, _: &mut App) -> bool {
        self.form.take().is_some()
    }
    fn view(&self, a: &App) -> Node {
        let (d, known) = (&self.d, a.signed_in());
        let q = s(d, "q");
        let offer = move |a: &mut App| if known { a.with::<Services>(None, |p, _| p.edit(Value::Null)) } else { a.go("/login?next=%2Fservices") };
        let list = d["l"].as_array().map(Vec::as_slice).unwrap_or_default();
        let more = s(d, "c");
        div("mx-auto max-w-3xl space-y-5", [
            div("flex flex-wrap gap-2", [
                field("field min-h-11 min-w-0 flex-1", Field { key: "q".into(), value: self.q.clone(), hint: "what do you need help with?".into(), max: 200, kind: 4, dots: true, ..Default::default() }),
                div("btn min-h-11", [icon("search", 16.0, ""), t("", "search")]).tap(|a| a.enter("q")),
                if q.is_empty() && more.is_empty() { none() } else { t("btn min-h-11", "show all").go("/services") },
            ]),
            div("btn btn-amber min-h-11", [icon("plus", 16.0, ""), t("", "offer a service")]).tap(offer),
            if self.err.is_empty() { none() } else { t("rounded-xl border border-danger p-4 text-sm text-danger", self.err.clone()) },
            if self.ok { t("text-sm text-ink-soft", "saved") } else { none() },
            self.editor(),
            if !s(d, "e").is_empty() {
                div("card space-y-4 !p-6", [t("text-danger", s(d, "e").to_string()), t("btn min-h-11", "try again").tap(|a| a.reload())])
            } else if !list.is_empty() {
                div("space-y-4", list.iter().map(|l| {
                    let (h, mine) = (s(l, "h"), l["u"] == a.me());
                    let (one, id) = (l.clone(), s(l, "i").to_string());
                    div("card space-y-4 !p-6", [
                        div("flex flex-wrap items-baseline justify-between gap-3", [
                            t("min-w-0 text-xl font-medium", s(l, "n").to_string()),
                            if s(l, "p").is_empty() { none() } else { t("text-ink-soft tabular-nums", s(l, "p").to_string()) },
                        ]),
                        t("max-w-prose whitespace-pre-wrap leading-relaxed text-ink-soft", s(l, "a").to_string()),
                        div("flex flex-wrap items-center justify-between gap-3 border-t border-line pt-4", [
                            div("flex min-h-11 items-center text-sm text-ink-soft underline underline-offset-[4px]", [t("", format!("@{h}"))]).go(format!("/@{h}")),
                            if mine {
                                div("flex flex-wrap gap-2", [
                                    t("btn min-h-11", "edit").tap(on(move |p: &mut Services, _| p.edit(one.clone()))),
                                    t("btn min-h-11", "remove").tap(move |a| {
                                        let (uid, id) = (a.uid(), id.clone());
                                        confirm("remove this service?", move |a| a.with::<Services>(Some(uid), |p, a| p.send(a, "remove", vec![("i", id.clone())])));
                                    }),
                                ])
                            } else {
                                div("btn min-h-11", [t("", "message"), icon("arrow-right", 16.0, "")]).go(if known { format!("/@chat/{h}") } else { format!("/login?next={}", net::enc(&format!("/@chat/{h}"))) })
                            },
                        ]),
                    ])
                }).collect::<Vec<_>>())
            } else {
                div("flex flex-col items-start gap-4 rounded-xl border border-line p-8", [
                    icon("briefcase-business", 28.0, "text-ink-soft"),
                    t("text-xl", if q.is_empty() { "be the first to offer a service" } else { "no services found here" }),
                    t("max-w-prose leading-relaxed text-ink-soft", if q.is_empty() { "have a skill someone needs? tell people what you do and let them message you." } else { "try different words or look through more services." }),
                    if q.is_empty() { t("btn min-h-11", "offer a service").tap(offer) } else { none() },
                ])
            },
            if more.is_empty() { none() } else { div("btn min-h-11", [t("", "more services"), icon("arrow-right", 16.0, "")]).go(if q.is_empty() { format!("/services?c={}", net::enc(more)) } else { format!("/services?q={}&c={}", net::enc(q), net::enc(more)) }) },
        ])
    }
}
