//! Behaviour of signals, memos, effects, trackers and scopes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use astra_reactive::{Scope, Tracker, batch, effect, live_nodes, memo, signal, untrack};

fn counter() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
    let c = Rc::new(Cell::new(0));
    (c.clone(), c)
}

#[test]
fn signals_read_and_write() {
    let s = signal(1);
    assert_eq!(s.get(), 1);
    s.set(2);
    assert_eq!(s.get(), 2);
    s.update(|v| *v += 3);
    assert_eq!(s.with(|v| *v * 10), 50);
}

#[test]
fn memos_are_lazy_and_cached() {
    let (runs, seen) = counter();
    let a = signal(2);
    let double = memo(move || {
        seen.set(seen.get() + 1);
        a.get() * 2
    });
    assert_eq!(runs.get(), 0, "not computed until read");
    assert_eq!(double.get(), 4);
    assert_eq!(double.get(), 4);
    assert_eq!(runs.get(), 1, "cached");
    a.set(5);
    assert_eq!(runs.get(), 1, "still lazy after a change");
    assert_eq!(double.get(), 10);
    assert_eq!(runs.get(), 2);
}

#[test]
fn effects_run_now_and_on_change_only() {
    let (runs, seen) = counter();
    let a = signal(0);
    let unrelated = signal(0);
    effect(move || {
        let _ = a.get();
        seen.set(seen.get() + 1);
    });
    assert_eq!(runs.get(), 1);
    a.set(1);
    assert_eq!(runs.get(), 2);
    unrelated.set(1);
    assert_eq!(runs.get(), 2);
}

#[test]
fn diamond_updates_once_and_consistently() {
    // a → b, a → c, (b, c) → d. One write to a must run d's effect once, never seeing b
    // and c from different moments.
    let a = signal(1);
    let b = memo(move || a.get() + 1);
    let c = memo(move || a.get() * 10);
    let d = memo(move || (b.get(), c.get()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    effect(move || sink.borrow_mut().push(d.get()));
    a.set(2);
    a.set(3);
    assert_eq!(*log.borrow(), [(2, 10), (3, 20), (4, 30)]);
}

#[test]
fn equal_memo_values_stop_propagation() {
    let (runs, seen) = counter();
    let n = signal(1);
    let odd = memo(move || n.get() % 2 == 1);
    effect(move || {
        let _ = odd.get();
        seen.set(seen.get() + 1);
    });
    n.set(3);
    n.set(5);
    assert_eq!(runs.get(), 1, "parity did not change");
    n.set(6);
    assert_eq!(runs.get(), 2);
}

#[test]
fn batches_coalesce_writes() {
    let (runs, seen) = counter();
    let a = signal(0);
    let b = signal(0);
    effect(move || {
        let _ = a.get() + b.get();
        seen.set(seen.get() + 1);
    });
    batch(|| {
        a.set(1);
        b.set(1);
        a.set(2);
    });
    assert_eq!(runs.get(), 2);
}

#[test]
fn dependencies_follow_the_branch_taken() {
    let (runs, seen) = counter();
    let use_a = signal(true);
    let a = signal(0);
    let b = signal(0);
    effect(move || {
        let _ = if use_a.get() { a.get() } else { b.get() };
        seen.set(seen.get() + 1);
    });
    b.set(1);
    assert_eq!(runs.get(), 1, "b is not read yet");
    use_a.set(false);
    assert_eq!(runs.get(), 2);
    a.set(1);
    assert_eq!(runs.get(), 2, "a is no longer read");
    b.set(2);
    assert_eq!(runs.get(), 3);
}

#[test]
fn effects_may_write_signals() {
    let a = signal(1);
    let doubled = signal(0);
    effect(move || doubled.set(a.get() * 2));
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    effect(move || sink.borrow_mut().push(doubled.get()));
    a.set(5);
    assert_eq!(*log.borrow(), [2, 10]);
}

#[test]
fn untrack_reads_without_subscribing() {
    let (runs, seen) = counter();
    let a = signal(0);
    let b = signal(0);
    effect(move || {
        let _ = a.get() + untrack(|| b.get());
        seen.set(seen.get() + 1);
    });
    b.set(1);
    assert_eq!(runs.get(), 1);
    a.set(1);
    assert_eq!(runs.get(), 2);
}

#[test]
fn disposing_a_scope_frees_its_nodes() {
    let before = live_nodes();
    let (runs, seen) = counter();
    let outside = signal(0);
    let scope = Scope::new();
    let inner = scope.run(|| {
        let inner = signal(1);
        effect(move || {
            let _ = outside.get() + inner.get();
            seen.set(seen.get() + 1);
        });
        let child = Scope::new();
        child.run(|| signal("nested"));
        inner
    });
    assert_eq!(runs.get(), 1);
    scope.dispose();
    assert!(!inner.is_alive());
    assert_eq!(inner.try_get(), None);
    outside.set(1);
    assert_eq!(runs.get(), 1, "the effect is gone");
    assert_eq!(live_nodes(), before + 1, "only `outside` remains");
}

#[test]
#[should_panic(expected = "disposed")]
fn reading_a_disposed_signal_panics() {
    let scope = Scope::new();
    let s = scope.run(|| signal(1));
    scope.dispose();
    let _ = s.get();
}

#[test]
fn effects_dispose_what_they_created_before_rerunning() {
    let trigger = signal(0);
    let created = Rc::new(RefCell::new(Vec::new()));
    let sink = created.clone();
    effect(move || {
        let _ = trigger.get();
        sink.borrow_mut().push(signal(()));
    });
    trigger.set(1);
    trigger.set(2);
    let created = created.borrow();
    assert!(!created[0].is_alive() && !created[1].is_alive());
    assert!(created[2].is_alive());
}

#[test]
fn trackers_report_once_until_tracked_again() {
    let (reports, seen) = counter();
    let a = signal(0);
    let tracker = Tracker::new(move || seen.set(seen.get() + 1));
    tracker.track(|| a.get());
    a.set(1);
    a.set(2);
    assert_eq!(reports.get(), 1, "reported once, then unsubscribed");
    tracker.track(|| a.get());
    a.set(3);
    assert_eq!(reports.get(), 2);
}

#[test]
fn trackers_ignore_memos_that_did_not_change() {
    let (reports, seen) = counter();
    let n = signal(10);
    let big = memo(move || n.get() > 5);
    let tracker = Tracker::new(move || seen.set(seen.get() + 1));
    tracker.track(|| big.get());
    n.set(20);
    assert_eq!(reports.get(), 0);
    n.set(1);
    assert_eq!(reports.get(), 1);
}

#[test]
fn set_if_changed_skips_equal_values() {
    let (runs, seen) = counter();
    let s = signal(String::from("a"));
    effect(move || {
        s.with(|_| ());
        seen.set(seen.get() + 1);
    });
    s.set_if_changed("a".into());
    assert_eq!(runs.get(), 1);
    s.set_if_changed("b".into());
    assert_eq!(runs.get(), 2);
}

#[test]
fn reading_a_memo_untracked_gives_the_new_value_and_does_not_subscribe() {
    let source = signal(1);
    let double = memo(move || source.get() * 2);
    let runs = Rc::new(Cell::new(0));
    let counter = Rc::clone(&runs);
    effect(move || {
        let _ = double.get_untracked();
        counter.set(counter.get() + 1);
    });
    source.set(5);
    assert_eq!(double.get_untracked(), 10);
    assert_eq!(runs.get(), 1);
}
