//! The system's own message box, for what must be said when the app can no longer draw its
//! own dialogs (the renderer failed). It blocks until the person closes it.

/// Shows an error with one OK button and waits for it.
#[cfg(not(target_arch = "wasm32"))]
pub fn error(title: &str, text: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}
