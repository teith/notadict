//! Does the same with many things, with the help of other threads where there is enough to do.
//!
//! The helpers stay when they are done. Whoever makes a thread, or ends one, while Android moves the process between
//! groups stands still for tens of milliseconds, and it does that whenever a window opens: just when a word is wanted.

use std::{
    collections::VecDeque,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

/// With whoever has called.
const MOST: usize = 4;
/// To wake a helper takes a tenth of that.
const ALONE: Duration = Duration::from_micros(500);

/// Does the same with every item. What comes back is in their order.
pub fn each<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    if cfg!(target_family = "wasm") || items.len() < 2 {
        return items.into_iter().map(f).collect();
    }
    let mut done = Vec::new();
    let mut rest = items.into_iter().enumerate();
    // Mostly everything is known already. The longest work is in front, so this begins with the last one.
    let since = Instant::now();
    while since.elapsed() < ALONE {
        let Some((i, item)) = rest.next_back() else { break };
        done.push((i, f(item)));
    }
    let left = rest.len();
    let (rest, done) = (Mutex::new(rest), Mutex::new(done));
    with_help(if left < 2 { 0 } else { left.min(cores()).min(MOST) - 1 }, &|| loop {
        let next = lock(&rest).next();
        let Some((i, item)) = next else { break };
        let r = f(item);
        lock(&done).push((i, r));
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|x| x.0);
    done.into_iter().map(|x| x.1).collect()
}

/// The same with a few things that take long, the most urgent one first. Only with helpers who are there already: until
/// another one is made, the first thing may be done.
pub fn side_by_side<T: Send>(items: Vec<T>, f: impl Fn(T) + Sync) {
    let helpers = lock(&CREW.0).1.min(items.len().saturating_sub(1));
    let rest = Mutex::new(items.into_iter());
    with_help(helpers, &|| loop {
        let next = lock(&rest).next();
        let Some(item) = next else { break };
        f(item);
    });
}

/// The same work by several threads, which share it out among themselves.
pub fn together(hands: usize, work: impl Fn() + Sync) {
    with_help(hands.clamp(1, MOST) - 1, &work);
}

/// How many threads can work at once. Even asking for that takes a while.
pub fn cores() -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    *CORES.get_or_init(|| if cfg!(target_family = "wasm") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()) })
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Something that helpers may take part in.
struct Call {
    /// There as long as the call is not over, and after that until the last one who is busy with it has left.
    work: *const (dyn Fn() + Sync),
    state: Mutex<State>,
    left: Condvar,
}
#[derive(Default)]
struct State {
    over: bool,
    busy: usize,
    failed: bool,
}
// Any thread may do the work, and several at a time, for it is Sync.
unsafe impl Send for Call {}
unsafe impl Sync for Call {}

/// Calls that wait for a helper, one place for each, and how many helpers there are.
static CREW: (Mutex<(VecDeque<Arc<Call>>, usize)>, Condvar) = (Mutex::new((VecDeque::new(), 0)), Condvar::new());

/// Makes the helpers while nobody waits for them. A thread keeps the priority of the one that has made it, so that
/// should not be left to somebody who does something unimportant.
pub fn gather() {
    hire(cores().min(MOST) - 1);
}

/// Whoever wants helpers meanwhile neither waits for these nor makes others.
fn hire(helpers: usize) {
    let missing = {
        let crew = &mut lock(&CREW.0).1;
        let missing = helpers.saturating_sub(*crew);
        *crew += missing;
        missing
    };
    for _ in 0..missing {
        if std::thread::Builder::new().name("helper".into()).spawn(help).is_err() {
            lock(&CREW.0).1 -= 1;
        }
    }
}

/// Does the work here, and at the same time on up to `helpers` other threads, those that have time for it. Comes back
/// when all of them have finished.
fn with_help(helpers: usize, work: &(dyn Fn() + Sync)) {
    if helpers == 0 {
        return work();
    }
    // Only the lifetime changes. Nobody looks at it after `End`, which comes before this function is left in any way.
    let there = unsafe { std::mem::transmute::<&(dyn Fn() + Sync), *const (dyn Fn() + Sync)>(work) };
    let call = Arc::new(Call { work: there, state: Mutex::default(), left: Condvar::new() });
    let end = End(&call);
    lock(&CREW.0).0.extend((0..helpers).map(|_| call.clone()));
    CREW.1.notify_all();
    hire(helpers);
    work();
    drop(end);
    assert!(!lock(&call.state).failed, "a helper has failed");
}

/// Nobody begins with the work any more, and whoever has begun finishes it first.
struct End<'a>(&'a Call);
impl Drop for End<'_> {
    fn drop(&mut self) {
        let mut state = lock(&self.0.state);
        state.over = true;
        while state.busy > 0 {
            state = self.0.left.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

fn help() {
    loop {
        let mut crew = lock(&CREW.0);
        let call = loop {
            match crew.0.pop_front() {
                Some(call) => break call,
                None => crew = CREW.1.wait(crew).unwrap_or_else(PoisonError::into_inner),
            }
        };
        drop(crew);
        let mut state = lock(&call.state);
        if state.over {
            continue;
        }
        state.busy += 1;
        drop(state);
        // It is there while this one is counted as busy.
        let done = catch_unwind(AssertUnwindSafe(|| unsafe { (*call.work)() }));
        let mut state = lock(&call.state);
        state.busy -= 1;
        state.failed |= done.is_err();
        drop(state);
        call.left.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, sync::Barrier, thread};

    /// Enough of them for helpers to come.
    fn slow(n: u64) -> u64 {
        thread::sleep(Duration::from_micros(100 + n % 7 * 50));
        n * n
    }

    #[test]
    fn keeps_the_order_and_the_threads() {
        let ids = Mutex::new(HashSet::new());
        let count = |n: u64| {
            lock(&ids).insert(thread::current().id());
            slow(n)
        };
        for _ in 0..20 {
            assert_eq!(each((0..40).collect(), count), (0..40).map(|n| n * n).collect::<Vec<u64>>());
        }
        let ids = ids.into_inner().unwrap();
        assert!(ids.contains(&thread::current().id()) && ids.len() <= MOST, "{} threads", ids.len());
        assert_eq!(each(vec![3], slow), [9]);
        assert!(each(vec![], slow).is_empty());
    }

    #[test]
    fn no_more_of_them_than_wanted() {
        thread::scope(|s| (0..8).for_each(|_| _ = s.spawn(gather)));
        assert_eq!(lock(&CREW.0).1, cores().min(MOST) - 1);
    }

    #[test]
    fn many_at_a_time_and_one_in_another() {
        let sum = |n: u64| each((0..n).collect(), slow).iter().sum::<u64>();
        thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..5 {
                        let text = String::from("borrowed");
                        let all = each((10..22).collect(), |n| (sum(n), text.len()));
                        assert!(all.iter().zip(10..).all(|(got, n)| *got == ((0..n).map(|x| x * x).sum(), 8)));
                    }
                });
            }
        });
    }

    #[test]
    fn a_few_at_the_same_time() {
        side_by_side(vec![], |n| _ = slow(n));
        gather();
        let all = Barrier::new(cores().min(MOST));
        let (seen, ids) = (Mutex::new(vec![]), Mutex::new(vec![]));
        side_by_side((0..cores().min(MOST) as u64).collect(), |n| {
            all.wait();
            lock(&seen).push(n);
        });
        let mut seen = seen.into_inner().unwrap();
        seen.sort_unstable();
        assert_eq!(seen, (0..cores().min(MOST) as u64).collect::<Vec<_>>());
        together(cores().min(MOST), || _ = all.wait());
        together(0, || lock(&ids).push(thread::current().id()));
        assert_eq!(lock(&ids)[..], [thread::current().id()]);
    }

    #[test]
    fn a_failure_comes_back() {
        for bad in [0, 20, 39] {
            let all = catch_unwind(|| each((0..40).collect(), |n: u64| if n == bad { panic!("this one is bad") } else { slow(n) }));
            assert!(all.is_err());
        }
        assert_eq!(each((0..40).collect(), slow).len(), 40);
    }
}
