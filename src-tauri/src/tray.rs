//! Icône de la barre des menus (macOS) ou des notifications (Windows, Linux).

use crate::{
    audio, commands,
    dictation::{Dictation, Order},
    history::{self, PhraseQuery},
    models::CLEANUP,
    settings::Settings,
    state::state,
    updates::Updates,
};
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, Listener, Manager, Wry,
    image::Image,
    menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuEvent, SubmenuBuilder},
    tray::TrayIconBuilder,
};

const ID: &str = "vox";
/// Longueur de la dernière phrase dans le menu.
const PREVIEW: usize = 48;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    let mut tray = TrayIconBuilder::with_id(ID).tooltip("Vox").menu(&menu(app)?).on_menu_event(clicked);
    // macOS recolore l'icône selon le fond. Ailleurs, l'icône en couleur se voit sur tous les fonds.
    tray = if cfg!(target_os = "macos") {
        tray.icon_templated(icon)
    } else {
        tray.icon(app.default_window_icon().cloned().unwrap_or(icon))
    };
    tray.build(app)?;
    let handle = app.clone();
    app.listen_any("phrases", move |_| refresh(&handle));
    Ok(())
}

/// Remet le menu à jour, sur un autre fil : l'appelant tient parfois encore la base.
pub fn refresh(app: &AppHandle) {
    // Une mise à jour à la fois, pour que la plus récente soit la dernière posée.
    static TURN: Mutex<()> = Mutex::new(());
    let app = app.clone();
    std::thread::spawn(move || {
        let _turn = TURN.lock();
        let result = menu(&app).and_then(|menu| match app.tray_by_id(ID) {
            Some(tray) => tray.set_menu(Some(menu)),
            None => Ok(()),
        });
        if let Err(e) = result {
            eprintln!("menu : {e}");
        }
    });
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = state(app);
    let settings = state.settings();
    let mut models_menu = SubmenuBuilder::new(app, "Modèle");
    let mut installed = state.models.list();
    installed.retain(|model| model.id != CLEANUP);
    for model in &installed {
        let item = CheckMenuItemBuilder::with_id(format!("model:{}", model.id), model.name())
            .checked(settings.model.as_ref() == Some(&model.id));
        models_menu = models_menu.item(&item.build(app)?);
    }
    // shortcut: un micro branché n'apparaît qu'après la dictée suivante. Écouter le système si ça gêne.
    let system = CheckMenuItemBuilder::with_id("mic:", "Celui du système").checked(settings.microphone.is_none());
    let mut microphones = SubmenuBuilder::new(app, "Micro").item(&system.build(app)?);
    for microphone in audio::microphones() {
        let item = CheckMenuItemBuilder::with_id(format!("mic:{}", microphone.id), &microphone.name)
            .checked(settings.microphone.as_ref() == Some(&microphone.id));
        microphones = microphones.item(&item.build(app)?);
    }

    let mut menu = MenuBuilder::new(app).text("dictate", format!("Dicter ({})", settings.shortcut_label)).separator();
    if !installed.is_empty() {
        menu = menu.item(&models_menu.build()?);
    }
    menu = menu.item(&microphones.build()?).separator();
    if let Some(text) = last_phrase(app) {
        menu = menu.text("copy", format!("Copier « {} »", preview(&text))).separator();
    }
    if let Some(version) = app.state::<Updates>().version() {
        menu = menu.text("open", format!("Mettre à jour vers Vox {version}…"));
    }
    menu.text("open", "Ouvrir Vox").text("quit", "Quitter Vox").build()
}

fn last_phrase(app: &AppHandle) -> Option<String> {
    let query = PhraseQuery { limit: 1, ..Default::default() };
    history::phrases(&state(app).db(), &query).ok()?.phrases.pop().map(|p| p.text)
}

/// Le début d'un texte, sur une ligne. Un `&` seul soulignerait la lettre suivante du menu.
fn preview(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(PREVIEW).collect();
    let end = if short.len() < line.len() { "…" } else { "" };
    format!("{}{end}", short.trim_end()).replace('&', "&&")
}

fn clicked(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        "dictate" => app.state::<Dictation>().send(Order::Button { model: None }),
        "copy" => {
            if let Some(text) = last_phrase(app) {
                let app = app.clone();
                // La copie attend la fin d'une transcription : pas sur le fil du menu.
                std::thread::spawn(move || {
                    if let Err(e) = app.state::<Dictation>().copy(text) {
                        eprintln!("menu : {e}");
                    }
                });
            }
        }
        "open" => show(app),
        "quit" => app.exit(0),
        id => {
            if let Some(model) = id.strip_prefix("model:") {
                change(app, |s| s.model = Some(model.into()));
            } else if let Some(microphone) = id.strip_prefix("mic:") {
                change(app, |s| s.microphone = Some(microphone.into()).filter(|id: &String| !id.is_empty()));
            }
        }
    }
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut Settings)) {
    let mut settings = state(app).settings();
    edit(&mut settings);
    if let Err(e) = commands::save_settings(app.clone(), state(app), settings) {
        eprintln!("menu : {e}");
    }
    let _ = app.emit("settings", ());
}

/// Montre la fenêtre principale, même cachée ou réduite.
pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show().and_then(|()| window.unminimize()).and_then(|()| window.set_focus());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_phrase_fits_in_the_menu() {
        assert_eq!(preview("Bonjour\n à tous"), "Bonjour à tous");
        assert_eq!(preview("R&D"), "R&&D");
        let long = preview(&"é".repeat(80));
        assert_eq!(long.chars().count(), PREVIEW + 1);
        assert!(long.ends_with('…'));
    }
}
