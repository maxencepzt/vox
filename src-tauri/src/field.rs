//! Y a-t-il un champ de texte prêt à recevoir la dictée ?

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Ready,
    Missing,
    /// L'app ne le dit pas, comme beaucoup d'apps faites avec des technologies web.
    Unknown,
    /// Depuis macOS 27.3, l'accès peut être limité à certaines apps, et celle-ci n'en fait pas partie.
    Forbidden,
}

// shortcut: seul macOS sait répondre, ailleurs on colle toujours. À compléter avec UI Automation sous Windows.
#[cfg(not(target_os = "macos"))]
pub fn active() -> Field {
    Field::Ready
}

/// Demande à l'app au premier plan quel élément a le focus. Son contenu n'est jamais lu.
#[cfg(target_os = "macos")]
pub fn active() -> Field {
    use objc2_application_services::{AXError, AXUIElement};
    use objc2_core_foundation::{CFRetained, CFString, CFType};
    use std::ptr::{NonNull, null};

    let read = |element: &AXUIElement, name: &'static str| -> Result<CFRetained<CFType>, AXError> {
        let mut value: *const CFType = null();
        // SAFETY: `value` reste valide pendant l'appel. En cas de succès, l'objet rendu nous appartient.
        let error =
            unsafe { element.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut value)) };
        let value = NonNull::new(value.cast_mut()).filter(|_| error == AXError::Success).ok_or(error)?;
        Ok(unsafe { CFRetained::from_raw(value) })
    };
    let Some(pid) = active_win_pos_rs::get_active_window().ok().and_then(|w| i32::try_from(w.process_id).ok()) else {
        return Field::Unknown;
    };
    // SAFETY: appels simples de l'API d'accessibilité, permis depuis n'importe quel fil.
    let app = unsafe { AXUIElement::new_application(pid) };
    // Une app figée ne doit pas bloquer le collage.
    unsafe { app.set_messaging_timeout(0.5) };
    let focused = match read(&app, "AXFocusedUIElement").map(|f| f.downcast::<AXUIElement>()) {
        Ok(Ok(focused)) => focused,
        Err(AXError::APIDisabled) => return Field::Forbidden,
        _ => return Field::Unknown,
    };
    let role = read(&focused, "AXRole").ok().and_then(|r| r.downcast::<CFString>().ok()).map(|r| r.to_string());
    let mut editable = 0;
    // SAFETY: `editable` reste valide pendant l'appel.
    unsafe {
        focused.is_attribute_settable(&CFString::from_static_str("AXSelectedTextRange"), NonNull::from(&mut editable))
    };
    judge(role.as_deref(), editable != 0)
}

#[cfg(target_os = "macos")]
fn judge(role: Option<&str>, editable: bool) -> Field {
    match role {
        _ if editable => Field::Ready,
        Some("AXTextField" | "AXTextArea" | "AXComboBox") => Field::Ready,
        // Le focus est sur un conteneur : le champ, s'il existe, est caché derrière.
        None | Some("AXApplication" | "AXWindow" | "AXWebArea" | "AXGroup" | "AXUnknown") => Field::Unknown,
        Some(_) => Field::Missing,
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_answer_prevents_pasting() {
        assert_eq!(judge(Some("AXTextArea"), false), Field::Ready, "iTerm");
        assert_eq!(judge(Some("AXGroup"), true), Field::Ready, "éditeur dans une page web");
        assert_eq!(judge(Some("AXWebArea"), false), Field::Unknown);
        assert_eq!(judge(None, false), Field::Unknown);
        assert_eq!(judge(Some("AXOutline"), false), Field::Missing, "liste du Finder");
    }
}
