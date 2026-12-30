//! Mots que l'utilisateur veut voir bien écrits, et remplacements.

use crate::settings::Replacement;
use crate::text::key;

/// Un mot dicté se découpe parfois en plusieurs : « spoken lit » pour Spokenly.
const MOST_PIECES: usize = 3;

/// Un mot sans sa ponctuation ni son article élidé : « l'Obsidian, » donne (« l' », « Obsidian », « , »).
fn split(token: &str, elision: bool) -> (&str, &str, &str) {
    let start = token.find(char::is_alphanumeric).unwrap_or(token.len());
    let end = token.char_indices().rev().find(|(_, c)| c.is_alphanumeric()).map_or(start, |(i, c)| i + c.len_utf8());
    let core = &token[start..end];
    let article = if elision {
        core.char_indices().find(|(i, c)| matches!(c, '\'' | '’') && *i <= 2).map_or(0, |(i, c)| i + c.len_utf8())
    } else {
        0
    };
    (&token[..start + article], &token[start + article..end], &token[end..])
}

/// Écarts tolérés pour un mot du dictionnaire. Les mots courts doivent tomber juste :
/// à une lettre près, presque tout ressemble à autre chose.
fn tolerance(length: usize) -> usize {
    if length < 6 { 0 } else { length / 4 }
}

/// Écart entre des mots entendus et un mot du dictionnaire, si c'est probablement le même.
fn distance(heard: &str, wanted: &str) -> Option<usize> {
    if heard == wanted {
        return Some(0);
    }
    // Un pluriel reste un pluriel.
    if heard.strip_suffix('s') == Some(wanted) {
        return None;
    }
    let limit = tolerance(wanted.chars().count());
    if limit == 0 || heard.chars().next() != wanted.chars().next() {
        return None;
    }
    Some(strsim::damerau_levenshtein(heard, wanted)).filter(|d| *d <= limit)
}

/// Remplace des suites de mots. `find` répond, pour les mots qui commencent là, combien en prendre et quoi écrire.
fn rewrite<'a>(text: &str, find: impl Fn(&[&str]) -> Option<(usize, bool, &'a str)>) -> String {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let (mut i, mut changed) = (0, false);
    while i < tokens.len() {
        if let Some((taken, elision, written)) = find(&tokens[i..]) {
            let (before, ..) = split(tokens[i], elision);
            let (.., after) = split(tokens[i + taken - 1], false);
            out.push(format!("{before}{written}{after}"));
            i += taken;
            changed = true;
        } else {
            out.push(tokens[i].to_owned());
            i += 1;
        }
    }
    if changed { out.join(" ") } else { text.to_owned() }
}

/// Colle les premiers mots en une clé, si aucune ponctuation ne les sépare.
fn join(tokens: &[&str], elision: bool) -> Option<String> {
    let last = tokens.len() - 1;
    let mut joined = String::new();
    for (i, token) in tokens.iter().enumerate() {
        let (before, core, after) = split(token, elision && i == 0);
        if core.is_empty() || (i > 0 && !before.is_empty()) || (i < last && !after.is_empty()) {
            return None;
        }
        joined += &key(core);
    }
    Some(joined)
}

pub fn correct(text: &str, words: &[String]) -> String {
    let wanted: Vec<(String, &str)> =
        words.iter().map(|w| (key(w), w.as_str())).filter(|(k, _)| !k.is_empty()).collect();
    rewrite(text, |tokens| {
        let mut best: Option<(usize, usize, bool, &str)> = None;
        for taken in 1..=MOST_PIECES.min(tokens.len()) {
            for elision in [false, true] {
                let Some(heard) = join(&tokens[..taken], elision) else { continue };
                for (key, word) in &wanted {
                    let found = distance(&heard, key);
                    if let Some(d) = found
                        && best.is_none_or(|(least, ..)| d < least)
                    {
                        best = Some((d, taken, elision, word));
                    }
                }
            }
        }
        best.map(|(_, taken, elision, word)| (taken, elision, word))
    })
}

pub fn replace(text: &str, replacements: &[Replacement]) -> String {
    let wanted: Vec<(usize, String, &str)> = replacements
        .iter()
        .map(|r| (r.from.split_whitespace().count(), key(&r.from), r.to.as_str()))
        .filter(|(_, key, _)| !key.is_empty())
        .collect();
    rewrite(text, |tokens| {
        // Le plus long d'abord : « point virgule » passe avant « point ».
        let matches = wanted.iter().filter_map(|(count, key, to)| {
            let first = tokens.get(..*count)?;
            [false, true].into_iter().find(|e| join(first, *e).as_ref() == Some(key)).map(|e| (*count, e, *to))
        });
        matches.max_by_key(|(count, ..)| *count)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(text: &str) -> String {
        let words = ["Spokenly", "Tauri", "whisper.cpp", "Parakeet", "Obsidian", "Notion", "Linear"];
        correct(text, &words.map(String::from))
    }

    #[test]
    fn a_misheard_word_is_written_as_in_the_dictionary() {
        assert_eq!(fixed("J'utilise spoken ly, avec paraquet."), "J'utilise Spokenly, avec Parakeet.");
        assert_eq!(fixed("Ouvre l'obsidienne et whisper cpp"), "Ouvre l'obsidienne et whisper.cpp");
        assert_eq!(fixed("C'est dans l'obsidian !"), "C'est dans l'Obsidian !");
        assert_eq!(fixed("(tauri)"), "(Tauri)");
    }

    #[test]
    fn ordinary_words_are_left_alone() {
        for text in
            ["Des notions de base.", "Il a tari la source", "On ligne tout", "Le lundi, on mange.\nPuis on part."]
        {
            assert_eq!(fixed(text), text);
        }
        assert_eq!(fixed("Spokenly a changé"), "Spokenly a changé");
    }

    #[test]
    fn replacements_match_whole_words_and_prefer_the_longest() {
        let rules = [("arobase", "@"), ("point", "."), ("point virgule", ";"), ("spoken lit", "Spokenly")]
            .map(|(from, to)| Replacement { from: from.into(), to: to.into() });
        assert_eq!(replace("Arobase puis point virgule, fin", &rules), "@ puis ;, fin");
        assert_eq!(replace("un pointeur, spoken lit.", &rules), "un pointeur, Spokenly.");
    }
}
