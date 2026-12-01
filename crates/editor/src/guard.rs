// SPDX-License-Identifier: GPL-3.0-or-later
//! The unsaved-changes question before leaving a city: Esc back to the file list, or closing the window (close box,
//! Alt+F4). With unsaved changes the first request only asks (the panel shows the question); the same request again
//! goes ahead without saving. Any edit, undo, redo or save in between forgets the question. Kept apart from the
//! window code so the integration tests (tests/guard.rs) can include and drive it headless.

/// What the user asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// Esc: back to the file list.
    ToList,
    /// The window's close box / Alt+F4: quit the editor.
    Close,
}

/// Remembers which request was answered with the question.
#[derive(Debug, Default, Clone)]
pub struct Guard {
    asked: Option<Leave>,
}

impl Guard {
    /// `Ok(())`: go ahead. `Err(question)`: unsaved changes and not asked yet for this request; the question is shown
    /// and the same request again goes ahead.
    pub fn request(&mut self, what: Leave, dirty: bool) -> Result<(), &'static str> {
        if !dirty || self.asked == Some(what) {
            self.asked = None;
            return Ok(());
        }
        self.asked = Some(what);
        Err(match what {
            Leave::ToList => "unsaved changes: Esc again goes back to the list without saving, Ctrl+S saves",
            Leave::Close => "unsaved changes: close the window again to quit without saving, Ctrl+S saves",
        })
    }

    /// An edit, undo, redo or save happened: ask again next time.
    pub fn reset(&mut self) {
        self.asked = None;
    }

    pub fn asked(&self) -> Option<Leave> {
        self.asked
    }
}
