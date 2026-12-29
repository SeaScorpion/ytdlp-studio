//! Rule-based tags and categories.
use crate::model::*;
use regex::RegexBuilder;

fn holds(c: &Condition, v: &Video) -> bool {
    let text = match c.field.as_str() {
        "title" => v.title.clone(),
        "description" => v.description.clone(),
        "channel" => v.channel.clone(),
        "playlist" => if v.source_kind == "playlist" { v.source_title.clone() } else { String::new() },
        "site" => v.site.clone(),
        "site_tags" => v.site_tags.join("\n"),
        "site_category" => v.site_category.clone(),
        "duration" => (v.duration / 60.0).to_string(),
        "media" => v.media.clone(),
        _ => return false,
    };
    let (a, b) = (text.to_lowercase(), c.value.trim().to_lowercase());
    if b.is_empty() {
        return false;
    }
    // "a, b" in a contains test means either word.
    let any = || b.split(',').map(str::trim).filter(|w| !w.is_empty()).any(|w| a.contains(w));
    match c.op.as_str() {
        "contains" => any(),
        "not_contains" => !any(),
        "equals" => a.lines().any(|l| l.trim() == b),
        "regex" => RegexBuilder::new(c.value.trim()).case_insensitive(true).build().map(|r| r.is_match(&text)).unwrap_or(false),
        "gt" => matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(x), Ok(y)) if x > y),
        "lt" => matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(x), Ok(y)) if x < y),
        _ => false,
    }
}

pub fn add_tag(tags: &mut Vec<String>, t: &str) {
    let t = t.trim();
    if !t.is_empty() && !tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
        tags.push(t.to_string());
    }
}

/// Adds tags from every matching rule. The first matching rule that names a
/// category sets it, unless one is already there. Returns true on change.
pub fn apply(rules: &[Rule], v: &mut Video) -> bool {
    let before = (v.tags.clone(), v.category.clone());
    let mut cat_set = !v.category.is_empty();
    for r in rules.iter().filter(|r| r.enabled && !r.conditions.is_empty()) {
        let hit = if r.matching == "any" { r.conditions.iter().any(|c| holds(c, v)) } else { r.conditions.iter().all(|c| holds(c, v)) };
        if !hit {
            continue;
        }
        r.tags.iter().for_each(|t| add_tag(&mut v.tags, t));
        if !cat_set && !r.category.trim().is_empty() {
            v.category = r.category.trim().into();
            cat_set = true;
        }
    }
    before != (v.tags.clone(), v.category.clone())
}
