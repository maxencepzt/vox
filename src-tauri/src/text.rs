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

/// Les langues que Vox doit reconnaître : leur code, leurs lettres en plus de a-z, et des mots très courants
/// que les autres n'ont pas (ni « la », ni « que », ni « il »). La dernière ligne regroupe toutes les autres.
const LANGUAGES: [(&str, &str, &str); 6] = [
    (
        "fr",
        "àâæçéèêëîïôœùûüÿ",
        " je elle nous vous ils elles les une des du et est qui pas pour dans cette ces ça sur avec mon mes ton tes \
        ses au aux où mais donc alors quand comme très bien oui ai sont suis était être avoir fait faire peux peut veux \
        viens va merci bonjour salut quoi comment pourquoi quel quelle regarde vu j qu ",
    ),
    (
        "en",
        "",
        " the i you he she it we they is are was were be to of and that this for with not don do does did have has can \
        could would will my your our what when where how why if there here yes hello thanks please ",
    ),
    (
        "de",
        "äöüß",
        " der die das und ich du ist nicht ein eine wo mir zu den dem es wir sie auf mit für was wie auch noch kann \
        kannst bist habe hast sind wird aber wenn danke bitte ",
    ),
    (
        "es",
        "áéíñóúü¿¡",
        " el los las hay qué por para del está cómo y una con pero muy yo mi nos muchas gracias hola dónde \
        cuándo quieres puedes tengo es son ",
    ),
    (
        "ru",
        "абвгдеёжзийклмнопрстуфхцчшщъыьэюя",
        " и в не на я что это ты мы где он она как мне все так его но да вы за бы по только меня было ещё нет ",
    ),
    (
        "",
        "",
        " è di che gli lo ti sono ho hai ha della nel per ci cosa dove sei puoi bello questo una con mi o os do da é \
        não uma em um com meu você este să în nu cu pe unde ești faci het de een van ik dat niet waar ben is \
        är det och jag inte var kan till mig er jeg hvor til hur ei ja todella olet olen mitä see sa kas az egy hol vagy ez \
        nem si je to mi kde kje gdje kur ir esi tas tai jest nie czy jak int din hija jien li ти де що къде си ",
    ),
];

/// Le code d'une langue de la liste, ou rien. Un modèle suit la langue parlée, pas forcément celle des réglages :
/// `setting` ne sert qu'à trancher une phrase trop courte.
pub fn language(text: &str, setting: Option<&str>) -> Option<&'static str> {
    let text = text.to_lowercase();
    // Un mot courant compte pour sa langue, une lettre qu'elle n'a pas compte contre elle.
    let score = |(code, letters, words): &(&str, &str, &str)| {
        let foreign = |c: char| !c.is_ascii() && c.is_alphabetic() && !letters.contains(c);
        let score = text.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()).map(|word| {
            i32::from(words.contains(&format!(" {word} "))) - i32::from(!code.is_empty() && word.contains(foreign))
        });
        score.sum::<i32>() - i32::from(*code != "es" && !code.is_empty() && text.contains(['¿', '¡']))
    };
    let scores = LANGUAGES.map(|language| (language.0, score(&language)));
    let best = scores.iter().map(|(_, score)| *score).max()?;
    let mut tied = scores.iter().filter(|(_, score)| *score == best).map(|(code, _)| *code);
    let found =
        tied.clone().find(|code| setting == Some(*code)).or_else(|| tied.next().filter(|_| tied.next().is_none()));
    found.filter(|code| !code.is_empty())
}

/// Écrit la ponctuation comme il faut. Les modèles suivent l'usage de chaque langue (« ¿Vienes? »),
/// sauf en français, où ils collent tout : « Tu viens? ».
/// L'espace est insécable, pour que le signe ne passe pas seul à la ligne.
pub fn punctuate(text: &str, french: bool) -> String {
    let text = text.replace("...", "…");
    if !french {
        return text;
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        // Ni « 10:30 », ni « https://».
        let ends = chars.peek().is_none_or(|next| !next.is_alphanumeric() && !matches!(next, '/' | ':'));
        if matches!(c, '?' | '!' | ':' | ';') && ends {
            let kept = out.trim_end_matches([' ', NO_BREAK]).len();
            if out[..kept].ends_with(|last: char| last.is_alphanumeric() || matches!(last, '»' | ')' | '"' | '%' | '…'))
            {
                out.truncate(kept);
                out.push(NO_BREAK);
            }
        }
        out.push(c);
    }
    out
}

pub const NO_BREAK: char = '\u{a0}';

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
    fn french_is_told_from_the_other_languages_whatever_the_settings() {
        for text in [
            "Est-ce que tu peux me renvoyer le fichier?",
            "Il y a deux choses à faire: relire le texte.",
            "Merge la pull request sur develop, ok?",
            "Alors, on y va?",
        ] {
            assert!(language(text, Some("en")) == Some("fr"), "{text}");
        }
        for text in [
            "Can you send me the file before noon?",
            "Il libro che hai preso è bello?",
            "¿Puedes enviarme la carta que tienes?",
            "Podes enviar meu ficheiro antes do meio-dia?",
            "Poți să-mi trimiți fișierul?",
            "Kannst du mir die Datei schicken?",
            "Kun je me het bestand sturen?",
            "Kan du skicka filen till mig?",
            "Hvor er du nu?",
            "Missä sinä olet nyt?",
            "Kas sa saad mulle faili saata?",
            "Hol vagy most?",
            "Czy możesz mi wysłać plik?",
            "Můžeš mi poslat soubor?",
            "Môžeš mi poslať súbor?",
            "Mi lahko pošlješ datoteko?",
            "Gdje si sada?",
            "Ar gali atsiųsti man failą?",
            "Vai vari man atsūtīt failu?",
            "Din hija l-aħbar?",
            "Πού είσαι τώρα?",
            "Къде си сега?",
            "Где ты сейчас?",
            "Де ти зараз?",
        ] {
            assert!(language(text, Some("fr")) != Some("fr"), "{text}");
        }
        assert_eq!(language("Incroyable!", Some("fr")), Some("fr"));
        assert_eq!(language("Incroyable!", None), None);
    }

    #[test]
    fn french_marks_get_a_space_that_does_not_break() {
        let french = |text| punctuate(text, true).replace(NO_BREAK, "_");
        assert_eq!(french("Tu viens? Oui! Deux choses: un; deux."), "Tu viens_? Oui_! Deux choses_: un_; deux.");
        assert_eq!(french("Quoi?! Tu viens ? « Ah » !"), "Quoi_?! Tu viens_? « Ah »_!");
        assert_eq!(french("À 10:30 sur https://vox.fr/?a=b ..."), "À 10:30 sur https://vox.fr/?a=b …");
        assert_eq!(punctuate("Really? I don't know...", false), "Really? I don't know…");
    }

    #[test]
    fn punctuation_alone_is_not_a_word() {
        assert_eq!(count_words("Bon - on y va !"), 4);
    }
}
