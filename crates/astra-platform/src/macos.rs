//! The macOS part of custom title bars: a title bar as tall as a toolbar's, and where the
//! system put the window buttons in it.
//!
//! The system centres its buttons in the title bar. An empty toolbar in the unified style
//! makes the title bar tall enough for controls beside them, without moving the buttons
//! by hand, which the system would undo on the next resize.

#![allow(unsafe_code)]

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSTitlebarSeparatorStyle, NSToolbar, NSView, NSWindow, NSWindowButton, NSWindowToolbarStyle,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

fn ns_window(window: &winit::window::Window) -> Option<Retained<NSWindow>> {
    // The handle is only given out on the main thread, which AppKit also requires.
    MainThreadMarker::new()?;
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: `ns_view` points to the window's content view, a live `NSView`: winit keeps
    // it alive as long as `window`, which outlives this borrow. We are on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.window()
}

/// Gives the window the taller title bar.
pub(crate) fn add_tall_title_bar(window: &winit::window::Window) {
    let (Some(ns), Some(main)) = (ns_window(window), MainThreadMarker::new()) else {
        return;
    };
    ns.setToolbar(Some(&NSToolbar::new(main)));
    ns.setToolbarStyle(NSWindowToolbarStyle::Unified);
    ns.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
}

/// Shows or hides the taller title bar. In full screen it would lie over the content as an
/// empty strip.
pub(crate) fn show_tall_title_bar(window: &winit::window::Window, visible: bool) {
    if let Some(toolbar) = ns_window(window).and_then(|w| w.toolbar())
        && toolbar.isVisible() != visible
    {
        toolbar.setVisible(visible);
    }
}

/// The width the window buttons take from the left edge, with as much space after them as
/// before, and the height of a bar they are centred in, in logical pixels. Zeros if the
/// window has no buttons.
pub(crate) fn title_bar_size(window: &winit::window::Window) -> (f32, f32) {
    let Some(ns) = ns_window(window) else {
        return (0.0, 0.0);
    };
    let button = |b| {
        ns.standardWindowButton(b)
            .filter(|b| !b.isHidden())
            .map(|b| b.convertRect_toView(b.bounds(), None))
    };
    let (Some(first), Some(last)) = (
        button(NSWindowButton::CloseButton),
        button(NSWindowButton::ZoomButton),
    ) else {
        return (0.0, 0.0);
    };
    let width = last.origin.x + last.size.width + first.origin.x;
    // The title bar and toolbar together can be taller than the part the buttons are
    // centred in, so measure from the buttons. Window coordinates start at the bottom.
    let center = first.origin.y + first.size.height / 2.0;
    let height = 2.0 * (ns.frame().size.height - center);
    (width as f32, height as f32)
}
