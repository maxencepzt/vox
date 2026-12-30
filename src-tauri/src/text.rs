//! Nettoyage du texte sorti du modèle.

/// Plus longue suite de mots reconnue comme une boucle.
const LONGEST_LOOP: usize = 40;

/// Un mot réduit à ses lettres et chiffres, en minuscules, pour comparer.
pub fn key(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Nombre de répétitions à partir duquel une suite de `length` mots est une boucle du modèle.
/// Les suites courtes demandent plus de preuves : « très très très bien » se dit vraiment.
fn threshold(length: usize) -> usize {
    match length {
        1 => 6,
        2 => 4,
        _ => 3,
    }
}

/// Retire les boucles d'un modèle qui répète la même suite de mots.
/// Répond le texte et le nombre de répétitions retirées.
pub fn collapse_loops(text: &str) -> (String, usize) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let keys: Vec<String> = words.iter().map(|w| key(w)).collect();
    let mut kept: Vec<&str> = Vec::with_capacity(words.len());
    let (mut i, mut removed) = (0, 0);
    while i < words.len() {
        let found = (1..=LONGEST_LOOP.min((words.len() - i) / 3)).find_map(|length| {
            let pattern = &keys[i..i + length];
            let times = keys[i..].chunks_exact(length).take_while(|chunk| *chunk == pattern).count();
            (times >= threshold(length)).then_some((length, times))
        });
        if let Some((length, times)) = found {
            // Garde le dernier passage : sa ponctuation est celle qui s'enchaîne avec la suite.
            i += length * (times - 1);
            kept.extend(&words[i..i + length]);
            i += length;
            removed += times - 1;
        } else {
            kept.push(words[i]);
            i += 1;
        }
    }
    // Sans boucle, le texte garde ses retours à la ligne.
    if removed == 0 { (text.to_owned(), 0) } else { (kept.join(" "), removed) }
}

pub fn count_words(text: &str) -> usize {
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

/// Tics de langage comptés sur l'accueil.
const FILLERS: [&str; 8] = ["euh", "du coup", "en fait", "genre", "voilà", "bref", "en gros", "tu vois"];

/// Les tics présents dans un texte, et combien de fois.
pub fn fillers(text: &str) -> Vec<(&'static str, u32)> {
    let keys: Vec<String> = text.split_whitespace().map(key).filter(|k| !k.is_empty()).collect();
    let count = |filler: &str| {
        let pattern: Vec<&str> = filler.split(' ').collect();
        keys.windows(pattern.len()).filter(|w| *w == pattern).count() as u32
    };
    FILLERS.iter().map(|f| (*f, count(f))).filter(|(_, n)| *n > 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fillers_are_counted_as_whole_words() {
        let text = "Euh, du coup on part. Du coup, voilà ! Le coup du genre humain, général.";
        assert_eq!(fillers(text), [("euh", 1), ("du coup", 2), ("genre", 1), ("voilà", 1)]);
    }

    #[test]
    fn a_looping_sentence_is_kept_once() {
        let text = format!("Je veux une app de dictée, {}Merci.", "ça s'écrit Spokenly, ".repeat(14));
        let expected = "Je veux une app de dictée, ça s'écrit Spokenly, Merci.";
        assert_eq!(collapse_loops(&text), (expected.into(), 13));
    }

    #[test]
    fn a_loop_cut_in_the_middle_is_collapsed_too() {
        let (text, removed) = collapse_loops("On y va. On y va. On y va. On y va. On y");
        assert_eq!((text.as_str(), removed), ("On y va. On y", 3));
    }

    #[test]
    fn natural_repetitions_are_kept() {
        for text in ["C'est très très très bien.", "Non, non, non, pas ça.", "Un deux un deux test.", ""] {
            assert_eq!(collapse_loops(text), (text.into(), 0));
        }
    }

    #[test]
    fn punctuation_alone_is_not_a_word() {
        assert_eq!(count_words("Bon - on y va !"), 4);
    }
}
