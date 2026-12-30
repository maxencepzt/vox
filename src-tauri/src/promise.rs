//! Texte promis au presse-papiers de macOS : il n'est fourni que quand une app vient le lire, donc quand elle colle.

use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardItemDataProvider, NSPasteboardType, NSPasteboardTypeString,
};
use objc2_foundation::{NSArray, NSString};
use std::{cell::RefCell, sync::mpsc::Sender};

struct Promised {
    text: String,
    read: Sender<()>,
}

define_class!(
    // SAFETY: NSObject n'impose rien à ses sous-classes, et celle-ci n'a pas de Drop.
    #[unsafe(super(NSObject))]
    #[ivars = Promised]
    struct Promise;

    unsafe impl NSObjectProtocol for Promise {}

    unsafe impl NSPasteboardItemDataProvider for Promise {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(&self, _: Option<&NSPasteboard>, item: &NSPasteboardItem, kind: &NSPasteboardType) {
            item.setString_forType(&NSString::from_str(&self.ivars().text), kind);
            let _ = self.ivars().read.send(());
        }
    }
);

thread_local! {
    /// Garde la dernière promesse en vie tant qu'une app peut encore la lire.
    static LAST: RefCell<Option<Retained<Promise>>> = const { RefCell::new(None) };
}

/// À appeler sur le fil principal, qui répondra aux apps. `read` est prévenu à la première lecture.
pub fn offer(board: &NSPasteboard, text: String, read: Sender<()>) -> bool {
    let promise = Promise::alloc().set_ivars(Promised { text, read });
    // SAFETY: `init` de NSObject, sur un objet qui vient d'être alloué.
    let promise: Retained<Promise> = unsafe { msg_send![super(promise), init] };
    let item = NSPasteboardItem::new();
    // SAFETY: constante d'AppKit.
    let kinds = NSArray::from_slice(&[unsafe { NSPasteboardTypeString }]);
    item.setDataProvider_forTypes(ProtocolObject::from_ref(&*promise), &kinds);
    // Convention nspasteboard.org : les gestionnaires de presse-papiers ignorent ce contenu de passage.
    // Sans elle, leur lecture passerait pour un collage.
    item.setString_forType(&NSString::new(), &NSString::from_str("org.nspasteboard.TransientType"));
    board.clearContents();
    let offered = board.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::from_retained(item)]));
    LAST.set(Some(promise));
    offered
}
