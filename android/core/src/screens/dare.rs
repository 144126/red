//! A dare link: src/routes/d/[username]/+page.svelte
use super::*;
use crate::app::on;
use crate::tod::{self, RULES};

#[derive(Default)]
pub struct Dare {
    d: Value,
    busy: bool,
    err: bool,
    note: bool,
}
impl Dare {
    fn fail(&mut self) {
        (self.busy, self.err) = (false, true);
    }
    fn open(&self, a: &mut App) {
        let to = format!("/@chat/{}?tod", s(&self.d, "name"));
        a.after(0, move |a| a.go(&to));
    }
    fn join(&mut self, a: &mut App) {
        (self.busy, self.err) = (true, false);
        if !s(&self.d, "me").is_empty() {
            return self.ask(a);
        }
        a.api::<Dare>("POST", "/api/wstoken", Value::Null, |p, a, r| if r.ok() { p.ask(a) } else { p.fail() });
    }
    fn ask(&mut self, a: &mut App) {
        let url = format!("/api/tod/{}", s(&self.d, "uid"));
        a.api::<Dare>("GET", url.clone(), Value::Null, move |p, a, r| {
            if !r.ok() {
                return p.fail();
            }
            let g = r.json()["g"].clone();
            if matches!(s(&g, "s"), "i" | "p" | "o") {
                p.busy = false;
                return p.open(a);
            }
            a.api::<Dare>("POST", url, json!({ "k": "i", "j": net::uuid(), "v": g["v"].as_i64().unwrap_or(0), "i": g["i"] }), |p, a, r| if r.ok() {
                p.busy = false;
                p.open(a);
            } else { p.fail() });
        });
    }
}
impl Page for Dare {
    fn data(&mut self, _: &mut App, d: Value) {
        self.d = d;
    }
    fn view(&self, _: &App) -> Node {
        let name = s(&self.d, "name").to_string();
        let link = format!("{}/d/{name}", net::ORIGIN);
        let mut out = vec![
            t("eyebrow", "red · truth or dare"),
            t("mt-4 text-[clamp(30px,7vw,44px)] leading-[0.96]", format!("{name} dared you.")),
            t("mt-3 text-[13px] text-mute", tod::nerve_line(&self.d["nerve"])),
            div("mt-5 flex flex-col gap-1.5 text-[14px] leading-[1.6] text-ink-soft", RULES.map(|r| t("", r))),
        ];
        if self.d["self"] == true {
            let (a, b) = (link.clone(), link.clone());
            out.extend([
                t("mt-8 text-[14px] text-ink-soft", "this is your dare link. post it anywhere."),
                t("mt-2 text-[13px] text-mute", link),
                div("mt-4 flex gap-2.5", [
                    t("btn flex-1", "copy link").tap(on(move |p: &mut Dare, _| {
                        java::up("copy", &[&a], &[]);
                        p.note = true;
                    })),
                    t("btn btn-amber flex-1", "share").tap(move |_| java::up("share", &[&format!("{name} dared you"), &b], &[])),
                ]),
                if self.note { t("mt-2 text-[13px] text-mute", "link copied") } else { none() },
            ]);
        } else {
            out.push(t("btn btn-amber mt-4 w-full disabled:opacity-50", "i’m in. no lies.").tap(on(|p: &mut Dare, a| p.join(a))).off(self.busy));
            if self.err {
                out.push(t("mt-2 text-[13px] text-danger", "that didn’t work. try again."));
            }
        }
        div("mx-auto mt-[10vh] max-w-[380px] px-4", out)
    }
}
