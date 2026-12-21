//! The public handles: signals, memos, effects, trackers and scopes.

use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::runtime::{self, Kind, NodeId};

/// Makes a handle `!Send` and `!Sync`: the runtime is per thread.
type NotSend = PhantomData<*const ()>;

fn used_after_dispose(what: &str) -> ! {
    panic!("{what} used after the scope that owned it was disposed")
}

// ---- Signal -------------------------------------------------------------------------

/// A piece of state. Reading it inside a memo, an effect or a tracker subscribes that
/// computation; writing it updates them.
///
/// A signal is a small `Copy` handle. The value lives in the thread's reactive runtime
/// until the scope that created the signal is disposed.
pub struct Signal<T> {
    id: NodeId,
    _marker: PhantomData<fn() -> T>,
    _not_send: NotSend,
}

/// Creates a signal holding `value`, owned by the current scope.
pub fn signal<T: 'static>(value: T) -> Signal<T> {
    let id = runtime::create(Kind::Signal, Some(Rc::new(RefCell::new(value))), false);
    Signal {
        id,
        _marker: PhantomData,
        _not_send: PhantomData,
    }
}

impl<T: 'static> Signal<T> {
    fn cell(value: Option<Rc<dyn std::any::Any>>) -> Rc<dyn std::any::Any> {
        value.unwrap_or_else(|| used_after_dispose("a signal"))
    }

    /// A copy of the value, subscribing the current computation.
    #[must_use]
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// Calls `f` with the value, subscribing the current computation.
    ///
    /// `f` must not write this same signal.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let cell = Self::cell(runtime::read(self.id));
        let cell = cell.downcast_ref::<RefCell<T>>().expect("signal type");
        f(&cell.borrow())
    }

    /// A copy of the value, without subscribing.
    #[must_use]
    pub fn get_untracked(&self) -> T
    where
        T: Clone,
    {
        let cell = Self::cell(runtime::peek(self.id));
        cell.downcast_ref::<RefCell<T>>()
            .expect("signal type")
            .borrow()
            .clone()
    }

    /// The value, or `None` if the signal was disposed. Subscribes like [`get`](Self::get).
    #[must_use]
    pub fn try_get(&self) -> Option<T>
    where
        T: Clone,
    {
        let cell = runtime::read(self.id)?;
        let value = cell.downcast_ref::<RefCell<T>>()?.borrow().clone();
        Some(value)
    }

    /// Replaces the value and updates everything that read it.
    pub fn set(&self, value: T) {
        self.update(|v| *v = value);
    }

    /// Replaces the value only if it differs, so that equal writes cause no work.
    pub fn set_if_changed(&self, value: T)
    where
        T: PartialEq,
    {
        let cell = Self::cell(runtime::peek(self.id));
        let cell = cell.downcast_ref::<RefCell<T>>().expect("signal type");
        if *cell.borrow() != value {
            *cell.borrow_mut() = value;
            runtime::notify(self.id);
        }
    }

    /// Changes the value in place and updates everything that read it.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let cell = Self::cell(runtime::peek(self.id));
        f(&mut cell
            .downcast_ref::<RefCell<T>>()
            .expect("signal type")
            .borrow_mut());
        runtime::notify(self.id);
    }

    /// Whether the signal still exists.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::is_alive(self.id)
    }
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Signal<T> {}

impl<T> PartialEq for Signal<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Signal<T> {}

impl<T> fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Signal").field(&self.id).finish()
    }
}

// ---- Memo ---------------------------------------------------------------------------

/// A cached value derived from signals and other memos.
///
/// Computed lazily, on first read after a change. When it recomputes to a value equal to
/// the old one, nothing downstream runs.
pub struct Memo<T> {
    id: NodeId,
    _marker: PhantomData<fn() -> T>,
    _not_send: NotSend,
}

/// Creates a memo computing `f`, owned by the current scope.
pub fn memo<T: PartialEq + 'static>(f: impl Fn() -> T + 'static) -> Memo<T> {
    let value: Rc<RefCell<Option<T>>> = Rc::new(RefCell::new(None));
    let slot = Rc::clone(&value);
    let compute = Rc::new(move || {
        let new = f();
        let mut slot = slot.borrow_mut();
        let changed = slot.as_ref() != Some(&new);
        if changed {
            *slot = Some(new);
        }
        changed
    });
    let id = runtime::create(Kind::Memo(compute), Some(value), true);
    Memo {
        id,
        _marker: PhantomData,
        _not_send: PhantomData,
    }
}

impl<T: 'static> Memo<T> {
    /// A copy of the value, subscribing the current computation.
    #[must_use]
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// A copy of the value, without subscribing.
    #[must_use]
    pub fn get_untracked(&self) -> T
    where
        T: Clone,
    {
        runtime::update(self.id);
        let cell = runtime::peek(self.id).unwrap_or_else(|| used_after_dispose("a memo"));
        let cell = cell
            .downcast_ref::<RefCell<Option<T>>>()
            .expect("memo type");
        cell.borrow().clone().expect("memo computed")
    }

    /// Calls `f` with the value, subscribing the current computation.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        runtime::update(self.id);
        let cell = runtime::read(self.id).unwrap_or_else(|| used_after_dispose("a memo"));
        let cell = cell
            .downcast_ref::<RefCell<Option<T>>>()
            .expect("memo type");
        f(cell.borrow().as_ref().expect("memo computed"))
    }

    /// Whether the memo still exists.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::is_alive(self.id)
    }
}

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Memo<T> {}

impl<T> fmt::Debug for Memo<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Memo").field(&self.id).finish()
    }
}

// ---- Effect -------------------------------------------------------------------------

/// A side effect that reruns when what it read changes. Nodes it creates are owned by it
/// and disposed before each rerun.
#[derive(Clone, Copy)]
pub struct Effect {
    id: NodeId,
    _not_send: NotSend,
}

/// Runs `f` now, and again after any signal or memo it read changes. Owned by the current
/// scope.
pub fn effect(f: impl FnMut() + 'static) -> Effect {
    let f: Rc<RefCell<dyn FnMut()>> = Rc::new(RefCell::new(f));
    let id = runtime::create(Kind::Effect(f), None, true);
    runtime::update(id);
    Effect {
        id,
        _not_send: PhantomData,
    }
}

impl Effect {
    /// Stops the effect and disposes what it owns.
    pub fn dispose(self) {
        runtime::dispose(self.id);
    }

    /// Whether the effect still exists.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::is_alive(self.id)
    }
}

impl fmt::Debug for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Effect").field(&self.id).finish()
    }
}

// ---- Tracker ------------------------------------------------------------------------

/// Records what a piece of code reads and reports, once, when any of it changes.
///
/// This is how the UI learns that a widget needs layout or repaint: it runs the widget's
/// paint inside [`track`](Self::track), and the tracker's callback marks the widget dirty.
/// After reporting, the tracker is unsubscribed until it tracks again, so a widget that
/// is already dirty costs nothing however often its inputs change.
#[derive(Clone, Copy)]
pub struct Tracker {
    id: NodeId,
    _not_send: NotSend,
}

impl Tracker {
    /// A tracker that calls `on_change` when something it tracked changes. Owned by the
    /// current scope.
    pub fn new(on_change: impl Fn() + 'static) -> Self {
        let id = runtime::create(Kind::Tracker(Rc::new(on_change)), None, false);
        Self {
            id,
            _not_send: PhantomData,
        }
    }

    /// Runs `f`, replacing what the tracker watches with what `f` reads.
    pub fn track<R>(&self, f: impl FnOnce() -> R) -> R {
        if !runtime::is_alive(self.id) {
            return f();
        }
        runtime::as_observer(self.id, true, f)
    }

    /// Runs `f`, adding what it reads to what the tracker already watches.
    pub fn track_more<R>(&self, f: impl FnOnce() -> R) -> R {
        if !runtime::is_alive(self.id) {
            return f();
        }
        runtime::as_observer(self.id, false, f)
    }

    /// Stops tracking.
    pub fn dispose(self) {
        runtime::dispose(self.id);
    }
}

impl fmt::Debug for Tracker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Tracker").field(&self.id).finish()
    }
}

// ---- Scope --------------------------------------------------------------------------

/// Owns the reactive nodes created inside [`run`](Self::run). Disposing it disposes them
/// and its child scopes. A widget subtree has a scope, so removing the subtree frees its
/// state.
#[derive(Clone, Copy)]
pub struct Scope {
    id: NodeId,
    _not_send: NotSend,
}

impl Scope {
    /// A scope owned by the current scope, if any.
    #[must_use]
    pub fn new() -> Self {
        let id = runtime::create(Kind::Scope, None, false);
        Self {
            id,
            _not_send: PhantomData,
        }
    }

    /// Runs `f` with nodes created inside it owned by this scope.
    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        let owner = runtime::is_alive(self.id).then_some(self.id);
        runtime::as_owner(owner, f)
    }

    /// Disposes everything the scope owns, and the scope.
    pub fn dispose(self) {
        runtime::dispose(self.id);
    }

    /// Whether the scope still exists.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::is_alive(self.id)
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Scope").field(&self.id).finish()
    }
}
