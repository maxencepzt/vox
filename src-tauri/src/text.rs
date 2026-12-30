//! Mesures sur le texte sorti du modèle.

pub fn count_words(text: &str) -> usize {
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_alone_is_not_a_word() {
        assert_eq!(count_words("Bon - on y va !"), 4);
    }
}
