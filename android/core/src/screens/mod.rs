//! Every screen, and the small parts they share.
pub mod ask;
pub mod board;
pub mod chats;
pub mod dare;
pub mod door;
pub mod find;
pub mod games;
pub mod groups;
pub mod home;
pub mod me;
pub mod pair;
pub mod parts;
pub mod profile;
pub mod rooms;
pub mod services;
pub mod start;
pub mod talk;
pub mod words;

use crate::app::{App, Page, s};
use crate::ui::*;
use crate::{java, net};
use serde_json::{Value, json};

// ---- the main screens ----

/// what the people tab holds
pub const PLACES: [(&str, &str); 4] = [("/", "people"), ("/rooms", "rooms"), ("/board", "board"), ("/services", "services")];
pub fn is_root(p: &str) -> bool {
    ["/talk", "/chats", "/me"].contains(&p) || PLACES.iter().any(|x| x.0 == p)
}

// ---- which path is which screen ----

/// src/routes/+layout.server.ts: what a signed-out visitor may read
pub fn is_open(p: &str) -> bool {
    ["/", "/board", "/login", "/lock", "/rooms", "/whatsapp", "/find", "/talk", "/offline", "/services", "/contact", "/privacy", "/google"].contains(&p)
        || ["/p/", "/blog", "/~", "/@", "/d/", "/i/", "/m/"].iter().any(|x| p.starts_with(x))
}
/// a conversation owns the whole screen and scrolls inside itself
pub fn is_fit(p: &str) -> bool {
    p.strip_prefix("/chat/").or(p.strip_prefix("/@chat/")).or(p.strip_prefix("/~")).is_some_and(|x| !x.is_empty() && !x.contains('/'))
}
/// the site's own signposts: /app/…, /groups/…, /rooms/…
pub fn moved(p: &str) -> String {
    let p = match p.strip_prefix("/app") {
        Some("" | "/") => "/",
        None if p == "/find" || p.starts_with("/find?") => "/",
        None if p.starts_with("/?talk=") => "/talk?talk=1",
        Some(r) if r.starts_with('/') => r,
        _ => p,
    };
    match p.strip_prefix("/groups").or(p.strip_prefix("/rooms/")) {
        Some("" | "/") => "/rooms".into(),
        Some(r) => format!("/~{}", r.trim_start_matches('/')),
        None => p.into(),
    }
}
/// the screen for a path, and whether it needs its data from the server
pub fn make(a: &mut App, path: &str) -> Option<(Box<dyn Page>, bool)> {
    let p = path.split(['?', '#']).next().unwrap();
    Some(match p {
        "/" => (Box::new(find::Find::default()), true),
        "/talk" | "/chatbot" => (Box::new(home::Home::new(path)), true),
        _ if p.starts_with("/m/") => (Box::new(pair::Pair::default()), true),
        "/board" => (Box::new(board::Board::default()), true),
        "/services" => (Box::new(services::Services::new(path)), true),
        "/whatsapp" => (Box::new(groups::Groups::default()), true),
        "/contact" | "/privacy" | "/blog" => (Box::new(words::Words::open(a, path)), false),
        "/login" => (Box::new(door::Login::new(path)), false),
        "/lock" => (Box::new(door::Lock::default()), true),
        "/chats" => (Box::new(chats::Chats::default()), true),
        "/me" => (Box::new(me::Me::default()), true),
        "/rooms" => (Box::new(rooms::Rooms::default()), true),
        _ if p.starts_with("/blog/") && !p.contains('.') => (Box::new(words::Words::open(a, path)), false),
        _ if p.starts_with("/p/") => (Box::new(board::Thread::default()), true),
        _ if p.starts_with("/d/") => (Box::new(dare::Dare::default()), true),
        // doors that only lead on: the site says where to
        _ if p.starts_with("/user/") || p.starts_with("/i/") => (Box::new(words::Pass), true),
        _ if is_fit(p) => (Box::new(talk::Talk::new(path)), true),
        _ if p.starts_with("/@") && !p.starts_with("/@chat/") => (Box::new(profile::Profile::default()), true),
        _ => return None,
    })
}

/// once an account is on this phone: the live line and alerts
pub fn signed_in(a: &mut App) {
    net::ws_send(json!({ "type": "active", "on": true }), true);
    crate::alerts::sync(a);
    crate::alerts::nag(a);
}

/// news from the phone itself
pub fn said(a: &mut App, k: &str, v: &str) {
    match k {
        "link" => a.go(v),
        "place" => place(a, v),
        "yes" => {
            if let Some(f) = ASK.with(|a| a.borrow_mut().take()) {
                f(a);
            }
        }
        "when" => a.with::<talk::Talk>(None, |p, _| p.timed(v.parse().unwrap_or(0.0))),
        "push" => crate::alerts::signed_up(a, v),
        "call" if home::mic(a, v) => {}
        "call" | "eye" | "pip" | "seen" => crate::call::said(a, k, v),
        _ => {}
    }
    a.dirty = true;
}
pub fn prompts(a: &App) -> Vec<Node> {
    crate::alerts::prompt(a)
}

// ---- shared parts ----

/// the plain page sveltekit shows when a site draws none of its own
pub fn error(c: u16, m: &str) -> Node {
    div("flex min-h-[60vh] flex-col items-center justify-center gap-4", [
        div("flex items-center", [t("text-[48px] leading-none", c.to_string()), div("mx-4 h-10 w-px bg-line-2", []), t("text-[16px]", m.to_string())]),
        t("btn min-h-11", "back to red").go("/"),
    ])
}
pub fn offline() -> Node {
    div("flex flex-col items-center justify-center min-h-[60vh] p-8 text-center", [
        t("", "You're offline"),
        t("", "red can't reach the network right now. Your messages will send once you're back online."),
        t("btn mt-4", "try again").tap(|a| a.reload()),
    ])
}
fn legal(u: &str) -> bool {
    (3..=20).contains(&u.len()) && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
pub fn profile_url(name: &str, uid: &str) -> String {
    if legal(name) { format!("/@{name}") } else { format!("/user/{uid}") }
}
pub fn chat_url(name: &str, uid: &str) -> String {
    if legal(name) { format!("/@chat/{name}") } else { format!("/chat/{uid}") }
}
pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}
thread_local! {
    static PLACE: std::cell::RefCell<Option<Box<dyn FnOnce(&mut App, Option<(f64, f64)>)>>> = Default::default();
}
/// ask the phone where it is
pub fn locate(f: impl FnOnce(&mut App, Option<(f64, f64)>) + 'static) {
    PLACE.with(|p| *p.borrow_mut() = Some(Box::new(f)));
    java::up("locate", &[], &[]);
}
fn place(a: &mut App, v: &str) {
    let at = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    if let Some(f) = PLACE.with(|p| p.borrow_mut().take()) {
        f(a, at);
    }
}
/// a name for a spot, from the same service the site asks
pub fn name_place(at: (f64, f64), f: impl FnOnce(&mut App, Value) + Send + 'static) {
    let u = format!("https://api.bigdatacloud.net/data/reverse-geocode-client?latitude={}&longitude={}&localityLanguage=en", at.0, at.1);
    net::send("GET", u, net::Body::None, move |a, r| f(a, r.map_or(Value::Null, |r| r.json())));
}

// ---- time ----

fn local(ms: f64) -> libc::tm {
    let t = (ms / 1000.0) as libc::time_t;
    unsafe {
        let mut o = std::mem::zeroed();
        libc::localtime_r(&t, &mut o);
        o
    }
}
/// "9:41 pm"
pub fn clock(ms: f64) -> String {
    let t = local(ms);
    let h = t.tm_hour;
    format!("{}:{:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, t.tm_min, if h < 12 { "am" } else { "pm" })
}
/// 12/28/2026, as the browser writes a plain date
pub fn date(ms: f64) -> String {
    let t = local(ms);
    format!("{}/{}/{}", t.tm_mon + 1, t.tm_mday, t.tm_year + 1900)
}
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
pub fn day_label(ms: f64) -> String {
    let (a, b) = (local(ms), local(now()));
    let n = |ms: f64, t: &libc::tm| ((ms / 1000.0) as i64 + t.tm_gmtoff as i64).div_euclid(86_400);
    match n(now(), &b) - n(ms, &a) {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=6 => ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"][a.tm_wday as usize].into(),
        _ => format!("{} {}, {}", MONTHS[a.tm_mon as usize], a.tm_mday, a.tm_year + 1900),
    }
}

/// src/lib/time.ts ago()
pub fn ago(ms: f64) -> String {
    let m = ((now() - ms) / 60_000.0).floor() as i64;
    match m {
        ..1 => "just now".into(),
        1..60 => format!("{m}m"),
        60..1440 => format!("{}h", m / 60),
        1440..10080 => format!("{}d", m / 1440),
        _ => {
            let t = local(ms);
            format!("{} {}", MONTHS[t.tm_mon as usize], t.tm_mday)
        }
    }
}

type Yes = Box<dyn Fn(&mut App)>;
thread_local! {
    static ASK: std::cell::RefCell<Option<Yes>> = Default::default();
}
/// the phone's own yes-or-no box
pub fn confirm(q: &str, yes: impl Fn(&mut App) + 'static) {
    ASK.with(|a| *a.borrow_mut() = Some(Box::new(yes)));
    java::up("confirm", &[q], &[]);
}
