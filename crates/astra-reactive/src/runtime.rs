//! The per-thread reactive graph.
//!
//! Nodes are signals, memos, effects, trackers and scopes, stored in an arena and addressed
//! by index and generation, so a handle to a disposed node is detected rather than reused.
//!
//! Propagation is push-pull. Writing a signal marks its direct subscribers dirty and
//! everything downstream of them "check". Effects and trackers that become dirty or check
//! are queued; flushing the queue brings each one up to date by first updating the memos
//! it depends on, in dependency order. A computation whose inputs did not actually change
//! (because a memo produced an equal value) is not run. So every computation runs at most
//! once per flush and never sees a half-updated graph.
//!
//! The runtime's own state is borrowed only for short bookkeeping steps. User closures
//! always run with no borrow held, so they may read and write signals freely.

use std::any::Any;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Identifies a node: arena slot plus the slot's generation when the node was created.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NodeId {
    index: u32,
    generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Clean,
    /// A source further upstream changed; the node may or may not need to rerun.
    Check,
    /// A direct source changed; the node must rerun.
    Dirty,
}

/// Recomputes a memo and reports whether its value changed.
pub(crate) type MemoFn = Rc<dyn Fn() -> bool>;
pub(crate) type EffectFn = Rc<RefCell<dyn FnMut()>>;
pub(crate) type NotifyFn = Rc<dyn Fn()>;

#[derive(Clone)]
pub(crate) enum Kind {
    Signal,
    Memo(MemoFn),
    Effect(EffectFn),
    Tracker(NotifyFn),
    Scope,
}

struct Node {
    generation: u32,
    alive: bool,
    kind: Kind,
    /// `RefCell<T>` for a signal, `RefCell<Option<T>>` for a memo.
    value: Option<Rc<dyn Any>>,
    state: State,
    sources: Vec<NodeId>,
    subscribers: Vec<NodeId>,
    owner: Option<NodeId>,
    owned: Vec<NodeId>,
    queued: bool,
}

#[derive(Default)]
struct Runtime {
    nodes: Vec<Node>,
    free: Vec<u32>,
    /// The computation currently reading: reads subscribe it.
    observer: Option<NodeId>,
    /// The node that owns nodes created now.
    owner: Option<NodeId>,
    queue: VecDeque<NodeId>,
    batch_depth: u32,
    flushing: bool,
}

thread_local! {
    static RUNTIME: RefCell<Runtime> = RefCell::new(Runtime::default());
}

fn with_rt<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with(|rt| f(&mut rt.borrow_mut()))
}

impl Runtime {
    fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes
            .get(id.index as usize)
            .filter(|n| n.alive && n.generation == id.generation)
    }

    fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes
            .get_mut(id.index as usize)
            .filter(|n| n.alive && n.generation == id.generation)
    }

    fn add_edge(&mut self, source: NodeId, observer: NodeId) {
        if source == observer || self.node(observer).is_none() {
            return;
        }
        let Some(s) = self.node_mut(source) else {
            return;
        };
        if !s.subscribers.contains(&observer) {
            s.subscribers.push(observer);
            if let Some(o) = self.node_mut(observer) {
                o.sources.push(source);
            }
        }
    }

    fn clear_sources(&mut self, id: NodeId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let sources = std::mem::take(&mut node.sources);
        for source in sources {
            if let Some(s) = self.node_mut(source)
                && let Some(pos) = s.subscribers.iter().position(|&x| x == id)
            {
                s.subscribers.swap_remove(pos);
            }
        }
    }

    /// Raises `id` to at least `state`, queues it if it reruns on its own, and marks
    /// everything downstream "check".
    fn mark(&mut self, id: NodeId, state: State) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        if node.state >= state {
            return;
        }
        node.state = state;
        let enqueue = matches!(node.kind, Kind::Effect(_) | Kind::Tracker(_)) && !node.queued;
        if enqueue {
            node.queued = true;
        }
        let subscribers = std::mem::take(&mut node.subscribers);
        if enqueue {
            self.queue.push_back(id);
        }
        for &sub in &subscribers {
            self.mark(sub, State::Check);
        }
        if let Some(node) = self.node_mut(id) {
            node.subscribers = subscribers;
        }
    }

    fn create(&mut self, kind: Kind, value: Option<Rc<dyn Any>>, state: State) -> NodeId {
        let owner = self.owner;
        let node = Node {
            generation: 0,
            alive: true,
            kind,
            value,
            state,
            sources: Vec::new(),
            subscribers: Vec::new(),
            owner,
            owned: Vec::new(),
            queued: false,
        };
        let id = if let Some(index) = self.free.pop() {
            let slot = &mut self.nodes[index as usize];
            let generation = slot.generation.wrapping_add(1);
            *slot = Node { generation, ..node };
            NodeId { index, generation }
        } else {
            self.nodes.push(node);
            NodeId {
                index: (self.nodes.len() - 1) as u32,
                generation: 0,
            }
        };
        if let Some(owner) = owner.and_then(|o| self.node_mut(o)) {
            owner.owned.push(id);
        }
        id
    }

    /// Disposes `id` and everything it owns. Values and closures are moved into `garbage`
    /// so the caller can drop them after releasing the runtime: their destructors may
    /// touch the runtime.
    fn dispose(&mut self, id: NodeId, garbage: &mut Vec<Box<dyn Any>>) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let owned = std::mem::take(&mut node.owned);
        for child in owned {
            self.dispose(child, garbage);
        }
        self.clear_sources(id);
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let subscribers = std::mem::take(&mut node.subscribers);
        node.alive = false;
        let owner = node.owner.take();
        if let Some(value) = node.value.take() {
            garbage.push(Box::new(value));
        }
        let kind = std::mem::replace(&mut node.kind, Kind::Scope);
        garbage.push(Box::new(kind));
        for sub in subscribers {
            if let Some(s) = self.node_mut(sub)
                && let Some(pos) = s.sources.iter().position(|&x| x == id)
            {
                s.sources.swap_remove(pos);
            }
        }
        if let Some(o) = owner.and_then(|o| self.node_mut(o))
            && let Some(pos) = o.owned.iter().position(|&x| x == id)
        {
            o.owned.swap_remove(pos);
        }
        self.free.push(id.index);
    }

    fn dispose_owned(&mut self, id: NodeId, garbage: &mut Vec<Box<dyn Any>>) {
        let owned = self
            .node_mut(id)
            .map(|n| std::mem::take(&mut n.owned))
            .unwrap_or_default();
        for child in owned {
            self.dispose(child, garbage);
        }
    }
}

// ---- Operations used by the public handles. Each borrows the runtime only briefly. ----

pub(crate) fn create(kind: Kind, value: Option<Rc<dyn Any>>, dirty: bool) -> NodeId {
    let state = if dirty { State::Dirty } else { State::Clean };
    with_rt(|rt| rt.create(kind, value, state))
}

pub(crate) fn is_alive(id: NodeId) -> bool {
    with_rt(|rt| rt.node(id).is_some())
}

/// Records that the current observer read `id`, and returns `id`'s value.
pub(crate) fn read(id: NodeId) -> Option<Rc<dyn Any>> {
    with_rt(|rt| {
        if let Some(observer) = rt.observer {
            rt.add_edge(id, observer);
        }
        rt.node(id).and_then(|n| n.value.clone())
    })
}

/// The value of `id` without subscribing.
pub(crate) fn peek(id: NodeId) -> Option<Rc<dyn Any>> {
    with_rt(|rt| rt.node(id).and_then(|n| n.value.clone()))
}

/// Tells the graph that signal `id` changed, and flushes unless batching.
pub(crate) fn notify(id: NodeId) {
    with_rt(|rt| {
        let subscribers = rt
            .node(id)
            .map(|n| n.subscribers.clone())
            .unwrap_or_default();
        for sub in subscribers {
            rt.mark(sub, State::Dirty);
        }
    });
    flush();
}

pub(crate) fn dispose(id: NodeId) {
    let mut garbage = Vec::new();
    with_rt(|rt| rt.dispose(id, &mut garbage));
    drop(garbage);
}

/// Brings `id` up to date: updates the memos it depends on, then reruns it if one of its
/// inputs really changed.
pub(crate) fn update(id: NodeId) {
    let state = with_rt(|rt| rt.node(id).map(|n| n.state));
    if state == Some(State::Check) {
        let sources = with_rt(|rt| rt.node(id).map(|n| n.sources.clone()).unwrap_or_default());
        for source in sources {
            let is_memo =
                with_rt(|rt| matches!(rt.node(source).map(|n| &n.kind), Some(Kind::Memo(_))));
            if is_memo {
                update(source);
            }
            if with_rt(|rt| rt.node(id).map(|n| n.state)) == Some(State::Dirty) {
                break;
            }
        }
    }
    let rerun = with_rt(|rt| {
        let node = rt.node_mut(id)?;
        let dirty = node.state == State::Dirty;
        node.state = State::Clean;
        Some(dirty)
    });
    if rerun == Some(true) {
        run(id);
    }
}

/// Runs a node's computation, tracking what it reads.
fn run(id: NodeId) {
    let Some(kind) = with_rt(|rt| rt.node(id).map(|n| n.kind.clone())) else {
        return;
    };
    match kind {
        Kind::Memo(compute) => {
            let changed = as_owner_and_observer(id, || compute());
            if changed {
                with_rt(|rt| {
                    let subscribers = rt
                        .node(id)
                        .map(|n| n.subscribers.clone())
                        .unwrap_or_default();
                    for sub in subscribers {
                        rt.mark(sub, State::Dirty);
                    }
                });
            }
        }
        Kind::Effect(f) => {
            as_owner_and_observer(id, || {
                (f.borrow_mut())();
            });
        }
        Kind::Tracker(notify) => {
            // A tracker reports once, then waits to be tracked again.
            with_rt(|rt| rt.clear_sources(id));
            notify();
        }
        Kind::Signal | Kind::Scope => {}
    }
}

/// Runs `f` with `id` as the observer and owner, after dropping what `id` read and owned
/// last time.
fn as_owner_and_observer<R>(id: NodeId, f: impl FnOnce() -> R) -> R {
    let mut garbage = Vec::new();
    let (observer, owner) = with_rt(|rt| {
        rt.clear_sources(id);
        rt.dispose_owned(id, &mut garbage);
        let saved = (rt.observer, rt.owner);
        rt.observer = Some(id);
        rt.owner = Some(id);
        saved
    });
    drop(garbage);
    let result = f();
    with_rt(|rt| {
        rt.observer = observer;
        rt.owner = owner;
    });
    result
}

/// Runs `f` with `id` as the observer only. With `replace`, what `id` read before is
/// forgotten; without, `f`'s reads are added to it.
pub(crate) fn as_observer<R>(id: NodeId, replace: bool, f: impl FnOnce() -> R) -> R {
    let saved = with_rt(|rt| {
        if replace {
            rt.clear_sources(id);
        }
        if let Some(node) = rt.node_mut(id) {
            node.state = State::Clean;
        }
        let saved = rt.observer;
        rt.observer = Some(id);
        saved
    });
    let result = f();
    with_rt(|rt| rt.observer = saved);
    result
}

/// Runs `f` with nodes created inside it owned by `id`.
pub(crate) fn as_owner<R>(id: Option<NodeId>, f: impl FnOnce() -> R) -> R {
    let saved = with_rt(|rt| std::mem::replace(&mut rt.owner, id));
    let result = f();
    with_rt(|rt| rt.owner = saved);
    result
}

/// Runs `f` without subscribing the current observer to anything it reads.
pub fn untrack<R>(f: impl FnOnce() -> R) -> R {
    let saved = with_rt(|rt| rt.observer.take());
    let result = f();
    with_rt(|rt| rt.observer = saved);
    result
}

/// Runs `f`, holding back effects and trackers until it returns, so that several writes
/// cause one update.
pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    with_rt(|rt| rt.batch_depth += 1);
    let result = f();
    with_rt(|rt| rt.batch_depth -= 1);
    flush();
    result
}

/// Runs queued effects and trackers until none are left. Does nothing inside a batch or
/// a flush already in progress.
fn flush() {
    let start = with_rt(|rt| {
        if rt.flushing || rt.batch_depth > 0 {
            false
        } else {
            rt.flushing = true;
            true
        }
    });
    if !start {
        return;
    }
    while let Some(id) = with_rt(|rt| {
        let id = rt.queue.pop_front()?;
        if let Some(node) = rt.node_mut(id) {
            node.queued = false;
        }
        Some(id)
    }) {
        update(id);
    }
    with_rt(|rt| rt.flushing = false);
}

/// The number of live reactive nodes on this thread. For tests and leak checks.
#[must_use]
pub fn live_nodes() -> usize {
    with_rt(|rt| rt.nodes.iter().filter(|n| n.alive).count())
}
