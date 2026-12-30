//! Raccourci fait seulement de touches comme ⌃ ⌥ ⌘, que macOS refuse d'enregistrer comme raccourci global.

use crate::dictation::{Dictation, Order};
use objc2_core_graphics::{CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType};
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, Thread, sleep},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

// shortcut: l'état du clavier est relu 40 fois par seconde tant qu'un tel raccourci est actif,
// à remplacer par un abonnement aux événements si la batterie s'en ressent.
const EVERY: Duration = Duration::from_millis(25);
/// Passé ce délai, une autre touche ne veut plus dire « c'était un autre raccourci ».
const DOUBT: Duration = Duration::from_secs(1);

/// Touches attendues. 0 : aucune, le fil dort.
static WANTED: AtomicU64 = AtomicU64::new(0);
static WATCHER: OnceLock<Thread> = OnceLock::new();

/// Les touches d'un raccourci comme « Control+Alt+Super », ou rien s'il contient une vraie touche.
pub fn parse(shortcut: &str) -> Option<u64> {
    shortcut.split('+').try_fold(0, |all, name| {
        let flag = match name {
            "Control" => CGEventFlags::MaskControl,
            "Alt" => CGEventFlags::MaskAlternate,
            "Shift" => CGEventFlags::MaskShift,
            "Super" => CGEventFlags::MaskCommand,
            _ => return None,
        };
        Some(all | flag.0)
    })
}

/// Surveille ces touches à la place des précédentes. 0 arrête la surveillance.
pub fn watch(app: &AppHandle, wanted: u64) {
    WANTED.store(wanted, Ordering::Relaxed);
    if wanted != 0 {
        let app = app.clone();
        WATCHER.get_or_init(|| thread::spawn(move || run(&app)).thread().clone()).unpark();
    }
}

fn run(app: &AppHandle) {
    let mut keys = Keys::Free;
    loop {
        let wanted = WANTED.load(Ordering::Relaxed);
        if wanted == 0 {
            keys = Keys::Free;
            thread::park();
            continue;
        }
        let state = CGEventSourceStateID::CombinedSessionState;
        let typed = CGEventSource::counter_for_event_type(state, CGEventType::KeyDown);
        if let Some(order) = keys.next(held(), wanted, typed, Instant::now()) {
            app.state::<Dictation>().send(order);
        }
        sleep(EVERY);
    }
}

/// Les touches ⌃ ⌥ ⇧ ⌘ enfoncées en ce moment.
pub fn held() -> u64 {
    let all =
        CGEventFlags::MaskControl | CGEventFlags::MaskAlternate | CGEventFlags::MaskShift | CGEventFlags::MaskCommand;
    (CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState) & all).0
}

enum Keys {
    Free,
    /// `typed` : nombre de frappes au clavier au moment de l'appui.
    Pressed {
        since: Instant,
        typed: u32,
    },
    /// Une autre touche s'est ajoutée : on attend que tout soit relâché.
    Ignored,
}

impl Keys {
    fn next(&mut self, held: u64, wanted: u64, typed: u32, now: Instant) -> Option<Order> {
        let (next, order) = match *self {
            Keys::Free if held == wanted => (Keys::Pressed { since: now, typed }, Order::ShortcutPressed),
            Keys::Free if held & !wanted != 0 => {
                *self = Keys::Ignored;
                return None;
            }
            Keys::Pressed { since, typed: before }
                if now - since < DOUBT && (typed != before || held & !wanted != 0) =>
            {
                (Keys::Ignored, Order::ShortcutCancelled)
            }
            Keys::Pressed { .. } if held & wanted != wanted => (Keys::Ignored, Order::ShortcutReleased),
            Keys::Ignored if held == 0 => {
                *self = Keys::Free;
                return None;
            }
            _ => return None,
        };
        *self = next;
        Some(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &str = "Control+Alt+Super";

    /// Rejoue une suite de (touches enfoncées, frappes, millisecondes).
    fn play(steps: &[(&str, u32, u64)]) -> String {
        let (start, mut keys) = (Instant::now(), Keys::Free);
        let held = |names: &str| if names.is_empty() { 0 } else { parse(names).unwrap() };
        steps
            .iter()
            .filter_map(|&(names, typed, at)| {
                keys.next(held(names), parse(ALL).unwrap(), typed, start + Duration::from_millis(at))
            })
            .map(|order| match order {
                Order::ShortcutPressed => 'P',
                Order::ShortcutReleased => 'R',
                Order::ShortcutCancelled => 'C',
                _ => '?',
            })
            .collect()
    }

    #[test]
    fn only_modifiers_are_watched_here() {
        assert!(parse(ALL).is_some());
        assert_eq!(parse("Alt+Space"), None);
    }

    #[test]
    fn three_keys_pressed_one_by_one_make_one_press() {
        let steps =
            [("Control", 0, 0), ("Control+Alt", 0, 30), (ALL, 0, 60), (ALL, 0, 90), ("Alt", 0, 500), ("", 0, 600)];
        assert_eq!(play(&steps), "PR");
        let twice = [(ALL, 0, 0), ("Alt", 0, 100), (ALL, 0, 200), ("", 0, 300), (ALL, 0, 400)];
        assert_eq!(play(&twice), "PRP", "un nouvel appui demande d'avoir tout relâché");
    }

    #[test]
    fn a_longer_shortcut_of_another_app_cancels() {
        assert_eq!(play(&[(ALL, 0, 0), (ALL, 1, 200), ("", 1, 400)]), "PC");
        assert_eq!(play(&[(ALL, 0, 0), ("Control+Alt+Super+Shift", 0, 200), ("", 0, 400)]), "PC");
        assert_eq!(play(&[(ALL, 0, 0), (ALL, 1, 5000), ("", 1, 6000)]), "PR", "une longue dictée n'est pas jetée");
    }
}
