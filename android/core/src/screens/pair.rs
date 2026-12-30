//! "how alike are we?", the link one person sends another: src/routes/m/[username] and
//! Pair.svelte. Two people as two circles, sliding over each other as far as they are alike.
use super::start::*;
use super::*;

const LONG: f64 = 1500.0;

#[derive(Default)]
pub struct Pair {
    d: Value,
    start: Start,
    from: f64, // when the slide began
    at: f32,   // 0 touching, 1 one on the other
}
impl HasStart for Pair {
    fn start(&mut self) -> &mut Start {
        &mut self.start
    }
}
impl Pair {
    fn slide(&mut self, a: &mut App) {
        let x = ((now() - self.from) / LONG).clamp(0.0, 1.0);
        self.at = ((1.0 - (1.0 - x).powi(4)) * self.d["m"].as_f64().unwrap_or(0.0) / 100.0) as f32;
        if x < 1.0 {
            a.after_page::<Pair>(16, |p, a| p.slide(a));
        }
    }
    fn pair(&self, a: &App) -> Node {
        let px = ((a.e.w - 28.0) / 2.0).min(200.0);
        let (them, near) = (&self.d["them"], self.at * 0.35 * px);
        let lens = near * 2.0;
        div(format!("relative mx-auto h-[{px}px] w-[{}px]", px * 2.0), [
            div(format!("absolute top-0 left-[{near}px]"), [match self.d["me"].as_object() {
                Some(_) if self.d["mine"] != true => face(s(&self.d["me"], "p"), &list(&self.d["me"]["i"]), px, None, false),
                _ => div(format!("flex h-[{px}px] w-[{px}px] items-center justify-center rounded-full border border-dashed border-line-2 text-[17px] text-mute"), [t("", "you")]),
            }]),
            div(format!("absolute top-0 left-[{}px]", px - near), [face(s(them, "p"), &list(&them["i"]), px, None, false)]),
            // where they overlap: their circle, holding a red one that sits where yours is
            if lens < 1.0 { none() } else {
                div(format!("absolute top-0 left-[{}px] h-[{px}px] w-[{px}px] overflow-hidden rounded-full", px - near), [
                    div(format!("absolute top-0 h-[{px}px] w-[{px}px] rounded-full bg-accent/86 left-[{}px]", lens - px), []),
                ])
            },
        ])
    }
}
impl Page for Pair {
    fn data(&mut self, a: &mut App, d: Value) {
        self.start.fill(&d["me"]["i"], &d["me"]["ag"]);
        let first = self.d["m"].is_null() && d["m"].is_i64();
        self.d = d;
        if first {
            self.from = now() + 350.0;
            self.slide(a);
        }
    }
    fn typed(&mut self, _: &mut App, k: &str, v: &str) {
        self.start.typed(k, v);
    }
    fn enter(&mut self, a: &mut App, k: &str) {
        match k {
            "word" if self.start.blank() => {}
            "word" => self.start.typed("word", ","),
            _ => save(self, a),
        }
    }
    fn view(&self, a: &App) -> Node {
        let d = &self.d;
        let send = |cls: &'static str| div(cls, [icon("link-2", 16.0, ""), t("", "send your own link")]).tap(share);
        if d["mine"] == true {
            return div("mx-auto flex max-w-[460px] flex-col items-center gap-6 pt-4 text-center", [
                self.pair(a),
                t("display text-[clamp(28px,8vw,40px)]", "this is your link."),
                t("max-w-[34ch] text-[14.5px] leading-[1.5] text-ink-soft", "send it to anyone. they add a few words and you both find out how alike you are."),
                send("btn btn-amber h-[52px] w-full text-[15.5px]"),
            ]);
        }
        if d["ready"] != true {
            return self.start.view::<Pair>(a, "how alike are we?", "add a few words about yourself. you’ll see the number right after.", "show me", Some(&d["them"]));
        }
        let both = list(&d["both"]);
        let m = d["m"].as_f64();
        div("mx-auto flex max-w-[460px] flex-col items-center text-center", [
            self.pair(a),
            match m {
                Some(_) => rich("mt-6 text-[clamp(64px,22vw,104px)] leading-none font-medium tracking-[-0.05em] tabular-nums", [run("", format!("{:.0}", self.at * 100.0)), run("text-[clamp(32px,11vw,52px)] text-ink-soft", "%")]),
                None => none(),
            },
            t("mt-3 text-[17px] text-ink-soft", if m.is_some() { "you two" } else { "couldn’t work it out just now. try again in a minute." }),
            div("mt-6 flex flex-wrap justify-center gap-2", both.iter().map(|w| t("rounded-full bg-accent px-3.5 py-1.5 text-[13.5px] text-accent-ink", w.clone())).collect::<Vec<_>>()),
            div("mt-9 flex w-full flex-col gap-2.5", [
                t("btn btn-amber h-[52px] text-[16px]", "say hi").go(hello(s(&d["them"], "id"), &both)),
                send("btn h-[52px] text-[15.5px]"),
                t("btn h-[52px] text-[15.5px]", "see who else is like you").go("/"),
            ]),
        ])
    }
}
