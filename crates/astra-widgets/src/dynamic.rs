//! Dynamic: content that is built again when what it shows changes.

use astra_layout::SizeHint;
use astra_reactive::Scope;
use astra_ui::{Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget};

/// One child, replaced whenever the key it was built for changes.
///
/// Use it where the *kind* of content depends on state, such as a panel for the selected
/// object. Values that merely change belong in signals, which update widgets in place.
///
/// `key` runs in a tracked context: reading a signal there makes the content follow it.
/// `build` runs once per key. Signals it creates live as long as the content does.
pub struct Dynamic<K> {
    key: Box<dyn Fn() -> K>,
    build: Box<dyn FnMut(&K) -> Element>,
    shown: Option<(K, Scope)>,
}

impl<K: PartialEq + 'static> Dynamic<K> {
    /// Content built by `build` for the current `key`.
    pub fn new(key: impl Fn() -> K + 'static, build: impl FnMut(&K) -> Element + 'static) -> Self {
        Self {
            key: Box::new(key),
            build: Box::new(build),
            shown: None,
        }
    }

    fn is_current(&self, key: &K) -> bool {
        self.shown.as_ref().is_some_and(|(shown, _)| shown == key)
    }

    fn refresh(&mut self, cx: &mut EventCx<'_>) {
        let key = (self.key)();
        if self.is_current(&key) {
            return;
        }
        if let Some((_, scope)) = self.shown.take() {
            cx.replace_children([]);
            scope.dispose();
        }
        let scope = Scope::new();
        let element = scope.run(|| (self.build)(&key));
        cx.replace_children([element]);
        self.shown = Some((key, scope));
    }
}

impl<K: PartialEq + 'static> Widget for Dynamic<K> {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        self.refresh(cx);
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        cx.child_hints().first().copied().unwrap_or_default()
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        // The tree cannot change while it is painted; ask for an event to do it in.
        if !self.is_current(&(self.key)()) {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if matches!(event, Event::AnimationFrame { .. }) {
            self.refresh(cx);
            return Propagation::Stop;
        }
        Propagation::Continue
    }
}
