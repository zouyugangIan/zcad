//! Literal text search. Preview and replacement use the same ranges in the
//! original UTF-8 string, never byte offsets from a case-converted copy.
use super::{EntityKind, Handle, Result, Session, Value, bad, bool_or, json, str_param, targets};
use std::{borrow::Cow, collections::HashSet, ops::Range};

pub(super) const SNIPPET_CONTEXT: usize = 18;
const MAX_GROWTH: usize = 32 * 1024 * 1024;

struct Search {
    needle: String,
    case: bool,
    whole: bool,
}

fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

impl Search {
    fn new(find: &str, case: bool, whole: bool) -> Self {
        Self { needle: if case { find.to_owned() } else { fold(find) }, case, whole }
    }

    fn visit(&self, text: &str, mut hit: impl FnMut(Range<usize>) -> Result<()>) -> Result<()> {
        if self.needle.is_empty() {
            return Ok(());
        }
        let hay = if self.case { Cow::Borrowed(text) } else { Cow::Owned(fold(text)) };
        // Matches are ordered. Walk the original characters at most once to
        // translate both endpoints, rejecting a partial expansion (e.g. İ).
        let mut orig = 0;
        let mut lower = 0;
        let direct = self.case || text.is_ascii();
        let mut boundary = |offset| {
            if direct {
                return Some(offset);
            }
            while lower < offset {
                let c = text[orig..].chars().next()?;
                lower += c.to_lowercase().map(char::len_utf8).sum::<usize>();
                orig += c.len_utf8();
            }
            (lower == offset).then_some(orig)
        };
        for (pos, _) in hay.match_indices(&self.needle) {
            let (Some(a), Some(b)) = (boundary(pos), boundary(pos + self.needle.len())) else { continue };
            let word = |c: char| c.is_alphanumeric() || c == '_';
            if self.whole && (text[..a].chars().next_back().is_some_and(word) || text[b..].chars().next().is_some_and(word)) {
                continue;
            }
            hit(a..b)?;
        }
        Ok(())
    }
}

fn snippet(text: &str, r: Range<usize>) -> (String, usize, usize) {
    let from = text[..r.start].char_indices().rev().nth(SNIPPET_CONTEXT - 1).map_or(0, |(n, _)| n);
    let end = text[r.end..].char_indices().nth(SNIPPET_CONTEXT).map_or(text.len(), |(n, _)| r.end + n);
    (text[from..end].to_owned(), text[from..r.start].chars().count(), text[r].chars().count())
}

// Skip formatting, fields, measurement placeholders and special characters.
// Do not flatten MTEXT and guess where formatting should be put back.
fn control_len(s: &str, rich: bool) -> usize {
    if s.starts_with("%<") {
        let mut depth = 1;
        let mut i = 2;
        while i < s.len() {
            if s[i..].starts_with("%<") {
                depth += 1;
                i += 2;
            } else if s[i..].starts_with(">%") {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    break;
                }
            } else {
                i += s[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
        return i;
    }
    if let Some(rest) = s.strip_prefix("%%") {
        let digits = rest.bytes().take(3).take_while(u8::is_ascii_digit).count();
        return 2 + if digits > 0 { digits } else { rest.chars().next().map_or(0, char::len_utf8) };
    }
    if s.starts_with("\\U+") && s.get(3..7).is_some_and(|v| v.bytes().all(|b| b.is_ascii_hexdigit())) {
        return 7;
    }
    if !rich {
        return 0;
    }
    if s.starts_with("<>") {
        return 2;
    }
    if s.starts_with(['{', '}']) {
        return 1;
    }
    let Some(rest) = s.strip_prefix('\\') else { return 0 };
    match rest.chars().next() {
        Some('A' | 'C' | 'c' | 'F' | 'f' | 'H' | 'p' | 'Q' | 'S' | 'T' | 'W') => s.find(';').map_or(s.len(), |i| i + 1),
        Some(c) => 1 + c.len_utf8(),
        None => 1,
    }
}

#[derive(Default)]
struct Hits {
    count: usize,
    first: Option<(String, usize, usize)>,
    changed: usize,
}

impl Hits {
    fn field(&mut self, text: &mut String, rich: bool, search: &Search, replacement: Option<&str>, budget: &mut usize) -> Result<()> {
        let mut output = String::new();
        let mut last = 0;
        let mut start = 0;
        let mut i = 0;
        while i <= text.len() {
            let skip = control_len(&text[i..], rich);
            if skip == 0 && i < text.len() {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            let run = &text[start..i];
            search.visit(run, |r| {
                self.count += 1;
                self.first.get_or_insert_with(|| snippet(run, r.clone()));
                if let Some(rep) = replacement
                    && rep != &run[r.clone()]
                {
                    *budget = budget
                        .checked_sub(rep.len().saturating_sub(r.len()))
                        .ok_or_else(|| bad("find", "Replacement is too large. Narrow the search."))?;
                    self.changed += 1;
                    output.push_str(&text[last..start + r.start]);
                    output.push_str(rep);
                    last = start + r.end;
                }
                Ok(())
            })?;
            if skip == 0 {
                break;
            }
            i += skip;
            start = i;
        }
        if last > 0 {
            output.push_str(&text[last..]);
            *text = output;
        }
        Ok(())
    }
}

pub(super) fn run_find(s: &mut Session, p: &Value) -> Result<Value> {
    let needle =
        str_param(p, "find").filter(|v| !v.is_empty() && v.len() <= 4096).ok_or_else(|| bad("find", "Enter text to find (up to 4096 bytes)."))?;
    let search = Search::new(needle, bool_or(p, "matchCase", false), bool_or(p, "wholeWord", false));
    let preview = bool_or(p, "preview", false);
    let replacement = str_param(p, "replace").filter(|_| !preview);
    if replacement.is_some_and(|r| r.len() > 4096 || r.contains(['\n', '\r', '\0'])) {
        return Err(bad("find", "Use a single line of replacement text (up to 4096 bytes)."));
    }
    let rich_rep = replacement.map(|r| r.replace('\\', "\\\\").replace('{', "\\{").replace('}', "\\}"));
    let types = p.get("types").and_then(Value::as_array);
    let offset = p["offset"].as_u64().unwrap_or(0) as usize;
    let limit = p["limit"].as_u64().map_or(usize::MAX, |n| n.min(500) as usize);
    let handles =
        if p.get("handles").is_some() || p.get("handle").is_some() { Some(targets(s, p)?.into_iter().collect::<HashSet<_>>()) } else { None };
    let selected = bool_or(p, "selectionOnly", false).then(|| s.selection().into_iter().collect::<HashSet<_>>());
    let d = s.state()?.query_doc();
    let store = d.space(&s.space()).ok_or_else(|| bad("find", "Missing editing space."))?;
    let mut found = Vec::new();
    let mut sel = Vec::new();
    let mut edits: Vec<(Handle, EntityKind)> = Vec::new();
    let (mut objects, mut total, mut locked_hits, mut changed) = (0usize, 0usize, 0usize, 0usize);
    let mut budget = MAX_GROWTH;
    for e in store.iter() {
        let h = e.handle;
        if !matches!(
            &e.kind,
            EntityKind::Text(_)
                | EntityKind::MText(_)
                | EntityKind::Insert(_)
                | EntityKind::Dimension(_)
                | EntityKind::MLeader(_)
                | EntityKind::Table(_)
        ) || handles.as_ref().is_some_and(|hs| !hs.contains(&h))
            || selected.as_ref().is_some_and(|hs| !hs.contains(&h))
            || types.is_some_and(|xs| !xs.iter().any(|v| v.as_str().is_some_and(|t| t.eq_ignore_ascii_case(e.kind.type_name()))))
            || !d.is_visible(e)
        {
            continue;
        }
        let locked = d.layer(&e.common.layer).is_some_and(|l| l.locked);
        let mut k = e.kind.clone();
        let mut hits = Hits::default();
        let mut apply = |t: &mut String, rich: bool| {
            let rep = if locked {
                None
            } else if rich {
                rich_rep.as_deref()
            } else {
                replacement
            };
            hits.field(t, rich, &search, rep, &mut budget)
        };
        match &mut k {
            EntityKind::Text(t) => apply(&mut t.value, false)?,
            EntityKind::MText(t) => apply(&mut t.contents, true)?,
            EntityKind::Insert(i) => {
                for a in &mut i.attribs {
                    if !a.invisible && !a.constant {
                        apply(&mut a.text.value, false)?;
                    }
                }
            }
            EntityKind::Dimension(dm) => apply(&mut dm.text, true)?,
            EntityKind::MLeader(m) => {
                if let Some(t) = &mut m.text {
                    apply(&mut t.contents, true)?;
                }
            }
            EntityKind::Table(t) => {
                for c in t.cells.iter_mut().flatten() {
                    if c.formula.is_none() {
                        apply(&mut c.text, true)?;
                    }
                }
            }
            _ => continue,
        }
        let Some((text, at, len)) = hits.first else { continue };
        if objects >= offset && found.len() < limit {
            found.push(json!({"handle":h.hex(), "type":e.kind.type_name(), "layer":e.common.layer,
                "count":hits.count,"snippet":text,"hit":at,"hitLen":len,"locked":locked}));
        }
        objects += 1;
        total += hits.count;
        if locked {
            locked_hits += hits.count;
        } else if hits.changed > 0 {
            changed += hits.changed;
            edits.push((h, k));
        } else if replacement.is_none() && !preview {
            sel.push(h);
        }
    }
    let n = edits.len();
    if !edits.is_empty() {
        let doc = s.doc_mut()?;
        for (h, k) in edits {
            doc.modify_entity(h, |e| {
                e.kind = k;
                if let EntityKind::Dimension(dm) = &mut e.kind {
                    dm.block = None;
                }
            })?;
        }
    } else if replacement.is_none() && !preview {
        s.set_selection(sel);
    }
    let message = if replacement.is_some() {
        format!("{changed} replacement(s) in {n} object(s)")
    } else {
        format!("{total} match(es) in {objects} object(s)")
    };
    Ok(json!({"matches":found,"total":total,"objects":objects,"locked":locked_hits,"changed":changed,"message":message}))
}

#[cfg(test)]
pub(super) fn replace_in(text: &str, find: &str, rep: &str, case: bool, whole: bool) -> (String, usize) {
    let mut hits = Hits::default();
    let mut value = text.to_owned();
    let mut budget = MAX_GROWTH;
    hits.field(&mut value, false, &Search::new(find, case, whole), Some(rep), &mut budget).unwrap();
    (value, hits.count)
}
#[cfg(test)]
pub(super) fn snippet_at(text: &str, find: &str, case: bool, whole: bool) -> Option<(String, usize, usize)> {
    let mut hits = Hits::default();
    let mut budget = MAX_GROWTH;
    hits.field(&mut text.to_owned(), false, &Search::new(find, case, whole), None, &mut budget).unwrap();
    hits.first
}
