//! Pieces the forms share: drop-downs, places, phone numbers, tags, folders, emoji.
use super::*;
use crate::app::{modal, on};
use std::sync::OnceLock;

// ---- the packed lists, made by tools/data.mjs ----

type Rows = Vec<Vec<&'static str>>;
/// 0 countries, 1 states, 2 dial codes, 3 emoji, 4 emoji groups, 5 stickers
pub fn rows(i: usize) -> &'static Rows {
    static D: OnceLock<Vec<Rows>> = OnceLock::new();
    &D.get_or_init(|| {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut flate2::read::DeflateDecoder::new(&include_bytes!("../data.bin")[..]), &mut s);
        let s: &'static str = s.leak();
        s.split('\0').map(|t| t.split('\n').map(|r| r.split('\t').collect()).collect()).collect()
    })[i]
}

// ---- src/lib/components/Select.svelte ----

pub type Opt = (Str, Str);
/// `key` names it; the open one is remembered by the app and closes on the next tap anywhere
pub fn select(a: &App, key: &str, value: &str, opts: Vec<Opt>, hint: &'static str, pick: impl Fn(&mut App, &str) + Clone + 'static) -> Node {
    let mut all = opts;
    if !value.is_empty() && !hint.is_empty() {
        all.insert(0, ("".into(), hint.into()));
    }
    let now = all.iter().find(|o| o.0 == value).map(|o| o.1.clone());
    let open = a.drop == key;
    let k = key.to_string();
    let mut out = vec![
        div("flex w-full items-center justify-between gap-2 rounded-[10px] border border-line bg-panel-solid px-3.5 py-2.5 text-left text-[13px] text-ink", [
            t(if now.is_none() { "text-mute" } else { "" }, now.unwrap_or(hint.into())),
            t(if open { "text-[10px] text-faint rotate-180" } else { "text-[10px] text-faint" }, "▾"),
        ]).tap(move |a| {
            if a.was != k {
                a.drop = k.clone();
            }
        }).keep(),
    ];
    if open {
        out.push(div("layer absolute top-full mt-1 max-h-60 w-full rounded-[10px] border border-line bg-panel-solid overflow-hidden flex flex-col", [
            div("overflow-y-auto py-1 min-h-0", all.into_iter().map(|(v, l)| {
                let (on, pick) = (v == value, pick.clone());
                t(if on { "px-3.5 py-2 text-[13px] bg-accent-soft text-ink" } else { "px-3.5 py-2 text-[13px] text-ink-soft" }, l).tap(move |a| pick(a, &v))
            }).collect::<Vec<_>>()).key((key, "list")),
        ]).key(key).tap(|a| a.drop = a.was.clone()));
    }
    div("relative w-full", out)
}

// ---- src/lib/LocationPicker.svelte ----

#[derive(Default, Clone, PartialEq)]
pub struct Place {
    pub country: String,
    pub region: String,
    pub city: String,
}
pub trait HasPlace: Page {
    fn place(&mut self) -> &mut Place;
    fn moved(&mut self, _: &mut App) {}
}
pub fn places<P: HasPlace>(a: &App, p: &Place, any: &'static str, city: bool) -> Node {
    let set = |f: fn(&mut Place, &str)| move |a: &mut App, v: &str| {
        let v = v.to_string();
        a.with::<P>(None, |p, a| {
            f(p.place(), &v);
            p.moved(a);
        });
    };
    // the lists are big, so they are read when a box is first opened
    let named = |i: usize, code: &str, at: usize, by: usize| (!code.is_empty()).then(|| rows(i).iter().find(|r| r[by] == code && (i == 0 || r[0] == p.country)).map_or(code.to_string(), |r| r[at].to_string()));
    let lands: Vec<Opt> = if a.drop == "country" { rows(0).iter().map(|r| (r[0].into(), r[1].into())).collect() } else { named(0, &p.country, 1, 0).map(|n| (p.country.clone().into(), n.into())).into_iter().collect() };
    let parts: Vec<Opt> = if p.country.is_empty() { vec![] } else { rows(1).iter().filter(|r| r[0] == p.country).map(|r| (r[1].into(), r[2].into())).collect() };
    div("flex min-w-0 flex-wrap gap-3", [
        div("min-w-[160px] max-w-full flex-1", [select(a, "country", &p.country, lands, any, set(|p, v| {
            if p.country != v {
                (p.country, p.region) = (v.into(), String::new());
            }
        }))]),
        if parts.is_empty() { none() } else { div("min-w-[160px] max-w-full flex-1", [select(a, "region", &p.region, parts, "any state/region", set(|p, v| p.region = v.into()))]) },
        if !city { none() } else { field("field max-w-full", Field { key: "city".into(), value: p.city.clone(), hint: "city (optional)".into(), ..Default::default() }).label("city") },
    ])
}
impl Place {
    pub fn of(v: &Value, c: &str, r: &str, t: &str) -> Place {
        Place { country: s(v, c).into(), region: s(v, r).into(), city: s(v, t).into() }
    }
    pub fn line(v: &Value) -> String {
        ["city", "state", "country"].iter().map(|k| s(v, k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}

// ---- tags, as in the room forms and src/lib/components/Tags.svelte ----

pub fn tag_box(tags: &[String], key: &'static str, value: &str, add: bool, drop: impl Fn(&mut App, usize) + Clone + 'static) -> Node {
    let mut v: Vec<Node> = tags.iter().enumerate().map(|(i, x)| {
        let drop = drop.clone();
        div("flex items-center gap-1 rounded-full border border-line bg-panel px-3 py-1 text-[13px] text-ink", [
            t("", x.clone()),
            div(if add { "flex items-center justify-center min-h-9 min-w-9 text-ink-soft" } else { "text-[13.5px] leading-none text-faint" }, [t("", "×")]).tap(move |a| drop(a, i)).label(format!("remove {x}")),
        ])
    }).collect();
    v.push(field(if add { "min-w-[120px] flex-1 px-1 py-1" } else { "min-w-[100px] flex-1 px-1 py-1" }, Field { key: key.into(), value: value.into(), hint: if add { "add an interest…".into() } else if tags.is_empty() { "add a tag…".into() } else { "".into() }, max: 100, ..Default::default() }));
    if add {
        v.push(t("btn min-h-11", "add").tap(move |a| a.enter(key)));
    }
    div(if add { "flex min-h-11 flex-wrap items-center gap-2 rounded-[10px] border border-line bg-panel-solid px-3 py-2 focus-within:border-accent" } else { "flex min-h-[38px] flex-wrap items-center gap-2 rounded-[10px] border border-line bg-panel-solid px-3 py-2 focus-within:border-accent" }, v)
}

// ---- src/lib/components/Interests.svelte ----

#[derive(Default)]
pub struct Tags {
    pub all: Vec<String>,
    pub tag: String,
    told: &'static str,
    known: bool,
}
pub trait HasTags: Page {
    fn tags(&mut self) -> &mut Tags;
}
impl Tags {
    /// the first answer from the server fills the box; later ones must not undo what was typed since
    pub fn fill(&mut self, v: &Value) {
        if !std::mem::replace(&mut self.known, true) {
            self.all = v.as_array().into_iter().flatten().filter_map(|x| Some(x.as_str()?.to_string())).collect();
        }
    }
}
fn save_tags<P: HasTags>(p: &mut P, a: &mut App) {
    let k = p.tags();
    k.told = "saving…";
    let b = json!({ "interests": k.all });
    a.api::<P>("POST", "/api/profile", b, |p, _, r| p.tags().told = if r.ok() { "saved" } else { "not saved — try again" });
}
pub fn add_interest<P: HasTags>(p: &mut P, a: &mut App) {
    let k = p.tags();
    let x = k.tag.trim().to_string();
    if k.known && !x.is_empty() && !k.all.iter().any(|y| y.to_lowercase() == x.to_lowercase()) {
        k.all.push(x);
        k.tag.clear();
        save_tags(p, a);
    }
}
/// a small label the site sets inside a line of ordinary text
pub fn over(cls: &str, x: &'static str) -> Node {
    t(format!("eyebrow pt-[4.5px] pb-[1.5px] {cls}"), x)
}
pub fn interests<P: HasTags>(k: &Tags) -> Node {
    div("", [
        tag_box(&k.all, "tag", &k.tag, true, |a, i| a.with::<P>(None, |p, a| {
            p.tags().all.remove(i);
            save_tags(p, a);
        })),
        t("min-h-4 text-[12px] text-ink-soft", k.told),
    ])
}

// ---- src/lib/components/Checkbox.svelte ----

pub fn check(yes: bool, label: impl Into<Str>, cls: &str) -> Node {
    div(format!("flex items-center gap-2 text-left {cls}"), [
        div(if yes { "flex items-center justify-center h-[15px] w-[15px] shrink-0 rounded-[5px] border border-accent bg-accent text-accent-ink" } else { "flex h-[15px] w-[15px] shrink-0 rounded-[5px] border border-line-2" }, [
            if yes { icon("check", 10.0, "stroke-[3.5]") } else { none() },
        ]),
        t("", label),
    ])
}

// ---- src/lib/components/FolderBar.svelte ----

#[derive(Default)]
pub struct Folders {
    pub all: Vec<Value>,
    pub at: String,
    pub edit: bool,
    pub name: String,
    pub kind: &'static str,
}
pub trait HasFolders: Page {
    fn folders(&mut self) -> &mut Folders;
}
impl Folders {
    fn open(&self) -> Option<&Value> {
        self.all.iter().find(|f| s(f, "id") == self.at && !self.at.is_empty())
    }
    pub fn holds(&self, id: &str) -> bool {
        self.open().is_none_or(|f| f["convs"].as_array().is_some_and(|c| c.iter().any(|x| x == id)))
    }
}
pub fn folder_enter<P: HasFolders>(p: &mut P, a: &mut App) {
    let f = p.folders();
    let name = std::mem::take(&mut f.name).trim().to_string();
    if !name.is_empty() {
        let kind = f.kind;
        a.api::<P>("POST", "/api/folders", json!({ "name": name, "kind": kind }), |p, _, r| {
            if r.ok() {
                p.folders().all.push(r.json()["folder"].clone());
            }
        });
    }
}
pub fn folder_bar<P: HasFolders>(f: &Folders) -> Node {
    let mut v = vec![t(if f.at.is_empty() { "btn h-9 px-3 py-0 text-[12px] btn-amber" } else { "btn h-9 px-3 py-0 text-[12px]" }, "all").tap(on(|p: &mut P, _| p.folders().at.clear()))];
    for x in &f.all {
        let (id, name, on_it) = (s(x, "id").to_string(), s(x, "name").to_string(), s(x, "id") == f.at);
        v.push(div("flex h-9 max-w-full items-stretch", [
            div(if on_it { "btn h-full min-w-0 shrink px-3 py-0 text-[12px] btn-amber !rounded-r-none" } else { "btn h-full min-w-0 shrink px-3 py-0 text-[12px]" }, [t("truncate", name.clone())]).tap(on(move |p: &mut P, _| p.folders().at = id.clone())),
            if on_it { div("btn btn-amber h-full !rounded-l-none px-2.5 py-0", [icon("pencil", 12.0, "")]).tap(on(|p: &mut P, _| p.folders().edit = true)).label(format!("edit {name}")) } else { none() },
        ]));
    }
    v.push(div("relative h-9", [
        field("field h-9 w-[140px] min-w-0 py-0 pr-2 pl-6 !text-[12px]", Field { key: "folder".into(), value: f.name.clone(), hint: "new folder…".into(), ..Default::default() }),
        icon("folder-plus", 13.0, "absolute top-1/2 left-2 -translate-y-1/2 text-faint"),
    ]));
    div("mt-3 flex flex-wrap items-center gap-2", v)
}
pub fn folder_box<P: HasFolders>(f: &Folders, items: &[(String, String)], noun: &'static str) -> Vec<Node> {
    let Some(x) = f.open().filter(|_| f.edit) else { return vec![] };
    let body = if items.is_empty() {
        t("text-[13px] text-faint", format!("no {noun} to file yet."))
    } else {
        div("flex flex-col gap-2", items.iter().map(|(id, name)| {
            let (yes, i) = (f.holds(id), id.clone());
            div(if yes { "flex items-center gap-3 rounded-[12px] border border-accent bg-accent-soft px-3.5 py-2.5" } else { "flex items-center gap-3 rounded-[12px] border border-line bg-panel px-3.5 py-2.5" }, [
                t("min-w-0 flex-1 truncate text-[13px] text-ink", name.clone()),
                div(if yes { "btn shrink-0 px-3 py-1.5 text-[12px] btn-amber" } else { "btn shrink-0 px-3 py-1.5 text-[12px]" }, [icon(if yes { "minus" } else { "plus" }, 13.0, "")])
                    .label(if yes { format!("remove {name} from {noun}") } else { format!("add {name} to {noun}") })
                    .tap(on(move |p: &mut P, a| {
                        fn flip(f: &mut Folders, folder: &str, id: &str, add: bool) {
                            let Some(c) = f.all.iter_mut().find(|x| s(x, "id") == folder).and_then(|x| x["convs"].as_array_mut()) else { return };
                            c.retain(|x| x != id);
                            if add {
                                c.push(id.into());
                            }
                        }
                        let (folder, id, add) = (p.folders().at.clone(), i.clone(), !p.folders().holds(&i));
                        flip(p.folders(), &folder, &id, add);
                        let (how, url, body) = if add { ("POST", format!("/api/folders/{folder}"), json!({ "conv": id })) } else { ("DELETE", format!("/api/folders/{folder}?conv={}", net::enc(&id)), Value::Null) };
                        a.api::<P>(how, url, body, move |p, _, r| {
                            if !r.ok() {
                                flip(p.folders(), &folder, &id, !add);
                            }
                        });
                    })),
            ])
        }).collect::<Vec<_>>())
    };
    modal(format!("chats in “{}”", s(x, "name")), false, on(|p: &mut P, _| p.folders().edit = false), vec![body])
}

// ---- src/lib/components/EmojiPicker.svelte ----

pub fn emoji_box(a: &App, pick: impl Fn(&mut App, &str) + Clone + 'static) -> Vec<Node> {
    let q = a.get("~emoji").trim().to_lowercase();
    let group = a.get("emoji-group").parse::<usize>().ok();
    let cell = |e: &'static str, name: &str| {
        let pick = pick.clone();
        div("flex items-center justify-center rounded-[6px] p-1 text-[20px]", [t("whitespace-nowrap", e)]).label(name.to_string()).tap(move |a| {
            let f = net::file("emoji");
            let old = std::fs::read_to_string(&f).unwrap_or_default();
            let v: Vec<&str> = std::iter::once(e).chain(old.split(' ').filter(|x| *x != e && !x.is_empty())).take(12).collect();
            let _ = std::fs::write(&f, v.join(" "));
            pick(a, e);
        })
    };
    const GRID: &str = "grid grid-cols-12 gap-1";
    let all = rows(3);
    let mut out = vec![field("field mb-2", Field { key: "~emoji".into(), value: a.get("~emoji").into(), hint: "search emoji…".into(), kind: 4, ..Default::default() })];
    if q.is_empty() {
        let kept = std::fs::read_to_string(net::file("emoji")).unwrap_or_default();
        let kept: Vec<Node> = kept.split(' ').filter_map(|e| all.iter().find(|r| r[0] == e)).map(|r| cell(r[0], r[2])).collect();
        if !kept.is_empty() {
            out.push(div("mb-2", [t("mb-1 text-[10.5px] uppercase tracking-[0.16em] text-mute", "recent"), div(GRID, kept)]));
        }
        let tab = |label: &'static str, v: String, on: bool| t(if on { "btn shrink-0 px-2 py-1 text-[11px] btn-amber" } else { "btn shrink-0 px-2 py-1 text-[11px]" }, label).tap(move |a| a.put("emoji-group", v.clone()));
        out.push(div("mb-2 flex gap-1 overflow-x-auto", std::iter::once(tab("all", String::new(), group.is_none())).chain(rows(4).iter().enumerate().map(|(i, g)| tab(g[0], i.to_string(), group == Some(i)))).collect::<Vec<_>>()).key("emoji-tabs"));
    }
    let hit = |r: &&Vec<&'static str>| if q.is_empty() { group.is_none_or(|g| r[1] == g.to_string()) } else { r[2].contains(&*q) || r[3].contains(&*q) };
    // only as many as a thumb scrolls past before searching; the rest wait behind their group
    let many = if q.is_empty() && group.is_none() { usize::MAX } else { 400 };
    let list: Vec<Node> = if q.is_empty() && group.is_none() {
        rows(4).iter().enumerate().flat_map(|(i, g)| {
            let i = i.to_string();
            [t("border-b border-line px-1 py-1.5 text-[10.5px] uppercase tracking-[0.16em] text-mute", g[0]), div("grid grid-cols-12 gap-1 pb-2", all.iter().filter(|r| r[1] == i).map(|r| cell(r[0], r[2])).collect::<Vec<_>>())]
        }).collect()
    } else {
        vec![div(GRID, all.iter().filter(hit).take(many).map(|r| cell(r[0], r[2])).collect::<Vec<_>>())]
    };
    out.push(div("max-h-[min(60dvh,480px)] overflow-y-auto", list).key(("emoji", group, q.len())));
    vec![div("flex w-full flex-col", out)]
}
