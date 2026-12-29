//! The rules of truth or dare that a screen needs: src/lib/tod.ts. The server runs the game.
use crate::app::s;
use serde_json::Value;

pub const RULES: [&str; 4] = ["9 lives. 9 rounds. hotter every round.", "they pick 🔵 or 🔴 for you. you pick truth or dare.", "open it: 90 seconds. no edits.", "skip any card, you lose a life."];
pub const OPEN_MS: f64 = 90_000.0;
pub const TURNS: i64 = 18;
pub const FORFEIT: i64 = 19;
pub const ANSWER_MAX: i32 = 1800;

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
pub fn dot(c: &Value) -> &'static str {
    match c.as_str() { Some("b") => "🔵", Some("r") => "🔴", _ => "" }
}
pub fn emoji(e: &Value) -> &'static str {
    match int(e) { 1 => "😂", 2 => "🔥", 3 => "😳", _ => "" }
}
pub fn rule(r: &str) -> &'static str {
    match r { "e" => "no letter e", "w" => "5 words max", "u" => "all caps", _ => "end with a question mark" }
}
pub fn keeps(rule: &str, text: &str) -> bool {
    match rule {
        "e" => !text.contains(['e', 'E']),
        "w" => text.split_whitespace().count() <= 5,
        "u" => text == text.to_uppercase(),
        _ => text.trim().ends_with('?'),
    }
}
pub fn round(n: i64) -> i64 {
    ((n + 1) / 2).min(9)
}
pub fn heat(l: i64) -> &'static str {
    match l { ..=3 => "warm", 4..=6 => "close", _ => "deep" }
}
/// c a colour is due, h an answer to why, r a reaction, k truth or dare, a the answer
pub fn step(g: &Value) -> char {
    let (n, t) = (int(&g["n"]), int(&g["t"]) as usize);
    let card = if g["q"].is_object() { 'a' } else { 'k' };
    match s(g, "s") {
        "o" => if g["c"].is_null() { 'c' } else { card },
        "p" => {
            let (mine, theirs) = (&g["h"][t], &g["h"][1 - t]);
            if n <= TURNS && g["c"].is_null() { 'c' }
            else if mine["r"] == 2 && mine["w"].is_null() { 'h' }
            else if theirs["r"] == 0 { 'r' }
            else if n > TURNS { ' ' }
            else { card }
        }
        _ => ' ',
    }
}
/// whose move it is
pub fn actor(g: &Value) -> Option<usize> {
    let t = int(&g["t"]) as usize;
    match step(g) { ' ' => None, 'c' => Some(1 - t), _ => Some(t) }
}
pub fn streak_days(k: &Value, now: f64) -> i64 {
    if k.is_null() {
        return 0;
    }
    let (day, d) = ((now / 86_400_000.0) as i64, int(&k["d"]));
    if d >= day - 1 || (d == day - 2 && day - 1 - int(&k["f"]) >= 7) { int(&k["n"]) } else { 0 }
}
fn nerve_pct(n: &Value) -> Option<i64> {
    let w = s(n, "w");
    (w.len() >= 10).then(|| (100.0 * w.bytes().filter(|c| *c == b'a').count() as f64 / w.len() as f64).round() as i64)
}
pub fn nerve_line(n: &Value) -> String {
    format!("nerve {} · {} cards", nerve_pct(n).map_or("new".into(), |p| format!("{p}%")), int(&n["n"]))
}
pub fn result_line(g: &Value, me: usize, link: &str, nerve: &Value) -> String {
    let past = |p: usize| g["g"][p].as_str().unwrap_or("");
    let dots: String = past(me).chars().map(|c| match c { 'k' => '⚫', 'b' => '🔵', _ => '🔴' }).collect();
    let pct = nerve_pct(nerve).map_or(String::new(), |p| format!(" · nerve {p}%"));
    format!("tod {}–{} · round {} · {dots}{pct} · {link}", g["l"][me], g["l"][1 - me], past(0).len().max(past(1).len()))
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;
    #[test]
    fn steps() {
        let mut g = json!({ "s": "p", "n": 1, "t": 0, "c": null, "q": null, "h": [null, null] });
        assert_eq!((step(&g), actor(&g)), ('c', Some(1)));
        g["c"] = "b".into();
        assert_eq!((step(&g), actor(&g)), ('k', Some(0)));
        g["q"] = json!({ "k": "t" });
        assert_eq!(step(&g), 'a');
        g["h"][1] = json!({ "r": 0, "w": null });
        assert_eq!(step(&g), 'r');
        g["h"][0] = json!({ "r": 2, "w": null });
        assert_eq!(step(&g), 'h');
        g["s"] = "f".into();
        assert_eq!((step(&g), actor(&g)), (' ', None));
    }
    #[test]
    fn lines() {
        assert_eq!((round(1), round(2), round(3), round(18), round(19)), (1, 1, 2, 9, 9));
        assert_eq!(nerve_line(&Value::Null), "nerve new · 0 cards");
        assert_eq!(nerve_line(&json!({ "w": "aaaaaaaaas", "n": 12 })), "nerve 90% · 12 cards");
        assert_eq!(result_line(&json!({ "l": [3, 0], "g": ["brk", "bb"] }), 0, "x", &Value::Null), "tod 3–0 · round 3 · 🔵🔴⚫ · x");
        assert!(keeps("u", "HI 5") && !keeps("e", "Eh") && !keeps("w", "a b c d e f") && keeps("q", "ok? "));
    }
}
