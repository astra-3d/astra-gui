//! The UI core, driven headlessly: layout, paint caching, reactive invalidation, input
//! routing, focus, layers, animation and semantics.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use astra_core::{Color, Key, Modifiers, NamedKey, Point, PointerButton, Rect, Size, Vec2};
use astra_layout::{BoxLayout, Extent, SizeHint};
use astra_reactive::{Signal, live_nodes, signal};
use astra_render::Command;
use astra_text::FontSystem;
use astra_ui::{
    ArrangeCx, Element, Event, EventCx, InputEvent, MeasureCx, PaintCx, Propagation, Role, Ui,
    Widget,
};

type Log = Rc<RefCell<Vec<String>>>;

/// A column of children.
struct Column(BoxLayout);

impl Widget for Column {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.0.measure(cx.child_hints())
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let mut rects = Vec::new();
        self.0.arrange(cx.child_hints(), cx.rect(), &mut rects);
        for (i, r) in rects.into_iter().enumerate() {
            cx.place_child(i, r);
        }
    }

    fn role(&self) -> Role {
        Role::Group
    }
}

/// A leaf whose height and colour come from signals, and which logs what happens to it.
struct Leaf {
    name: &'static str,
    height: Signal<f32>,
    color: Signal<Color>,
    focusable: bool,
    handles_press: bool,
    log: Log,
}

impl Leaf {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            height: signal(20.0),
            color: signal(Color::BLACK),
            focusable: false,
            handles_press: false,
            log: Rc::clone(log),
        }
    }

    fn focusable(mut self) -> Self {
        self.focusable = true;
        self
    }

    fn pressable(mut self) -> Self {
        self.handles_press = true;
        self
    }

    fn note(&self, what: &str) {
        self.log.borrow_mut().push(format!("{} {what}", self.name));
    }
}

impl Widget for Leaf {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        self.note("measure");
        SizeHint::new(
            Extent::expanding(0.0, 50.0),
            Extent::fixed(self.height.get()),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.note("paint");
        let rect = cx.rect();
        let color = self.color.get();
        cx.list().fill_rect(rect, color);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let what = match event {
            Event::PointerEnter => "enter",
            Event::PointerLeave => "leave",
            Event::PointerDown { .. } => "down",
            Event::PointerUp { .. } => "up",
            Event::PointerMove { .. } => "move",
            Event::FocusIn => "focus-in",
            Event::FocusOut => "focus-out",
            Event::Key(k) if k.pressed => "key",
            Event::AnimationFrame { elapsed } => {
                if *elapsed < Duration::from_millis(30) {
                    cx.request_animation();
                }
                "frame"
            }
            _ => return Propagation::Continue,
        };
        self.note(what);
        let stop = match event {
            Event::PointerDown { .. } | Event::PointerUp { .. } | Event::PointerMove { .. } => {
                self.handles_press
            }
            _ => false,
        };
        if stop {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    fn accepts_focus(&self) -> bool {
        self.focusable
    }

    fn role(&self) -> Role {
        Role::Button
    }

    fn label(&self) -> Option<String> {
        Some(self.name.to_owned())
    }
}

fn fonts() -> FontSystem {
    FontSystem::without_system_fonts()
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

struct Fixture {
    ui: Ui,
    log: Log,
    a_height: Signal<f32>,
    b_color: Signal<Color>,
}

/// A 200×100 window holding a column of three leaves, a, b and c, 20 high, spacing 5,
/// padding 10.
fn fixture() -> Fixture {
    let log: Log = Rc::default();
    let a = Leaf::new("a", &log).focusable().pressable();
    let b = Leaf::new("b", &log).focusable();
    let c = Leaf::new("c", &log).focusable();
    let (a_height, b_color) = (a.height, b.color);
    let column = Element::new(Column(
        BoxLayout::column()
            .with_spacing(5.0)
            .with_padding(astra_core::Insets::uniform(10.0)),
    ))
    .child(a)
    .child(b)
    .child(c);
    let mut ui = Ui::new(fonts(), column);
    ui.set_size(Size::new(200.0, 100.0));
    ui.frame(Duration::ZERO);
    take(&log);
    Fixture {
        ui,
        log,
        a_height,
        b_color,
    }
}

fn leaf(ui: &Ui, index: usize) -> astra_ui::WidgetId {
    ui.children(ui.root())[index]
}

#[test]
fn first_frame_lays_out_and_paints_everything() {
    let log: Log = Rc::default();
    let column = Element::new(Column(BoxLayout::column().with_spacing(5.0)))
        .child(Leaf::new("a", &log))
        .child(Leaf::new("b", &log));
    let mut ui = Ui::new(fonts(), column);
    ui.set_size(Size::new(100.0, 100.0));
    let (list, stats) = ui.frame(Duration::ZERO);
    assert_eq!(list.len(), 2);
    assert_eq!((stats.measured, stats.arranged, stats.painted), (3, 3, 3));
    let a = ui.children(ui.root())[0];
    let b = ui.children(ui.root())[1];
    assert_eq!(ui.rect(a), Some(Rect::from_xywh(0.0, 0.0, 100.0, 20.0)));
    assert_eq!(ui.rect(b), Some(Rect::from_xywh(0.0, 25.0, 100.0, 20.0)));
    assert!(!ui.needs_frame());
}

#[test]
fn an_idle_frame_does_nothing() {
    let mut f = fixture();
    assert!(!f.ui.needs_frame());
    let stats = f.ui.frame(Duration::ZERO).1;
    assert_eq!((stats.measured, stats.arranged, stats.painted), (0, 0, 0));
    assert!(take(&f.log).is_empty());
}

#[test]
fn a_paint_signal_repaints_only_its_widget() {
    let mut f = fixture();
    f.b_color.set(Color::WHITE);
    assert!(f.ui.needs_frame());
    let stats = f.ui.frame(Duration::ZERO).1;
    assert_eq!((stats.measured, stats.arranged, stats.painted), (0, 0, 1));
    assert_eq!(take(&f.log), ["b paint"]);
    // The assembled list carries the new colour in b's place.
    let list = f.ui.display_list();
    assert!(matches!(
        list.commands()[1],
        Command::RoundedRect { fill, .. } if fill == Color::WHITE
    ));
}

#[test]
fn a_layout_signal_relayouts_and_moves_siblings() {
    let mut f = fixture();
    f.a_height.set(30.0);
    let stats = f.ui.frame(Duration::ZERO).1;
    // a and the column measure again; b and c keep their hints but move.
    assert_eq!(stats.measured, 2);
    let log = take(&f.log);
    assert!(log.contains(&"a measure".to_owned()));
    assert!(!log.contains(&"b measure".to_owned()));
    assert!(
        log.contains(&"b paint".to_owned()),
        "moved widgets repaint: {log:?}"
    );
    let b = leaf(&f.ui, 1);
    assert_eq!(f.ui.rect(b), Some(Rect::from_xywh(10.0, 45.0, 180.0, 20.0)));
}

#[test]
fn setting_an_equal_value_through_set_if_changed_costs_nothing() {
    let f = fixture();
    f.b_color.set_if_changed(Color::BLACK);
    assert!(!f.ui.needs_frame());
}

#[test]
fn resizing_relayouts() {
    let mut f = fixture();
    f.ui.set_size(Size::new(300.0, 100.0));
    assert!(f.ui.needs_frame());
    f.ui.frame(Duration::ZERO);
    let c = leaf(&f.ui, 2);
    assert_eq!(f.ui.rect(c).map(|r| r.width()), Some(280.0));
}

#[test]
fn hover_enters_and_leaves_along_the_path() {
    let mut f = fixture();
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 15.0)));
    assert_eq!(take(&f.log), ["a enter", "a move"]);
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 40.0)));
    assert_eq!(take(&f.log), ["a leave", "b enter", "b move"]);
    // Between b and c, over the column only.
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 57.0)));
    assert_eq!(take(&f.log), ["b leave"]);
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 70.0)));
    f.ui.handle_input(InputEvent::PointerLeave);
    assert_eq!(take(&f.log), ["c enter", "c move", "c leave"]);
}

#[test]
fn a_handled_press_captures_the_pointer_until_release() {
    let mut f = fixture();
    let a = leaf(&f.ui, 0);
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 15.0)));
    f.ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: true,
    });
    assert_eq!(f.ui.pointer_capture(), Some(a));
    take(&f.log);
    // Moving over c still goes to a, and hover does not change while captured.
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 70.0)));
    assert_eq!(take(&f.log), ["a move"]);
    f.ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: false,
    });
    assert_eq!(f.ui.pointer_capture(), None);
    // Release goes to a, then hover catches up with where the pointer is.
    assert_eq!(take(&f.log), ["a up", "a leave", "c enter"]);
}

#[test]
fn clicking_focuses_and_tab_cycles() {
    let mut f = fixture();
    let (a, b, c) = (leaf(&f.ui, 0), leaf(&f.ui, 1), leaf(&f.ui, 2));
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 40.0)));
    f.ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: true,
    });
    assert_eq!(f.ui.focus(), Some(b));
    let tab = |ui: &mut Ui| {
        ui.handle_input(InputEvent::Key {
            key: Key::Named(NamedKey::Tab),
            pressed: true,
            repeat: false,
            text: None,
        });
    };
    tab(&mut f.ui);
    assert_eq!(f.ui.focus(), Some(c));
    tab(&mut f.ui);
    assert_eq!(f.ui.focus(), Some(a), "wraps around");
    f.ui.handle_input(InputEvent::Modifiers(Modifiers {
        shift: true,
        ..Modifiers::NONE
    }));
    tab(&mut f.ui);
    assert_eq!(f.ui.focus(), Some(c), "shift-tab goes back");
    let log = take(&f.log);
    let focus: Vec<&String> = log.iter().filter(|l| l.contains("focus")).collect();
    assert_eq!(
        focus,
        [
            "b focus-in",
            "b focus-out",
            "c focus-in",
            "c focus-out",
            "a focus-in",
            "a focus-out",
            "c focus-in"
        ]
    );
}

#[test]
fn keys_go_to_the_focused_widget() {
    let mut f = fixture();
    let b = leaf(&f.ui, 1);
    f.ui.set_focus(Some(b));
    take(&f.log);
    f.ui.handle_input(InputEvent::Key {
        key: Key::Character("x".into()),
        pressed: true,
        repeat: false,
        text: Some("x".into()),
    });
    assert_eq!(take(&f.log), ["b key"]);
}

/// A full-window layer that holds a popup and swallows presses outside it.
struct Overlay;

impl Widget for Overlay {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        cx.place_child(0, Rect::from_xywh(100.0, 0.0, 80.0, 40.0));
    }
}

#[test]
fn layers_are_hit_first_and_hold_tab() {
    let mut f = fixture();
    let log = Rc::clone(&f.log);
    let layer =
        f.ui.push_layer(Element::new(Overlay).child(Leaf::new("popup", &log).focusable()));
    let popup = f.ui.children(layer)[0];
    f.ui.frame(Duration::ZERO);
    assert_eq!(f.ui.hit_test(Point::new(150.0, 15.0)), Some(popup));
    // Outside the popup, the layer root covers the window.
    assert_eq!(f.ui.hit_test(Point::new(50.0, 15.0)), Some(layer));
    f.ui.handle_input(InputEvent::Key {
        key: Key::Named(NamedKey::Tab),
        pressed: true,
        repeat: false,
        text: None,
    });
    assert_eq!(f.ui.focus(), Some(popup));
    // The popup's drawing comes after the main tree's.
    let list = f.ui.display_list();
    assert_eq!(list.len(), 4);
    f.ui.remove(layer);
    assert_eq!(f.ui.focus(), None);
    assert!(f.ui.layers().is_empty());
    assert!(f.ui.needs_frame());
    assert_eq!(f.ui.frame(Duration::ZERO).0.len(), 3);
}

#[test]
fn removing_a_widget_disposes_its_reactive_state() {
    let before = live_nodes();
    let mut f = fixture();
    let during = live_nodes();
    assert!(during > before);
    let b = leaf(&f.ui, 1);
    f.ui.remove(b);
    assert!(!f.ui.contains(b));
    assert!(live_nodes() < during);
    // A signal created outside the widget belongs to its creator and survives, but the
    // removed widget no longer listens to it.
    assert!(f.b_color.is_alive());
    f.ui.frame(Duration::ZERO);
    f.b_color.set(Color::WHITE);
    assert!(!f.ui.needs_frame());
    let c = leaf(&f.ui, 1);
    assert_eq!(f.ui.rect(c).map(|r| r.min.y), Some(35.0));
    drop(f);
}

#[test]
fn animation_frames_run_until_the_widget_stops_asking() {
    let log: Log = Rc::default();
    let mut ui = Ui::new(fonts(), Leaf::new("x", &log));
    ui.set_size(Size::new(10.0, 10.0));
    ui.frame(Duration::ZERO);
    let root = ui.root();
    take(&log);
    // Kick the animation off from an event handler, as a widget would.
    struct Kick;
    impl Widget for Kick {
        fn mounted(&mut self, cx: &mut EventCx<'_>) {
            cx.request_animation();
        }
    }
    ui.add_child(root, Kick);
    assert!(ui.is_animating());
    let mut frames = 0;
    let mut t = Duration::ZERO;
    while ui.needs_frame() && frames < 10 {
        ui.frame(t);
        t += Duration::from_millis(16);
        frames += 1;
    }
    assert!(!ui.is_animating());
    assert!(frames < 10);
}

#[test]
fn self_driven_animation_stops() {
    let log: Log = Rc::default();
    struct Starter;
    impl Widget for Starter {
        fn mounted(&mut self, cx: &mut EventCx<'_>) {
            cx.request_animation();
        }
        fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
            if let Event::AnimationFrame { elapsed } = event
                && *elapsed < Duration::from_millis(40)
            {
                cx.request_animation();
            }
            Propagation::Continue
        }
    }
    let mut ui = Ui::new(fonts(), Element::new(Starter).child(Leaf::new("x", &log)));
    ui.set_size(Size::new(10.0, 10.0));
    let mut animated = 0;
    for i in 0..10 {
        animated += ui.frame(Duration::from_millis(16 * i)).1.animated;
    }
    // Frames at 0, 16 and 32 ask again; the one at 48 does not.
    assert_eq!(animated, 4);
    assert!(!ui.is_animating());
}

#[test]
fn semantics_describe_the_tree() {
    let mut f = fixture();
    let b = leaf(&f.ui, 1);
    f.ui.set_focus(Some(b));
    let nodes = f.ui.semantics();
    assert_eq!(nodes.len(), 4);
    assert_eq!(nodes[0].role, Role::Group);
    assert_eq!(nodes[2].label.as_deref(), Some("b"));
    assert_eq!(nodes[2].depth, 1);
    assert!(nodes[2].focused && nodes[2].focusable);
    assert_eq!(nodes[3].rect, Rect::from_xywh(10.0, 60.0, 180.0, 20.0));
}

#[test]
fn clipping_wraps_the_children() {
    let log: Log = Rc::default();
    let column = Element::new(Column(BoxLayout::column()))
        .clip(true)
        .child(Leaf::new("a", &log));
    let mut ui = Ui::new(fonts(), column);
    ui.set_size(Size::new(50.0, 50.0));
    let list = ui.frame(Duration::ZERO).0;
    assert!(matches!(list.commands()[0], Command::PushClip { .. }));
    assert!(matches!(list.commands()[2], Command::PopClip));
}

#[test]
fn widgets_can_be_downcast() {
    let mut f = fixture();
    let a = leaf(&f.ui, 0);
    assert_eq!(f.ui.widget::<Leaf>(a).map(|l| l.name), Some("a"));
    assert!(f.ui.widget::<Column>(a).is_none());
    f.ui.widget_mut::<Leaf>(a).unwrap().name = "renamed";
    assert_eq!(f.ui.semantics()[1].label.as_deref(), Some("renamed"));
}

#[test]
fn signals_created_in_mounted_die_with_the_widget() {
    struct Owner(Rc<RefCell<Option<Signal<u32>>>>);
    impl Widget for Owner {
        fn mounted(&mut self, _cx: &mut EventCx<'_>) {
            *self.0.borrow_mut() = Some(signal(7));
        }
    }
    let slot = Rc::default();
    let mut ui = Ui::new(fonts(), Element::new(Column(BoxLayout::column())));
    let root = ui.root();
    let id = ui.add_child(root, Owner(Rc::clone(&slot)));
    let owned = slot.borrow().expect("mounted ran");
    assert!(owned.is_alive());
    ui.remove(id);
    assert!(!owned.is_alive());
}

#[test]
fn hover_and_focus_changes_repaint_the_widgets_involved() {
    let mut f = fixture();
    f.ui.handle_input(InputEvent::PointerMove(Point::new(50.0, 15.0)));
    take(&f.log);
    let stats = f.ui.frame(Duration::ZERO).1;
    // a, and the column it sits in, both gained hover.
    assert_eq!(stats.painted, 2);
    assert_eq!(take(&f.log), ["a paint"]);
    let c = leaf(&f.ui, 2);
    f.ui.set_focus(Some(c));
    take(&f.log);
    f.ui.frame(Duration::ZERO);
    assert_eq!(take(&f.log), ["c paint"]);
}

#[test]
fn a_theme_change_updates_only_widgets_that_read_it() {
    struct Themed(Log);
    impl Widget for Themed {
        fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
            SizeHint::fixed(Size::new(50.0, 10.0))
        }
        fn paint(&mut self, cx: &mut PaintCx<'_>) {
            let color = cx.styles().palette.anchors.surface;
            self.0.borrow_mut().push("themed paint".into());
            let rect = cx.rect();
            cx.list().fill_rect(rect, color);
        }
    }
    let log: Log = Rc::default();
    let column = Element::new(Column(BoxLayout::column()))
        .child(Themed(Rc::clone(&log)))
        .child(Leaf::new("plain", &log));
    let mut ui = Ui::new(fonts(), column);
    ui.set_size(Size::new(50.0, 50.0));
    ui.frame(Duration::ZERO);
    take(&log);
    ui.set_theme(astra_style::Theme::light());
    assert!(ui.needs_frame());
    let stats = ui.frame(Duration::ZERO).1;
    assert_eq!(stats.painted, 1);
    assert_eq!(take(&log), ["themed paint"]);
    assert!(matches!(
        ui.display_list().commands()[0],
        Command::RoundedRect { fill, .. } if fill == astra_style::Theme::light().anchors.surface
    ));
}

#[test]
fn dropping_the_ui_frees_its_reactive_state() {
    let before = live_nodes();
    let f = fixture();
    // The fixture's own signals were created outside the UI and outlive it.
    let outside = 6;
    assert!(live_nodes() > before + outside);
    drop(f.ui);
    assert_eq!(live_nodes(), before + outside);
}

// ---- Timers and transient layers ----------------------------------------------------

/// Starts a timer of `after` when pressed, and logs when it runs out.
struct Alarm {
    after: Duration,
    log: Log,
}

impl Widget for Alarm {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::fixed(Size::new(50.0, 20.0))
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown { .. } => {
                let id = cx.start_timer(self.after);
                self.log.borrow_mut().push(format!("start {id:?}"));
                Propagation::Stop
            }
            Event::Timer(id) => {
                self.log
                    .borrow_mut()
                    .push(format!("ring {id:?} at {:?}", cx.elapsed()));
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

fn click(ui: &mut Ui, at: Point) {
    ui.handle_input(InputEvent::PointerMove(at));
    for pressed in [true, false] {
        ui.handle_input(InputEvent::PointerButton {
            button: PointerButton::Primary,
            pressed,
        });
    }
}

#[test]
fn timers_run_out_at_their_time_without_frames_in_between() {
    let log = Log::default();
    let alarm = Alarm {
        after: Duration::from_millis(500),
        log: log.clone(),
    };
    let mut ui = Ui::new(FontSystem::without_system_fonts(), alarm);
    ui.set_size(Size::new(100.0, 100.0));
    ui.frame(Duration::ZERO);
    // The press comes at 2 s; the clock is set first, as the runner does.
    ui.set_time(Duration::from_secs(2));
    click(&mut ui, Point::new(10.0, 10.0));
    assert_eq!(ui.next_timer(), Some(Duration::from_millis(2500)));
    // Nothing to draw while it runs: no animation frames.
    ui.frame(Duration::from_millis(2016));
    assert!(!ui.needs_frame() && !ui.is_animating());
    ui.set_time(Duration::from_millis(2499));
    assert!(!ui.needs_frame());
    ui.set_time(Duration::from_millis(2500));
    assert!(ui.needs_frame(), "a timer has run out");
    ui.frame(Duration::from_millis(2500));
    assert_eq!(ui.next_timer(), None);
    assert_eq!(
        *log.borrow(),
        ["start TimerId(0)", "ring TimerId(0) at 2.5s"].map(String::from)
    );
    // Time does not go back.
    ui.set_time(Duration::from_secs(1));
    ui.frame(Duration::from_secs(1));
    click(&mut ui, Point::new(10.0, 10.0));
    assert_eq!(ui.next_timer(), Some(Duration::from_secs(3)));
}

#[test]
fn removing_a_widget_cancels_its_timers() {
    let log = Log::default();
    let root = Element::new(Column(BoxLayout::column())).child(Alarm {
        after: Duration::from_millis(100),
        log: log.clone(),
    });
    let mut ui = Ui::new(FontSystem::without_system_fonts(), root);
    ui.set_size(Size::new(100.0, 100.0));
    ui.frame(Duration::ZERO);
    click(&mut ui, Point::new(10.0, 10.0));
    let alarm = ui.children(ui.root())[0];
    ui.remove(alarm);
    assert_eq!(ui.next_timer(), None);
    ui.frame(Duration::from_secs(1));
    assert_eq!(log.borrow().len(), 1, "started, never rang");
}

#[test]
fn transient_layers_take_no_pointer_or_focus_and_close_on_input() {
    let log = Log::default();
    let root = Element::new(Column(BoxLayout::column()))
        .child(Leaf::new("a", &log).focusable().pressable())
        .child(Leaf::new("b", &log).focusable());
    let mut ui = Ui::new(FontSystem::without_system_fonts(), root);
    ui.set_size(Size::new(100.0, 100.0));
    ui.frame(Duration::ZERO);
    let a = ui.children(ui.root())[0];
    let b = ui.children(ui.root())[1];
    // A layer over everything, which would take the pointer if it were not transient.
    let tip = ui.push_transient_layer(Leaf::new("tip", &log).pressable());
    ui.frame(Duration::ZERO);
    assert_eq!(ui.hit_test(Point::new(10.0, 10.0)), Some(a));
    // Tab still walks the tree below.
    ui.set_focus(Some(a));
    ui.frame(Duration::ZERO);
    assert!(ui.layers().contains(&tip), "focus changes do not close it");
    // A key closes it, and is still delivered.
    ui.handle_input(InputEvent::Key {
        key: Key::Named(NamedKey::Tab),
        pressed: true,
        repeat: false,
        text: None,
    });
    assert!(ui.layers().is_empty());
    assert_eq!(ui.focus(), Some(b));
    // So does a press, which reaches the widget beneath.
    ui.push_transient_layer(Leaf::new("tip", &log));
    log.borrow_mut().clear();
    click(&mut ui, Point::new(10.0, 10.0));
    assert!(ui.layers().is_empty());
    assert!(
        log.borrow().iter().any(|l| l == "a down"),
        "{:?}",
        log.borrow()
    );
}

/// Locks the pointer when it is pressed, and gives it back with Escape.
struct Look(Rc<RefCell<Vec<Event>>>);

impl Widget for Look {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 50.0), Extent::fixed(40.0))
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        self.0.borrow_mut().push(event.clone());
        match event {
            Event::PointerDown { .. } => cx.lock_pointer(true),
            Event::Key(k) if k.key.is(NamedKey::Escape) => cx.lock_pointer(false),
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

#[test]
fn a_locked_pointer_only_tells_how_far_it_moved() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let own = Rc::clone(&heard);
    let mut ui = Ui::new(FontSystem::new(), Look(own));
    ui.set_size(Size::new(100.0, 100.0));
    ui.frame(Duration::ZERO);
    let press = |ui: &mut Ui| {
        ui.handle_input(InputEvent::PointerMove(Point::new(5.0, 5.0)));
        for pressed in [true, false] {
            ui.handle_input(InputEvent::PointerButton {
                button: PointerButton::Primary,
                pressed,
            });
        }
    };
    let motion = InputEvent::PointerMotion(Vec2::new(3.0, -2.0));
    let moved = Event::PointerMotion {
        delta: Vec2::new(3.0, -2.0),
    };
    ui.handle_input(motion.clone());
    assert!(!ui.is_pointer_locked() && heard.borrow().is_empty());
    press(&mut ui);
    assert!(ui.is_pointer_locked());
    heard.borrow_mut().clear();
    ui.handle_input(InputEvent::PointerMove(Point::new(9.0, 9.0)));
    ui.handle_input(motion.clone());
    assert_eq!(*heard.borrow(), [moved]);
    ui.handle_input(InputEvent::Key {
        key: Key::Named(NamedKey::Escape),
        pressed: true,
        repeat: false,
        text: None,
    });
    assert!(!ui.is_pointer_locked());
    // Another window comes to the front.
    press(&mut ui);
    assert!(ui.is_pointer_locked());
    ui.handle_input(InputEvent::WindowFocusLost);
    assert!(!ui.is_pointer_locked());
}
