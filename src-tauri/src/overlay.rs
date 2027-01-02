//! Petite fenêtre affichée pendant la dictée, au-dessus de tout et sans jamais prendre le clavier.

use crate::{settings::Display, state::state, target::ActiveApp};
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

const LABEL: &str = "overlay";
/// Plus grande que l'affichage : l'ombre et les formes y tiennent toutes.
const SIZE: LogicalSize<f64> = LogicalSize::new(460.0, 200.0);

#[derive(Serialize, Clone)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum View {
    Idle,
    Listening {
        app: Option<ActiveApp>,
    },
    Transcribing {
        app: Option<ActiveApp>,
    },
    Done {
        app: Option<ActiveApp>,
        text: String,
        /// macOS n'a pas autorisé Vox à coller.
        forbidden: bool,
    },
    Loop {
        app: Option<ActiveApp>,
        text: String,
        raw: String,
        removed: usize,
    },
    /// `screen` : l'écran de Vox qui permet de corriger le problème.
    Error {
        app: Option<ActiveApp>,
        message: String,
        hint: String,
        screen: &'static str,
    },
}

#[derive(Serialize, Clone)]
struct Payload {
    #[serde(flatten)]
    view: View,
    display: Display,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    #[cfg_attr(not(target_os = "macos"), expect(unused_variables))]
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Vox, dictée en cours")
        .inner_size(SIZE.width, SIZE.height)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        // Le texte se glisse hors de la fenêtre, sans devoir cliquer une première fois pour l'activer.
        .accept_first_mouse(true)
        .disable_drag_drop_handler()
        .visible(false)
        .build()?;
    #[cfg(target_os = "macos")]
    become_panel(&window)?;
    Ok(())
}

/// Seul un panneau « non activant » s'affiche par-dessus une app en plein écran
/// et se laisse cliquer sans faire passer Vox au premier plan.
#[cfg(target_os = "macos")]
fn become_panel(window: &WebviewWindow) -> tauri::Result<()> {
    use objc2::{ClassType, runtime::AnyObject};
    use objc2_app_kit::{NSPanel, NSStatusWindowLevel, NSWindow, NSWindowStyleMask};

    let pointer = window.ns_window()?;
    // SAFETY: appelé au démarrage sur le fil principal, sur une fenêtre que Tauri garde en vie. NSPanel
    // n'ajoute pas de champ à NSWindow, ce que l'égalité de taille vérifie avant de changer la classe.
    unsafe {
        let object = &*pointer.cast::<AnyObject>();
        if NSPanel::class().instance_size() == NSWindow::class().instance_size() {
            AnyObject::set_class(object, NSPanel::class());
        }
        let window = &*pointer.cast::<NSWindow>();
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        window.setLevel(NSStatusWindowLevel);
        window.setHidesOnDeactivate(false);
    }
    Ok(())
}

/// À appeler avant chaque affichage et après chaque masquage. macOS peut détacher la fenêtre de certains
/// bureaux, et il ne la remet partout que si le réglage change : la même valeur réécrite ne fait rien.
#[cfg(target_os = "macos")]
fn join_all_spaces(window: &WebviewWindow, join: bool) -> tauri::Result<()> {
    use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};

    let target = window.clone();
    window.run_on_main_thread(move || {
        let Ok(pointer) = target.ns_window() else { return };
        // SAFETY: sur le fil principal, avec une fenêtre que `target` garde en vie.
        let window = unsafe { &*pointer.cast::<NSWindow>() };
        window.setCollectionBehavior(if join {
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
        } else {
            NSWindowCollectionBehavior::Default
        });
    })
}

pub fn show(app: &AppHandle, view: View) {
    let display = state(app).settings().display;
    let _ = app.emit("dictation", Payload { view: view.clone(), display });
    let Some(window) = app.get_webview_window(LABEL) else { return };
    let clickable = matches!(view, View::Done { .. } | View::Loop { .. } | View::Error { .. });
    let idle = matches!(view, View::Idle);
    #[cfg(target_os = "macos")]
    if !idle {
        let _ = join_all_spaces(&window, true);
    }
    let _ = match view {
        View::Idle => window.hide(),
        // Placée au début seulement : elle ne doit pas changer d'écran avec la souris en route.
        View::Listening { .. } | View::Error { .. } => place(&window, display).and_then(|()| window.show()),
        _ => window.show(),
    };
    // Les clics traversent la fenêtre, sauf quand elle montre un bouton ou un texte à glisser.
    // Après l'affichage : sous Linux, une fenêtre jamais montrée n'existe pas encore et l'appel fait planter l'app.
    if !idle {
        let _ = window.set_ignore_cursor_events(!clickable);
    }
    #[cfg(target_os = "macos")]
    if idle {
        let _ = join_all_spaces(&window, false);
    }
}

pub fn level(app: &AppHandle, level: f32) {
    let _ = app.emit_to(LABEL, "level", level);
}

/// Les mots compris jusqu'ici, pendant que l'utilisateur parle.
pub fn heard(app: &AppHandle, text: &str) {
    let _ = app.emit_to(LABEL, "heard", text);
}

/// En haut ou en bas de l'écran où se trouve la souris.
fn place(window: &WebviewWindow, display: Display) -> tauri::Result<()> {
    let cursor = window.cursor_position()?;
    let Some(monitor) = window.monitor_from_point(cursor.x, cursor.y)?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let size = SIZE.to_physical::<i32>(monitor.scale_factor());
    let x = monitor.position().x + (monitor.size().width as i32 - size.width) / 2;
    let y = if matches!(display, Display::Notch | Display::Island) {
        monitor.position().y
    } else {
        let area = monitor.work_area();
        area.position.y + area.size.height as i32 - size.height
    };
    window.set_position(PhysicalPosition::new(x, y))
}
