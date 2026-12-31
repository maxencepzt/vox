//! Relit le texte dicté avec un petit modèle de langue, sur l'ordinateur : hésitations, reprises, nombres, ponctuation.

use crate::cursor::Around;
use candle_core::{
    Device, Tensor,
    quantized::{gguf_file::Content, tokenizer::TokenizerFromGguf},
};
use candle_transformers::models::quantized_qwen3::ModelWeights;
use std::{error::Error, fs::File, path::Path};
use tokenizers::Tokenizer;

/// Langues que le modèle connaît. Il abîme les autres.
pub const LANGUAGES: [&str; 5] = ["fr", "en", "de", "es", "ru"];

/// shortcut: un texte plus long (environ 400 mots) n'est pas relu, il ferait attendre plusieurs secondes.
/// À découper par phrases si des dictées aussi longues deviennent courantes.
const LONGEST: usize = 600;

pub type Answer<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub struct Cleaner {
    model: ModelWeights,
    tokenizer: Tokenizer,
    end: u32,
}

impl Cleaner {
    pub fn load(path: &Path) -> Answer<Self> {
        let mut file = File::open(path)?;
        let content = Content::read(&mut file)?;
        let tokenizer = Tokenizer::from_gguf(&content)?;
        let end = tokenizer.token_to_id("<|endoftext|>").ok_or("modèle sans marque de fin")?;
        // Le processeur suffit : 0,1 seconde par phrase, autant qu'avec la carte graphique d'un Mac.
        Ok(Self { model: ModelWeights::from_gguf(content, &mut file, &Device::Cpu)?, tokenizer, end })
    }

    /// Le texte relu, prêt à suivre ce qui précède le curseur. Rien s'il vaut mieux garder l'original.
    pub fn clean(&mut self, text: &str, around: &Around) -> Answer<Option<String>> {
        let prompt = self.tokenizer.encode(prompt(text, around), false)?.get_ids().to_vec();
        if prompt.len() > LONGEST {
            return Ok(None);
        }
        self.model.clear_kv_cache();
        let mut written = Vec::new();
        let mut read = prompt.clone();
        // Une relecture raccourcit. Bien plus longue que l'original, c'est que le modèle divague.
        while written.len() <= prompt.len() {
            let offset = if written.is_empty() { 0 } else { prompt.len() + written.len() - 1 };
            let input = Tensor::new(read.as_slice(), &Device::Cpu)?.unsqueeze(0)?;
            let next = self.model.forward(&input, offset)?.squeeze(0)?.argmax(0)?.to_scalar::<u32>()?;
            if next == self.end {
                let text = self.tokenizer.decode(&written, true)?.trim().to_owned();
                return Ok(Some(text).filter(|text| !text.is_empty()));
            }
            written.push(next);
            read = vec![next];
        }
        Ok(None)
    }
}

/// Le format appris par le modèle : une ligne par information, puis « out: ».
fn prompt(text: &str, around: &Around) -> String {
    let (before, after) = around.sentence();
    let line = |name: &str, value: &str| {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() { String::new() } else { format!("{name}: {value}\n") }
    };
    format!("{}{}{}out:", line("before", before), line("after", after), line("text", text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(before: &str, after: &str) -> Around {
        Around { before: before.into(), after: after.into() }
    }

    #[test]
    fn the_prompt_only_holds_the_sentence_around_the_cursor() {
        assert_eq!(prompt("Relire.", &Around::default()), "text: Relire.\nout:");
        let mail = around("Salut,\nOn doit ", " avant midi\nÀ demain");
        assert_eq!(
            prompt("Relire\nle texte.", &mail),
            "before: On doit\nafter: avant midi\ntext: Relire le texte.\nout:"
        );
        assert_eq!(prompt("Relire.", &around("~/vox ❯ ", "")), "text: Relire.\nout:");
    }

    #[test]
    #[ignore = "demande le modèle : VOX_TEST_CLEANUP=chemin du .gguf"]
    fn hesitations_go_and_the_meaning_stays() {
        let mut cleaner = Cleaner::load(Path::new(&std::env::var("VOX_TEST_CLEANUP").unwrap())).unwrap();
        for (before, text, expected) in [
            (
                "",
                "Est-ce que tu peux me renvoyer le fichier avant midi?",
                "Est-ce que tu peux me renvoyer le fichier avant midi?",
            ),
            (
                "",
                "Je voulais te dire que quand on arrivera à la gare on pourra.",
                "Je voulais te dire que quand on arrivera à la gare, on pourra",
            ),
            (
                "",
                "Le rendez-vous est à quatorze heures trente, non pardon, quinze heures.",
                "Le rendez-vous est à 15 heures.",
            ),
            ("Je pense que", "Euh, tu as raison.", "tu as raison."),
            ("J'ai mangé avec", "Sophie et Marc hier soir.", "Sophie et Marc hier soir."),
            ("I think we should", "ship it today the tests are green", "ship it today. The tests are green."),
        ] {
            assert_eq!(cleaner.clean(text, &around(before, "")).unwrap().as_deref(), Some(expected));
        }
        assert_eq!(cleaner.clean("Euh.", &Around::default()).unwrap(), None);
    }
}
