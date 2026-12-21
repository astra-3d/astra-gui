//! Interaction and paint shared by chat rows, toolbar icons and picker buttons.
use super::*;
use Stroke::{Dot, Lines};
use astra::ui::{Role, Tween};
use astra::widgets::{Prop, Stroke};
use astra::{CursorIcon, NamedKey, PointerButton};
pub const MORE: Icon = Icon::new(&[Dot((8., 3.), 1.1), Dot((8., 8.), 1.1), Dot((8., 13.), 1.1)]);
pub const ARCHIVE: Icon = Icon::new(&[
    Stroke::Rect((2., 3.), (12., 11.), 1.),
    Lines(&[(2., 5.), (14., 5.)]),
    Lines(&[(8., 7.), (8., 11.)]),
    Lines(&[(5.5, 9.), (8., 11.5), (10.5, 9.)]),
]);
pub const COMPUTER: Icon = Icon::new(&[
    Stroke::Rect((1., 2.), (14., 10.), 1.),
    Lines(&[(5., 14.), (11., 14.)]),
]);
pub const FOLDER: Icon = Icon::new(&[
    Lines(&[(1., 13.), (1., 3.), (6., 3.), (8., 5.), (14., 5.)]),
    Lines(&[(1., 13.), (4., 8.), (15., 8.), (13., 13.), (1., 13.)]),
]);
pub const COPY: Icon = Icon::new(&[
    Stroke::Rect((5., 1.), (9., 11.), 1.),
    Lines(&[(2., 5.), (2., 15.), (10., 15.)]),
]);
pub const EDIT: Icon = Icon::new(&[Lines(&[
    (2., 14.),
    (3., 11.),
    (12., 2.),
    (14., 4.),
    (5., 13.),
    (2., 14.),
])]);
pub const SHIELD: Icon = Icon::new(&[
    Lines(&[
        (8., 1.),
        (13., 3.),
        (13., 8.),
        (11., 12.),
        (8., 14.),
        (5., 12.),
        (3., 8.),
        (3., 3.),
        (8., 1.),
    ]),
    Lines(&[(8., 5.), (8., 8.)]),
    Dot((8., 10.), 0.7),
]);
pub const GEAR: Icon = Icon::new(&[
    Stroke::Circle((8., 8.), 2.2),
    Lines(&[
        (6.5, 1.),
        (9.5, 1.),
        (10., 3.),
        (12., 4.),
        (14., 4.),
        (15., 7.),
        (13., 8.),
        (13., 10.),
        (14., 12.),
        (12., 14.),
        (10., 13.),
        (8., 15.),
        (6., 14.),
        (5., 13.),
        (3., 14.),
        (1., 11.),
        (3., 9.),
        (3., 7.),
        (1., 6.),
        (2., 4.),
        (5., 4.),
        (6.5, 1.),
    ]),
]);
pub fn quiet(t: &Theme) -> Color {
    t.anchors.text.mix(t.anchors.text_muted, 0.54)
}
pub fn square(center: Point, d: f32) -> Rect {
    Rect::from_xywh(center.x - d / 2., center.y - d / 2., d, d)
}
pub fn line(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    rect: Rect,
    label: &str,
    font: &astra::TextStyle,
    color: Color,
) {
    if rect.width() <= 0. {
        return;
    }
    let layout = cache.get_elided(cx.fonts(), label, font, rect.width());
    cx.list().push_clip(rect);
    cx.list().text(
        Point::new(
            rect.x(),
            (rect.center().y - layout.size().height / 2.).round(),
        ),
        &layout,
        color,
    );
    cx.list().pop_clip();
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Card(&'static str),
    Icon,
    Navigation,
    Project,
    Thread,
    Chip,
    Compact,
    Choice,
    Option,
}
type Callback = Box<dyn FnMut(&mut EventCx<'_>, Signal<bool>)>;
pub struct Action {
    pub open: Signal<bool>,
    pub over: Signal<bool>,
    pub selected: Prop<bool>,
    pub reveal: Prop<bool>,
    pub note: Option<(&'static str, Signal<bool>)>,
    kind: Kind,
    name: Prop<String>,
    icon: Option<Icon>,
    act: Callback,
    cache: TextCache,
    time: TextCache,
    tween: Tween,
    cancelled: bool,
}
impl Action {
    fn font(&self, t: &Theme) -> astra::TextStyle {
        match self.kind {
            Kind::Chip => t.typography.body.clone().with_size(type_scale::SM),
            Kind::Compact | Kind::Choice | Kind::Option => t.typography.small.clone(),
            _ => t.typography.body.clone(),
        }
    }
    pub fn new(
        kind: Kind,
        name: impl Into<Prop<String>>,
        icon: Option<Icon>,
        act: impl FnMut(&mut EventCx<'_>, Signal<bool>) + 'static,
    ) -> Self {
        Self {
            kind,
            name: name.into(),
            icon,
            act: Box::new(act),
            selected: false.into(),
            open: signal(false),
            over: signal(false),
            reveal: false.into(),
            note: None,
            cache: Default::default(),
            time: Default::default(),
            tween: Tween::new(0.),
            cancelled: false,
        }
    }
    pub fn icon(
        name: &str,
        icon: Icon,
        act: impl FnMut(&mut EventCx<'_>, Signal<bool>) + 'static,
    ) -> Self {
        Self::new(Kind::Icon, name, Some(icon), act)
    }
    pub fn selected(mut self, selected: impl Into<Prop<bool>>) -> Self {
        self.selected = selected.into();
        self
    }
    pub fn tools(mut self, related: Signal<bool>, left: Action, right: Action) -> Element {
        let (over, l, r) = (self.over, left.open, right.open);
        self.reveal = memo(move || related.get() || over.get() || l.get() || r.get()).into();
        Element::new(self).child(left).child(right)
    }
}
impl Widget for Action {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let styles = cx.styles();
        let font = &self.font(&styles.theme);
        let h = match self.kind {
            Kind::Thread => 33.,
            Kind::Navigation | Kind::Project => 32.,
            Kind::Icon => 26.,
            _ => 28.,
        };
        if matches!(self.kind, Kind::Card(_)) {
            return SizeHint::new(Extent::expanding(0., 200.), Extent::fixed(106.));
        }
        let w = if self.kind == Kind::Icon {
            Extent::fixed(h)
        } else {
            let width = self
                .cache
                .get(cx.fonts(), &self.name.get(), font)
                .size()
                .width
                .ceil();
            let padding = match self.kind {
                Kind::Chip | Kind::Compact | Kind::Choice => 54.,
                Kind::Option => 20.,
                _ => 48.,
            };
            Extent::new(0., width + padding).with_max(f32::INFINITY)
        };
        SizeHint::new(w, Extent::fixed(h))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        if self.reveal.get() && cx.child_count() == 2 {
            let r = cx.rect();
            let x = r.max.x - 16.;
            for i in 0..2 {
                cx.place_child(
                    i,
                    square(Point::new(x - (1 - i) as f32 * 27., r.center().y), 24.),
                );
            }
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let styles = cx.styles();
        let t = &styles.theme;
        let a = t.anchors;
        let now = cx.elapsed();
        let active = self.open.get() || self.selected.get();
        let hot =
            cx.is_hovered() || cx.shows_focus() || self.kind == Kind::Thread && self.reveal.get();
        self.tween.set_target(
            if hot { 1. } else { 0. },
            now,
            t.motion.fast,
            t.motion.easing,
        );
        let hover = self.tween.value(now);
        if self.tween.is_running(now) {
            cx.animate()
        }
        let r = cx.rect();
        let mid = r.center().y;
        if let Kind::Card(desc) = self.kind {
            let ink = if active { a.accent } else { a.text };
            let edge = if active || cx.shows_focus() {
                a.accent.with_alpha(0.55)
            } else {
                a.border
            };
            cx.list().rounded_rect(
                r,
                12.,
                ink.with_alpha(if active { 0.12 } else { 0.04 * hover }),
                Some(Border::new(1., edge)),
            );
            if let Some(icon) = self.icon {
                icon.paint(
                    cx.list(),
                    Rect::from_xywh(r.x() + 14., r.y() + 14., 16., 16.),
                    a.text,
                )
            }
            line(
                cx,
                &mut self.cache,
                Rect::from_xywh(r.x() + 14., r.y() + 37., r.width() - 26., 22.),
                &self.name.get(),
                &t.typography.title,
                a.text,
            );
            let layout = self.time.get_wrapped(
                cx.fonts(),
                desc,
                &t.typography.small,
                Some((r.width() - 26.).max(1.)),
            );
            cx.list()
                .text(Point::new(r.x() + 14., r.y() + 62.), &layout, a.text_muted);
            return;
        }
        let round = matches!(
            self.kind,
            Kind::Chip | Kind::Compact | Kind::Choice | Kind::Option | Kind::Icon
        );
        let radius = if round { r.height() / 2. } else { 7. };
        let base = if active {
            if self.kind == Kind::Navigation {
                0.065
            } else {
                0.09
            }
        } else if self.kind == Kind::Choice {
            0.075
        } else {
            0.
        };
        let opacity = if cx.is_pressed() && !self.cancelled {
            0.135
        } else {
            base + (1. - base) * hover * 0.052
        };
        let border = if cx.shows_focus() {
            Some(Border::new(1., a.accent))
        } else if active && self.kind == Kind::Navigation {
            Some(Border::new(1., a.border))
        } else {
            None
        };
        let rect = if self.kind == Kind::Thread {
            r.inflate(0., -1.)
        } else {
            r
        };
        cx.list()
            .rounded_rect(rect, radius, a.text.with_alpha(opacity), border);
        let rest = match self.kind {
            Kind::Icon | Kind::Project | Kind::Chip => a.text_muted,
            Kind::Navigation => a.text,
            _ => quiet(t),
        };
        let color = rest.mix(
            if self.kind == Kind::Project {
                quiet(t)
            } else {
                a.text
            },
            if active { 1. } else { hover },
        );
        if self.kind == Kind::Icon {
            if let Some(icon) = self.icon {
                icon.paint(cx.list(), square(r.center(), 15.), color);
            }
            return;
        }
        cx.list().push_clip(r);
        let mut x = r.x() + if self.kind == Kind::Project { 8. } else { 10. };
        if let Some(icon) = self.icon {
            icon.paint(
                cx.list(),
                square(Point::new(x + 7., mid), 15.),
                if icon == Icon::PEAKS { a.accent } else { color },
            );
            x += match self.kind {
                Kind::Navigation => 24.,
                Kind::Project => 22.,
                _ => 19.,
            };
        }
        let mut end = r.max.x - 8.;
        if matches!(self.kind, Kind::Chip | Kind::Compact | Kind::Choice) {
            Icon::CHEVRON_DOWN.paint(cx.list(), square(Point::new(end - 5., mid), 11.), color);
            end -= 15.;
        }
        let reveal = self.reveal.get();
        if reveal {
            end -= 51.
        }
        if !reveal && let Some((label, unread)) = self.note {
            if unread.get() {
                let pos = Point::new(end - 8., mid);
                cx.list()
                    .fill_rounded_rect(square(pos, 14.), 7., a.accent.with_alpha(0.14));
                cx.list().fill_rounded_rect(square(pos, 6.), 3., a.accent);
                end -= 18.;
            } else {
                let time = self.time.get(cx.fonts(), label, &t.typography.small);
                end -= time.size().width;
                cx.list().text(
                    Point::new(end, (mid - time.size().height / 2.).round()),
                    &time,
                    quiet(t).mix(a.text_muted, 0.55),
                );
            }
            end -= 8.;
        }
        let name = self.name.get();
        let font = &self.font(t);
        if self.kind == Kind::Thread && reveal {
            let full = self.cache.get(cx.fonts(), &name, font);
            let at = Point::new(x, (mid - full.size().height / 2.).round());
            cx.list().push_clip(Rect::new(x, r.y(), end, r.max.y));
            cx.list().text(at, &full, color);
            if x + full.size().width > end - 14. {
                let bg = a.background.mix(a.text, opacity);
                for i in 0..18 {
                    cx.list().fill_rect(
                        Rect::from_xywh(end - 18. + i as f32, r.y() + 2., 1., r.height() - 4.),
                        bg.with_alpha((i + 1) as f32 / 18.),
                    );
                }
            }
            cx.list().pop_clip();
        } else {
            line(
                cx,
                &mut self.cache,
                Rect::new(x, r.y(), end, r.max.y),
                &name,
                font,
                color,
            );
        }
        cx.list().pop_clip();
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        match e {
            Event::PointerEnter => self.over.set_if_changed(true),
            Event::PointerLeave => self.over.set_if_changed(false),
            Event::PointerMove { .. } => {
                cx.set_cursor(CursorIcon::Pointer);
                return Propagation::Continue;
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => self.cancelled = false,
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                if !self.cancelled && cx.is_pressed() && cx.rect().contains(*position) {
                    (self.act)(cx, self.open)
                }
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) && cx.is_pressed() => {
                self.cancelled = true
            }
            Event::Key(k)
                if k.pressed
                    && !k.repeat
                    && (k.key.is(NamedKey::Enter) || k.key.is(NamedKey::Space)) =>
            {
                (self.act)(cx, self.open)
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Button
    }
    fn label(&self) -> Option<String> {
        Some(self.name.get_untracked())
    }
    fn value(&self) -> Option<String> {
        self.selected.get_untracked().then(|| "selected".into())
    }
}
