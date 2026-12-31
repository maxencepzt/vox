//! Adapte le texte dicté à ce qui entoure déjà le curseur.

use crate::text::key;

/// Le texte de part et d'autre du curseur. Il sert à cette dictée seulement, et n'est ni gardé ni enregistré.
#[derive(Default)]
pub struct Around {
    pub before: String,
    pub after: String,
}

impl Around {
    /// La ligne du curseur. Une ligne vide commence une nouvelle phrase, quoi qu'il y ait au-dessus.
    fn line(&self) -> (&str, &str) {
        (self.before.rsplit('\n').next().unwrap_or_default(), self.after.split('\n').next().unwrap_or_default())
    }

    /// Pareil, sans l'invite d'un terminal : « ~/vox ❯ » n'est pas un début de phrase.
    pub fn sentence(&self) -> (&str, &str) {
        let (before, after) = self.line();
        let written = |c: char| c.is_alphanumeric() || ",;:.?!…'’\"»)".contains(c);
        (if before.trim_end().ends_with(written) { before } else { "" }, after)
    }
}

/// Continue la phrase commencée avant le curseur : pas de majuscule, une espace si elle manque,
/// et pas de point final si la phrase se poursuit après. `words` garde toujours son écriture.
pub fn fit(text: &str, around: &Around, words: &[String]) -> String {
    let (before, after) = around.line();
    // Une lettre, un chiffre ou une virgule : la phrase est en cours. Ni « . », ni l'invite d'un terminal (« % », « ❯ »).
    let continues = before.trim_end().ends_with(|c: char| c.is_alphanumeric() || matches!(c, ',' | ';' | '\'' | '’'));
    let mut out = if continues { lower_first(text, words) } else { text.to_owned() };

    if after.trim_start().starts_with(|c: char| c.is_lowercase() || matches!(c, ',' | ';' | ':' | '.' | '?' | '!')) {
        out.truncate(out.strip_suffix('.').map_or(out.len(), str::len));
    }
    space(&out, around)
}

/// Ajoute les espaces qui manquent entre le texte et ce qui l'entoure.
pub fn space(text: &str, around: &Around) -> String {
    let (before, after) = around.line();
    let mut out = text.to_owned();
    let word = |c: char| c.is_alphanumeric();
    if out.starts_with(word)
        && before.ends_with(|c: char| {
            c.is_alphanumeric() || matches!(c, ',' | ';' | ':' | '.' | '?' | '!' | '…' | ')' | '»')
        })
    {
        out.insert(0, ' ');
    }
    if after.starts_with(word) {
        out.push(' ');
    }
    out
}

/// shortcut: un prénom en tête de dictée perd sa majuscule au milieu d'une phrase, sauf s'il est dans
/// le dictionnaire. Le modèle de relecture saura faire la différence.
fn lower_first(text: &str, words: &[String]) -> String {
    let first = text.split_whitespace().next().unwrap_or_default();
    // « J'arrive », « L'Obsidian » : seule la lettre élidée compte.
    let start = first.split(['\'', '’']).next().unwrap_or_default();
    let kept = start == "I"
        || start.chars().skip(1).any(char::is_uppercase)
        || words.iter().any(|word| key(word) == key(first));
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if !kept => c.to_lowercase().chain(chars).collect(),
        _ => text.to_owned(),
    }
}

/// Ce qu'on lit de chaque côté, en unités UTF-16 : de quoi voir la phrase en cours.
#[cfg(target_os = "macos")]
const REACH: isize = 200;

#[cfg(target_os = "macos")]
mod mac {
    use super::{Around, REACH};
    use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
    use objc2_core_foundation::{CFBoolean, CFRange, CFRetained, CFString, CFType};
    use std::ptr::{NonNull, null};

    fn front() -> Option<CFRetained<AXUIElement>> {
        let window = active_win_pos_rs::get_active_window().ok()?;
        let pid = i32::try_from(window.process_id).ok().filter(|pid| *pid != std::process::id() as i32)?;
        // SAFETY: un identifiant de processus périmé donne un élément qui répond par des erreurs.
        let app = unsafe { AXUIElement::new_application(pid) };
        patience(&app);
        Some(app)
    }

    /// Une app bloquée ne doit pas retarder le collage.
    fn patience(element: &AXUIElement) {
        // SAFETY: simple réglage de délai.
        unsafe { element.set_messaging_timeout(0.2) };
    }

    /// `call` écrit dans le pointeur un objet qui nous appartient, ou répond une erreur.
    fn copied(call: impl FnOnce(NonNull<*const CFType>) -> AXError) -> Option<CFRetained<CFType>> {
        let mut value: *const CFType = null();
        if call(NonNull::from(&mut value)) != AXError::Success {
            return None;
        }
        // SAFETY: l'appel a réussi, la règle « Copy » de Core Foundation nous donne l'objet.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
    }

    fn attribute(element: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
        // SAFETY: le pointeur de sortie reste valide pendant l'appel.
        copied(|out| unsafe { element.copy_attribute_value(&CFString::from_static_str(name), out) })
    }

    fn string(field: &AXUIElement, location: isize, length: isize) -> Option<String> {
        if length == 0 {
            return Some(String::new());
        }
        let mut range = CFRange { location, length };
        // SAFETY: le type annoncé est celui de `range`, que l'appel copie.
        let range = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&mut range).cast()) }?;
        // SAFETY: idem, le pointeur de sortie reste valide pendant l'appel.
        let text = copied(|out| unsafe {
            field.copy_parameterized_attribute_value(&CFString::from_static_str("AXStringForRange"), &range, out)
        })?;
        text.downcast_ref::<CFString>().map(ToString::to_string)
    }

    /// Les apps Electron ne décrivent leurs champs que si on le leur demande. Au début de la dictée,
    /// pour qu'elles aient le temps de se préparer.
    pub fn prepare() {
        if let Some(app) = front() {
            let name = CFString::from_static_str("AXManualAccessibility");
            // SAFETY: une app qui ne connaît pas l'attribut répond une erreur, sans effet.
            unsafe { app.set_attribute_value(&name, CFBoolean::new(true)) };
        }
    }

    /// Rien si l'app ne dit pas où est le curseur.
    pub fn around() -> Option<Around> {
        let field = attribute(&*front()?, "AXFocusedUIElement")?.downcast::<AXUIElement>().ok()?;
        patience(&field);
        let selection = attribute(&field, "AXSelectedTextRange")?.downcast::<AXValue>().ok()?;
        let mut range = CFRange { location: 0, length: 0 };
        // SAFETY: `value` vérifie le type et n'écrit que s'il correspond.
        if !unsafe { selection.value(AXValueType::CFRange, NonNull::from(&mut range).cast()) } || range.location < 0 {
            return None;
        }
        let count = attribute(&field, "AXNumberOfCharacters")
            .and_then(|n| n.downcast_ref::<objc2_core_foundation::CFNumber>()?.as_i64())
            .and_then(|n| isize::try_from(n).ok());
        let reach = range.location.min(REACH);
        let end = range.location + range.length;
        Some(Around {
            before: string(&field, range.location - reach, reach)?,
            after: count.and_then(|n| string(&field, end, (n - end).clamp(0, REACH))).unwrap_or_default(),
        })
    }
}

#[cfg(target_os = "macos")]
pub use mac::{around, prepare};

// shortcut: seul macOS lit autour du curseur. À compléter avec UI Automation sous Windows et AT-SPI sous Linux.
#[cfg(not(target_os = "macos"))]
pub fn prepare() {}

#[cfg(not(target_os = "macos"))]
pub fn around() -> Option<Around> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(cursor: &str, text: &str) -> String {
        let (before, after) = cursor.split_once('|').unwrap();
        fit(text, &Around { before: before.into(), after: after.into() }, &["Obsidian".into()])
    }

    #[test]
    fn a_new_sentence_is_left_alone() {
        for cursor in ["|", "Bonjour.\n|", "Une idée\n|", "~/vox % |", "❯ |", "Fini. |"] {
            assert_eq!(at(cursor, "Je relis le texte."), "Je relis le texte.", "{cursor}");
        }
        assert_eq!(at("Fini.|", "Je relis."), " Je relis.");
    }

    #[test]
    fn a_sentence_already_started_goes_on() {
        assert_eq!(at("Je pense que|", "Tu as raison."), " tu as raison.");
        assert_eq!(at("Demain, |", "J'arrive tôt."), "j'arrive tôt.");
        assert_eq!(at("On doit | avant midi", "Relire le texte."), "relire le texte");
        assert_eq!(at("On doit |avant midi", "Relire."), "relire ");
        assert_eq!(at("(|)", "Peut-être."), "Peut-être.");
    }

    #[test]
    fn names_that_are_known_keep_their_capital() {
        assert_eq!(at("dans |", "Obsidian et ailleurs."), "Obsidian et ailleurs.");
        assert_eq!(at("avec |", "NASA et iPhone."), "NASA et iPhone.");
        assert_eq!(at("because |", "I'm late."), "I'm late.");
    }
}
