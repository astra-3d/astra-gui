//! Title bar: the top of a window whose application draws its own frame.

use astra_core::{PointerButton, Rect, WindowAction};
use astra_layout::{Align, BoxLayout, Extent, SizeHint};
use astra_style::{Interaction, TitleBarStyle, WindowButtonStyle};
use astra_ui::{ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{StateTweens, interaction};
use crate::icon::{Icon, icon_area};
use crate::icon_button::{Click, click};

/// The top of a window created with a custom title bar: a row of the application's own
/// controls that also moves the window.
///
/// - Dragging an empty part moves the window; a double click maximises or restores it.
///   The operating system does both, so its snapping keeps working.
/// - On macOS it leaves room for the system's window buttons and is as tall as the
///   system centres them in.
/// - On Windows and Linux it draws the minimise, maximise and close buttons at the
///   right, and a secondary click opens the window menu.
///
/// It paints no background, so it takes on what is behind it.
#[derive(Debug, Clone, Copy, Default)]
pub struct TitleBar;

const BUTTONS: [WindowButtonKind; 3] = [
    WindowButtonKind::Minimize,
    WindowButtonKind::Maximize,
    WindowButtonKind::Close,
];

impl TitleBar {
    /// A title bar.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// The title bar holding `children` in a row, centred across it.
    pub fn with(self, children: impl IntoIterator<Item = Element>) -> Element {
        Element::new(self).children(children).children(
            BUTTONS
                .into_iter()
                .map(|kind| Element::new(WindowButton::new(kind))),
        )
    }
}

impl Widget for TitleBar {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = TitleBarStyle::resolve(&cx.styles());
        let chrome = cx.window_chrome();
        let height = if chrome.native_height > 0.0 {
            chrome.native_height
        } else {
            style.height
        };
        SizeHint::new(
            Extent::expanding(0.0, 0.0).with_stretch(1.0),
            Extent::fixed(height),
        )
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let style = TitleBarStyle::resolve(&cx.styles());
        let chrome = cx.window_chrome();
        let r = cx.rect();
        // The window buttons are the last children.
        let controls = cx.child_count() - BUTTONS.len();
        let mut right = r.max.x;
        if chrome.draws_buttons {
            right -= style.button_width * BUTTONS.len() as f32;
        }
        for i in 0..BUTTONS.len() {
            let x = right + style.button_width * i as f32;
            let button = if chrome.draws_buttons {
                Rect::new(x, r.min.y, x + style.button_width, r.max.y)
            } else {
                Rect::ZERO
            };
            cx.place_child(controls + i, button);
        }
        // The system's buttons bring their own space.
        let left = r.min.x + chrome.native_buttons_width.max(style.padding);
        let right = (right - style.padding).max(left);
        let mut row = BoxLayout::row().with_spacing(style.spacing);
        row.cross_align = Align::Center;
        let mut rects = Vec::with_capacity(controls);
        row.arrange(
            &cx.child_hints()[..controls],
            Rect::new(left, r.min.y, right, r.max.y),
            &mut rects,
        );
        for (i, rect) in rects.into_iter().enumerate() {
            cx.place_child(i, rect);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        // Reached only by presses that no control in the bar handled. They are passed on,
        // not stopped: see `EventCx::window_action`.
        if let Event::PointerDown {
            button,
            clicks,
            position,
        } = event
        {
            match button {
                PointerButton::Primary if clicks % 2 == 0 => {
                    cx.window_action(WindowAction::ToggleMaximize);
                }
                PointerButton::Primary => cx.window_action(WindowAction::StartDrag),
                PointerButton::Secondary => {
                    cx.window_action(WindowAction::ShowMenu(*position));
                }
                _ => {}
            }
        }
        Propagation::Continue
    }

    fn role(&self) -> Role {
        Role::Group
    }

    fn label(&self) -> Option<String> {
        Some("Title bar".to_owned())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowButtonKind {
    Minimize,
    Maximize,
    Close,
}

/// One of the buttons a title bar draws where the system draws none. As on the platforms
/// that need them, they are not reached with Tab.
struct WindowButton {
    kind: WindowButtonKind,
    cancelled: bool,
    tweens: StateTweens,
}

impl WindowButton {
    fn new(kind: WindowButtonKind) -> Self {
        Self {
            kind,
            cancelled: false,
            tweens: StateTweens::default(),
        }
    }
}

impl Widget for WindowButton {
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let state = interaction(cx, false, false);
        let state = Interaction {
            pressed: state.pressed && !self.cancelled,
            ..state
        };
        let styles = cx.styles();
        let closes = self.kind == WindowButtonKind::Close;
        let resolve = |hovered, pressed| {
            let state = Interaction {
                hovered,
                pressed,
                ..state
            };
            WindowButtonStyle::resolve(&styles, state, closes)
        };
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let (rest, over, down) = (
            resolve(false, false),
            resolve(true, false),
            resolve(true, true),
        );
        let background = rest
            .background
            .mix(over.background, hover)
            .mix(down.background, press);
        let icon = match self.kind {
            WindowButtonKind::Minimize => Icon::MINIMIZE,
            WindowButtonKind::Maximize if cx.window_chrome().maximized => Icon::RESTORE,
            WindowButtonKind::Maximize => Icon::MAXIMIZE,
            WindowButtonKind::Close => Icon::CLOSE,
        };
        let rect = cx.rect();
        cx.list().fill_rect(rect, background);
        icon.paint(
            cx.list(),
            icon_area(rect, rest.glyph_size),
            rest.glyph.mix(over.glyph, hover),
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        // Unlike other buttons, these keep the arrow cursor.
        if matches!(event, Event::PointerMove { .. }) {
            return Propagation::Stop;
        }
        match click(cx, event, &mut self.cancelled) {
            Click::Activated => {
                cx.window_action(match self.kind {
                    WindowButtonKind::Minimize => WindowAction::Minimize,
                    WindowButtonKind::Maximize => WindowAction::ToggleMaximize,
                    WindowButtonKind::Close => WindowAction::Close,
                });
                Propagation::Stop
            }
            Click::Handled => Propagation::Stop,
            Click::Ignored => Propagation::Continue,
        }
    }

    fn role(&self) -> Role {
        Role::Button
    }

    fn label(&self) -> Option<String> {
        Some(
            match self.kind {
                WindowButtonKind::Minimize => "Minimize",
                WindowButtonKind::Maximize => "Maximize",
                WindowButtonKind::Close => "Close",
            }
            .to_owned(),
        )
    }
}
