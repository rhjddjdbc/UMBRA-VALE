//! Languages: English, German, Russian and Spanish.
//!
//! English is the source: every text is written in English where it is used
//! in the code. The other languages are catalogs in `lang/`:
//!
//! * `lang/en.txt` numbers every English text: `ID text`.
//! * `lang/de.txt`, `lang/ru.txt`, `lang/es.txt` give the translation for
//!   each number: `ID text`.
//!
//! A text with `{}` in it is a template. A message made from one
//! (`format!("You strike the {}.", name)`) is recognized at run time, the
//! pieces that were put into it are translated on their own (names are texts
//! too) and set into the translated template. A translated template may
//! refer to the pieces by number (`{1}`, `{2}`), and may ask for a grammatical
//! form of a name (`{1:acc}`); the forms are extra lines in the language's
//! file: `@shade|acc = ...`. That is how German, Russian and Spanish get their
//! articles and cases right without the English needing any. A form written
//! with a capital (`{1:Nom}`) is the same form, begun with a capital letter,
//! for the start of a sentence; `{1:^}` is the plain name with a capital.
//! A piece that is a list ("a, b, c") is translated name by name.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    En,
    De,
    Ru,
    Es,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::De, Lang::Ru, Lang::Es];

    /// The name of the language, in the language.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "ENGLISH",
            Lang::De => "DEUTSCH",
            Lang::Ru => "РУССКИЙ",
            Lang::Es => "ESPAÑOL",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::De => "de",
            Lang::Ru => "ru",
            Lang::Es => "es",
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        let s = s.trim().to_ascii_lowercase();
        Lang::ALL.iter().copied().find(|l| s.starts_with(l.code()))
    }

    /// The language the system is set to, if it is one of ours.
    pub fn from_env() -> Lang {
        for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                if v.is_empty() || v == "C" || v.starts_with("C.") || v == "POSIX" {
                    continue;
                }
                return Lang::parse(&v).unwrap_or(Lang::En);
            }
        }
        Lang::En
    }

    pub fn next(self) -> Lang {
        let k = Lang::ALL.iter().position(|&l| l == self).unwrap_or(0);
        Lang::ALL[(k + 1) % Lang::ALL.len()]
    }
}

const EN: &str = include_str!("../lang/en.txt");
const DE: &str = include_str!("../lang/de.txt");
const RU: &str = include_str!("../lang/ru.txt");
const ES: &str = include_str!("../lang/es.txt");

pub struct Catalog {
    #[cfg_attr(not(test), allow(dead_code))]
    pub lang: Lang,
    /// English text -> translation
    pub exact: HashMap<&'static str, &'static str>,
    /// lower-case English -> the English text (names are sometimes written
    /// in lower case in the middle of a sentence)
    pub lower: HashMap<String, &'static str>,
    /// "english name|form" -> the name in that form
    pub forms: HashMap<String, &'static str>,
    /// templates: the English pieces around each `{}`, and the translation
    pub templates: Vec<(Vec<&'static str>, &'static str)>,
}

/// `ID text` lines (and `@key|form = text` lines) of a catalog file.
fn lines(file: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    file.lines().filter_map(|l| {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if l.is_empty() || l.starts_with('#') {
            return None;
        }
        if let Some(rest) = l.strip_prefix('@') {
            let (k, v) = rest.split_once(" = ")?;
            return Some((k, v));
        }
        let (id, text) = l.split_once(' ')?;
        if id.chars().all(|c| c.is_ascii_digit()) {
            Some((id, text))
        } else {
            None
        }
    })
}

/// The English texts by number.
pub fn english() -> &'static HashMap<&'static str, &'static str> {
    static E: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    E.get_or_init(|| lines(EN).collect())
}

pub fn catalog(lang: Lang) -> Option<&'static Catalog> {
    static C: OnceLock<[Catalog; 3]> = OnceLock::new();
    let all = C.get_or_init(|| {
        [
            build(DE, Lang::De),
            build(RU, Lang::Ru),
            build(ES, Lang::Es),
        ]
    });
    match lang {
        Lang::En => None,
        Lang::De => Some(&all[0]),
        Lang::Ru => Some(&all[1]),
        Lang::Es => Some(&all[2]),
    }
}

fn build(file: &'static str, lang: Lang) -> Catalog {
    let en = english();
    let mut exact = HashMap::new();
    let mut lower = HashMap::new();
    let mut forms = HashMap::new();
    let mut templates = Vec::new();
    for (k, v) in lines(file) {
        if let Some(src) = en.get(k) {
            exact.insert(*src, v);
            lower.insert(src.to_lowercase(), *src);
            if src.contains("{}") {
                templates.push((src.split("{}").collect::<Vec<_>>(), v));
            }
        } else if k.contains('|') {
            forms.insert(k.to_string(), v);
        }
    }
    // the most specific templates first
    templates.sort_by_key(|(p, _): &(Vec<&str>, &str)| {
        std::cmp::Reverse(p.iter().map(|x| x.len()).sum::<usize>())
    });
    Catalog {
        lang,
        exact,
        lower,
        forms,
        templates,
    }
}

/// The pieces a template was filled with, if `s` was made from it.
fn fill_of(pieces: &[&str], s: &str) -> Option<Vec<String>> {
    let mut rest = s.strip_prefix(pieces[0])?;
    let mut args = Vec::new();
    let n = pieces.len();
    for (k, p) in pieces.iter().enumerate().skip(1) {
        if k == n - 1 {
            let a = rest.strip_suffix(p)?;
            args.push(a.to_string());
            rest = "";
        } else {
            if p.is_empty() {
                return None;
            }
            let i = rest.find(p)?;
            args.push(rest[..i].to_string());
            rest = &rest[i + p.len()..];
        }
    }
    if rest.is_empty() && args.iter().all(|a| !a.is_empty()) {
        Some(args)
    } else {
        None
    }
}

/// Put the pieces into a translated template: `{}` takes them in order,
/// `{2}` takes the second, `{2:acc}` the second in its accusative form.
fn place(c: &Catalog, template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let j = match after.find('}') {
            Some(j) => j,
            None => {
                out.push_str(&rest[i..]);
                return out;
            }
        };
        let spec = &after[..j];
        let (idx, form) = if spec.is_empty() {
            next += 1;
            (next - 1, None)
        } else {
            let (n, f) = match spec.split_once(':') {
                Some((n, f)) => (n, Some(f)),
                None => (spec, None),
            };
            (n.parse::<usize>().unwrap_or(1).saturating_sub(1), f)
        };
        let arg = args.get(idx).map(|s| s.as_str()).unwrap_or("");
        out.push_str(&piece(c, arg, form));
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

/// One piece of a filled template, translated (in a form, if asked).
fn piece(c: &Catalog, arg: &str, form: Option<&str>) -> String {
    let key: &str = if c.exact.contains_key(arg) {
        arg
    } else {
        c.lower.get(&arg.to_lowercase()).copied().unwrap_or(arg)
    };
    // a list of names: each name on its own
    if !c.exact.contains_key(key) && arg.contains(", ") {
        return arg
            .split(", ")
            .map(|a| piece(c, a, form))
            .collect::<Vec<_>>()
            .join(", ");
    }
    // `{1:^}`: the name as it is, begun with a capital
    if form == Some("^") {
        return capitalize(&piece(c, arg, None));
    }
    if let Some(f) = form {
        let capital = f.chars().next().is_some_and(|ch| ch.is_uppercase());
        let f = f.to_lowercase();
        let found = c
            .forms
            .get(&format!("{}|{}", key, f))
            .map(|v| v.to_string());
        #[cfg(test)]
        if found.is_none() && arg.chars().any(|ch| ch.is_alphabetic()) {
            missed_form(c.lang, key, &f);
        }
        let v = found.unwrap_or_else(|| piece(c, arg, None));
        return if capital { capitalize(&v) } else { v };
    }
    match c.exact.get(key) {
        Some(v) => v.to_string(),
        None => arg.to_string(),
    }
}

/// The text begun with a capital letter.
pub fn capitalize(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().chain(ch).collect(),
        None => String::new(),
    }
}

/// Translate a text that is shown to the player.
pub fn tr(lang: Lang, s: &str) -> String {
    let c = match catalog(lang) {
        Some(c) => c,
        None => {
            #[cfg(test)]
            if !known(s) {
                missed(Lang::En, s);
            }
            return s.to_string();
        }
    };
    if let Some(v) = c.exact.get(s) {
        return v.to_string();
    }
    for (pieces, t) in c.templates.iter() {
        if let Some(args) = fill_of(pieces, s) {
            return place(c, t, &args);
        }
    }
    #[cfg(test)]
    missed(lang, s);
    s.to_string()
}

/// How many characters wide a text is on screen.
pub fn width(s: &str) -> i32 {
    s.chars().count() as i32
}

/// The first `n` characters of a text.
pub fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// Texts the tests found with no translation (see tests.rs). Each test runs
// in its own thread, so each test sees only what it missed itself. In
// English, a text is "missed" when the English catalog does not know it.
#[cfg(test)]
thread_local! {
    pub static MISSED: std::cell::RefCell<Vec<(Lang, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn missed(lang: Lang, s: &str) {
    // numbers, names of nothing and empty strings need no translation
    if !s.chars().any(|c| c.is_alphabetic()) {
        return;
    }
    if let Ok(path) = std::env::var("UMBRA_MISSED") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{}\t{}", lang.code(), s.replace('\n', "\\n"));
        }
    }
    MISSED.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() < 5000 {
            m.push((lang, s.to_string()));
        }
    });
}

#[cfg(test)]
fn missed_form(lang: Lang, name: &str, form: &str) {
    missed(lang, &format!("@{}|{}", name, form));
}

/// Is an English text in the English catalog (as it is, or made from a
/// template)?
#[cfg(test)]
pub fn known(s: &str) -> bool {
    static T: OnceLock<Vec<Vec<&'static str>>> = OnceLock::new();
    static V: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new();
    let en = english();
    if V.get_or_init(|| en.values().copied().collect()).contains(s) {
        return true;
    }
    let ts = T.get_or_init(|| {
        en.values()
            .filter(|v| v.contains("{}"))
            .map(|v| v.split("{}").collect())
            .collect()
    });
    ts.iter().any(|p| fill_of(p, s).is_some())
}
