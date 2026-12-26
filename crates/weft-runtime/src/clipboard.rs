//! The clipboard. While a window is open it is the one of the system, shared with other programs;
//! without a window (tests, `weft render`) it is kept inside the program.

use std::cell::RefCell;

thread_local! {
    /// What this program copied last; also the way out when the system refuses.
    static OWN: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Put `text` on the clipboard.
pub fn set(text: &str) {
    OWN.with(|c| *c.borrow_mut() = text.to_string());
    #[cfg(all(feature = "window", desktop))]
    system::set(text);
    #[cfg(browser)]
    crate::window::copied(text);
}

/// The page tells what is pasted; it cannot be asked for it.
#[cfg(browser)]
pub(crate) fn pasted(text: &str) {
    OWN.with(|c| *c.borrow_mut() = text.to_string());
}

/// The text on the clipboard; empty if something else is there.
pub fn get() -> String {
    #[cfg(all(feature = "window", desktop))]
    if let Some(text) = system::get() {
        return text;
    }
    OWN.with(|c| c.borrow().clone())
}

/// `window` has opened: from now on the clipboard is the one of the system.
#[cfg(all(feature = "window", not(browser)))]
pub(crate) fn connect(window: &winit::window::Window) {
    #[cfg(desktop)]
    system::connect(window);
    #[cfg(not(desktop))]
    let _ = window;
}

/// The window is about to close. On Linux the text lives in the program that copied it; closing in
/// order gives it to the clipboard manager, if there is one.
#[cfg(all(feature = "window", not(browser)))]
pub(crate) fn disconnect() {
    #[cfg(desktop)]
    system::OPEN.take();
}

#[cfg(all(feature = "window", desktop))]
mod system {
    use arboard::Error;
    use std::cell::RefCell;

    #[derive(Default)]
    pub enum Clipboard {
        #[default]
        None,
        /// To be opened when it is first used.
        Closed,
        Open(arboard::Clipboard),
        #[cfg(wayland)]
        Wayland(smithay_clipboard::Clipboard),
    }

    thread_local! {
        pub static OPEN: RefCell<Clipboard> = const { RefCell::new(Clipboard::None) };
    }

    pub fn connect(window: &winit::window::Window) {
        #[cfg(wayland)]
        {
            use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
            if let Ok(RawDisplayHandle::Wayland(d)) = window.display_handle().map(|h| h.as_raw()) {
                // SAFETY: the display belongs to the event loop, and `disconnect` drops the
                // clipboard while the loop still runs.
                let wayland = unsafe { smithay_clipboard::Clipboard::new(d.display.as_ptr()) };
                OPEN.set(Clipboard::Wayland(wayland));
                return;
            }
        }
        let _ = window;
        OPEN.with_borrow_mut(|c| {
            if matches!(c, Clipboard::None) {
                *c = Clipboard::Closed;
            }
        });
    }

    fn open(c: &mut Clipboard) -> Option<&mut arboard::Clipboard> {
        if matches!(c, Clipboard::Closed) {
            *c = Clipboard::Open(arboard::Clipboard::new().ok()?);
        }
        match c {
            Clipboard::Open(c) => Some(c),
            _ => None,
        }
    }

    pub fn set(text: &str) {
        OPEN.with_borrow_mut(|c| match c {
            #[cfg(wayland)]
            Clipboard::Wayland(c) => c.store(text),
            c => {
                if let Some(c) = open(c) {
                    let _ = c.set_text(text);
                }
            }
        })
    }

    /// None if there is no clipboard to ask.
    pub fn get() -> Option<String> {
        OPEN.with_borrow_mut(|c| match c {
            #[cfg(wayland)]
            Clipboard::Wayland(c) => Some(c.load().unwrap_or_default()),
            c => match open(c)?.get_text() {
                Ok(text) => Some(text),
                Err(Error::ContentNotAvailable) => Some(String::new()), // a picture, or nothing
                Err(_) => None,
            },
        })
    }
}
