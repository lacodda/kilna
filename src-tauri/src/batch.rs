//! Batches going now (v0.178): many runs asked for in one gesture - a
//! profile action over the works ticked in the catalogue, a plugin's batch
//! command over a month, the screenshots pasted together - followed as one.
//!
//! Until v0.178 a batch was a count said once, when it was asked for:
//! "three started, seven queued". What went on after was a list of separate
//! runs, and nothing knew which of them belonged together - so the
//! dashboard's "Running now" could not say "2 of 5 · about a minute", and a
//! plugin's batch counted what was done while it dropped every line its runs
//! wrote about themselves. Here a batch is kept from the moment it is asked
//! for until its last item ends, item by item: waiting, running with the last
//! line it said, done, failed with why, or stopped before it got there.
//!
//! **Memory, not a table**, like the queue whose tasks it follows
//! ([`crate::assistant::queue`]): a batch is a gesture of this process's
//! window, and none outlives it.
//!
//! The registry says when it changes through a [`Watcher`], as the runs and
//! the queue do; the application turns that into one event carrying every
//! batch going (`commands::batches`).

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::activity::{Hook, Watcher};
use crate::error::Reason;

/// What a batch runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BatchOf {
    /// An action of the profile, asked of many subjects at once: the works
    /// ticked, the texts no score describes, the screenshots pasted, the
    /// phrases past what one task explains.
    Action { action: String },
    /// A plugin's batch command (v0.155).
    Plugin { executable: String, command: String },
}

/// Where one item of a batch stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ItemState {
    /// Not started: waiting for a slot.
    Waiting,
    Running,
    Done,
    Failed,
    /// Ended before it finished, or never started: stopped by hand, or
    /// dropped from the line. Not a failure, and not counted as one.
    Stopped,
}

impl ItemState {
    /// Whether nothing more will happen to it.
    pub fn is_over(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Stopped)
    }
}

/// One item of a batch.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct BatchItem {
    /// What the item is known by in its batch: a task's key, or the work a
    /// plugin runs on.
    pub key: String,
    /// The work it is about, when it is about one.
    pub work_id: Option<String>,
    /// What it is called: the work's title, the picture's name.
    pub title: String,
    pub state: ItemState,
    /// The last line its run said about itself, in its own words: a
    /// plugin's progress, or what it answered.
    pub line: Option<String>,
    /// How far it is, from 0 to 1, when its run says.
    pub share: Option<f64>,
    /// Why it failed.
    pub why: Option<Reason>,
}

/// A batch going now.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Batch {
    pub id: String,
    pub of: BatchOf,
    /// When it was asked for, RFC 3339: how long the rest will take is
    /// reckoned from how long the ended ones took since.
    pub started_at: String,
    pub items: Vec<BatchItem>,
}

impl Batch {
    /// Whether every item has ended.
    pub fn is_over(&self) -> bool {
        self.items.iter().all(|item| item.state.is_over())
    }

    fn item(&mut self, key: &str) -> Option<&mut BatchItem> {
        self.items.iter_mut().find(|item| item.key == key)
    }

    /// Whether an item by this key is still to end here.
    fn holds(&self, key: &str) -> bool {
        self.items
            .iter()
            .any(|item| item.key == key && !item.state.is_over())
    }
}

/// An item as a batch is asked for: what it is known by, the work, the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub key: String,
    pub work_id: Option<String>,
    pub title: String,
}

/// How often the lines a batch's runs write are said at most. A plugin may
/// write a line a frame; the window reads a few a second. A change of state
/// is always said at once.
const LINE_EVERY: Duration = Duration::from_millis(250);

/// A batch, and when it was last said.
struct Going {
    batch: Batch,
    said: Option<Instant>,
}

/// The batches going now, oldest first.
#[derive(Default)]
pub struct Batches {
    going: Mutex<Vec<Going>>,
    /// Told whenever a batch begins, moves or ends.
    watcher: Watcher,
}

impl Batches {
    pub fn new() -> Self {
        Self::default()
    }

    /// Who to tell when a batch changes.
    pub fn watch(&self, hook: Hook) {
        self.watcher.set(hook);
    }

    fn going(&self) -> MutexGuard<'_, Vec<Going>> {
        self.going
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Every batch going now, oldest first.
    pub fn list(&self) -> Vec<Batch> {
        self.going().iter().map(|one| one.batch.clone()).collect()
    }

    /// Follow a batch from now: every item waiting. Opened before the first
    /// of its runs starts, so that no run can end before its batch knows it.
    /// A batch of nothing is not kept, and an id already going is not opened
    /// twice.
    pub fn open(&self, id: &str, of: BatchOf, items: Vec<Asked>) {
        if items.is_empty() {
            return;
        }
        {
            let mut going = self.going();
            if going.iter().any(|one| one.batch.id == id) {
                return;
            }
            going.push(Going {
                batch: Batch {
                    id: id.to_owned(),
                    of,
                    started_at: crate::time::now(),
                    items: items
                        .into_iter()
                        .map(|asked| BatchItem {
                            key: asked.key,
                            work_id: asked.work_id,
                            title: asked.title,
                            state: ItemState::Waiting,
                            line: None,
                            share: None,
                            why: None,
                        })
                        .collect(),
                },
                said: Some(Instant::now()),
            });
        }
        self.watcher.changed();
    }

    /// Change one item of one batch, and say so - at once, or, for a line
    /// alone, no oftener than [`LINE_EVERY`]. A batch whose last item has
    /// ended is let go. Answers whether the item was found.
    fn change(
        &self,
        batch: Option<&str>,
        key: &str,
        line_only: bool,
        change: impl FnOnce(&mut BatchItem),
    ) -> bool {
        let say = {
            let mut going = self.going();
            let Some(at) = going.iter().position(|one| match batch {
                Some(id) => one.batch.id == id,
                // A task's key alone: the batch that still has it to end.
                // A plugin's items are works, not tasks, and never answer.
                None => matches!(one.batch.of, BatchOf::Action { .. }) && one.batch.holds(key),
            }) else {
                return false;
            };
            let one = &mut going[at];
            let Some(item) = one.batch.item(key) else {
                return false;
            };
            change(item);
            if one.batch.is_over() {
                going.remove(at);
                true
            } else if line_only && one.said.is_some_and(|said| said.elapsed() < LINE_EVERY) {
                false
            } else {
                one.said = Some(Instant::now());
                true
            }
        };
        if say {
            self.watcher.changed();
        }
        true
    }

    /// An item began to run.
    pub fn started(&self, batch: &str, key: &str) {
        self.change(Some(batch), key, false, |item| {
            item.state = ItemState::Running;
        });
    }

    /// A line an item's run said about itself while it runs, and how far it
    /// is when it says.
    pub fn said(&self, batch: &str, key: &str, line: Option<String>, share: Option<f64>) {
        self.change(Some(batch), key, true, |item| {
            if line.is_some() {
                item.line = line;
            }
            if share.is_some() {
                item.share = share;
            }
        });
    }

    /// An item ended: done with what it answered, failed with why, or
    /// stopped.
    pub fn ended(&self, batch: &str, key: &str, end: End) {
        self.change(Some(batch), key, false, |item| end.apply(item));
    }

    /// Leave an item out: it turned out not to be part of the batch - asked
    /// for already, or unable to start - and the batch is what went.
    pub fn forget(&self, batch: &str, key: &str) {
        let say = {
            let mut going = self.going();
            let Some(at) = going.iter().position(|one| one.batch.id == batch) else {
                return;
            };
            let before = going[at].batch.items.len();
            going[at].batch.items.retain(|item| item.key != key);
            let changed = going[at].batch.items.len() != before;
            if going[at].batch.items.is_empty() || going[at].batch.is_over() {
                going.remove(at);
            }
            changed
        };
        if say {
            self.watcher.changed();
        }
    }

    /// The task under `key` began to run - when it belongs to a batch.
    pub fn task_started(&self, key: &str) {
        self.change(None, key, false, |item| item.state = ItemState::Running);
    }

    /// The task under `key` ended - when it belongs to a batch.
    pub fn task_ended(&self, key: &str, end: End) {
        self.change(None, key, false, |item| end.apply(item));
    }
}

/// How an item ended.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    /// It did what it was asked; the line is what it said, when it said
    /// anything.
    Done(Option<String>),
    Failed(Reason),
    Stopped,
}

impl End {
    fn apply(self, item: &mut BatchItem) {
        match self {
            Self::Done(line) => {
                item.state = ItemState::Done;
                item.share = Some(1.0);
                if line.is_some() {
                    item.line = line;
                }
            }
            Self::Failed(why) => {
                item.state = ItemState::Failed;
                item.why = Some(why);
            }
            Self::Stopped => item.state = ItemState::Stopped,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn asked(key: &str) -> Asked {
        Asked {
            key: key.into(),
            work_id: Some(key.into()),
            title: key.to_uppercase(),
        }
    }

    fn action() -> BatchOf {
        BatchOf::Action {
            action: "critique".into(),
        }
    }

    fn states(batches: &Batches) -> Vec<Vec<ItemState>> {
        batches
            .list()
            .iter()
            .map(|batch| batch.items.iter().map(|item| item.state).collect())
            .collect()
    }

    fn counted(batches: &Batches) -> Arc<AtomicUsize> {
        let told = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&told);
        batches.watch(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        told
    }

    /// A batch is followed item by item, and let go when its last item ends.
    #[test]
    fn a_batch_is_kept_until_its_last_item_ends() {
        use ItemState::{Done, Failed, Running, Waiting};
        let batches = Batches::new();
        batches.open("b", action(), vec![asked("a"), asked("b"), asked("c")]);
        assert_eq!(states(&batches), [[Waiting, Waiting, Waiting]]);

        batches.task_started("a");
        batches.task_started("b");
        assert_eq!(states(&batches), [[Running, Running, Waiting]]);

        batches.task_ended("a", End::Done(None));
        batches.task_ended("b", End::Failed(Reason::of("error.unknown")));
        batches.task_started("c");
        assert_eq!(states(&batches), [[Done, Failed, Running]]);
        assert_eq!(
            batches.list()[0].items[1].why,
            Some(Reason::of("error.unknown"))
        );

        batches.task_ended("c", End::Done(None));
        assert!(batches.list().is_empty(), "over, and let go");
    }

    /// A task nobody batched - a click on one card - is nobody's item, and
    /// a plugin's items are works, never found by a task's key.
    #[test]
    fn a_task_of_no_batch_changes_nothing() {
        let batches = Batches::new();
        batches.open(
            "p",
            BatchOf::Plugin {
                executable: "kilna-plugin-render".into(),
                command: "render".into(),
            },
            vec![asked("w1")],
        );
        batches.task_started("w1");
        batches.task_ended("critique:w9", End::Done(None));
        assert_eq!(states(&batches), [[ItemState::Waiting]]);
    }

    /// A key asked for again after its batch ended belongs to the batch that
    /// still has it to end, not to the one where it is over.
    #[test]
    fn a_task_belongs_to_the_batch_that_still_holds_it() {
        use ItemState::{Done, Running, Waiting};
        let batches = Batches::new();
        batches.open("first", action(), vec![asked("a"), asked("b")]);
        batches.task_started("a");
        batches.task_ended("a", End::Done(None));
        batches.open("second", action(), vec![asked("a")]);

        batches.task_started("a");
        assert_eq!(states(&batches), [vec![Done, Waiting], vec![Running]]);
    }

    /// The lines a run writes are kept every time and said no oftener than
    /// a few times a second; a change of state is said at once.
    #[test]
    fn lines_are_kept_always_and_said_sparingly() {
        let batches = Batches::new();
        let told = counted(&batches);
        batches.open("p", action(), vec![asked("w1"), asked("w2")]);
        assert_eq!(told.load(Ordering::SeqCst), 1);

        batches.started("p", "w1");
        assert_eq!(told.load(Ordering::SeqCst), 2);
        for step in 1..=10 {
            batches.said("p", "w1", Some(format!("frame {step}")), Some(0.1));
        }
        assert_eq!(
            told.load(Ordering::SeqCst),
            2,
            "a burst of lines right after a change is not said line by line"
        );
        let item = batches.list()[0].items[0].clone();
        assert_eq!(item.line.as_deref(), Some("frame 10"));
        assert_eq!(item.share, Some(0.1));

        batches.ended("p", "w1", End::Done(Some("rendered".into())));
        assert_eq!(told.load(Ordering::SeqCst), 3);
        let item = batches.list()[0].items[0].clone();
        assert_eq!(item.line.as_deref(), Some("rendered"));
        assert_eq!(item.share, Some(1.0));
    }

    /// A line alone keeps the share a run said before, and a share alone the
    /// line.
    #[test]
    fn a_line_and_a_share_are_kept_apart() {
        let batches = Batches::new();
        batches.open("p", action(), vec![asked("w1"), asked("w2")]);
        batches.said("p", "w1", Some("encoding".into()), None);
        batches.said("p", "w1", None, Some(0.5));
        let item = batches.list()[0].items[0].clone();
        assert_eq!(item.line.as_deref(), Some("encoding"));
        assert_eq!(item.share, Some(0.5));
    }

    /// What turned out not to be part of a batch leaves it; a batch left
    /// with nothing, or with nothing still to end, is let go.
    #[test]
    fn a_forgotten_item_leaves_its_batch() {
        let batches = Batches::new();
        batches.open("b", action(), vec![asked("a"), asked("b")]);
        batches.task_started("a");
        batches.task_ended("a", End::Done(None));
        batches.forget("b", "b");
        assert!(batches.list().is_empty(), "nothing left to end");

        batches.open("c", action(), vec![asked("x")]);
        batches.forget("c", "x");
        assert!(batches.list().is_empty(), "nothing left at all");
    }

    /// A stopped item ends its share of the batch without counting as a
    /// failure.
    #[test]
    fn a_stopped_item_is_over_and_not_failed() {
        let batches = Batches::new();
        batches.open("b", action(), vec![asked("a"), asked("b")]);
        batches.task_ended("b", End::Stopped);
        let items = batches.list()[0].items.clone();
        assert_eq!(items[1].state, ItemState::Stopped);
        assert!(items[1].why.is_none());
        batches.task_ended("a", End::Stopped);
        assert!(batches.list().is_empty());
    }

    #[test]
    fn nothing_and_twice_are_not_batches() {
        let batches = Batches::new();
        let told = counted(&batches);
        batches.open("b", action(), Vec::new());
        assert!(batches.list().is_empty());
        assert_eq!(told.load(Ordering::SeqCst), 0);

        batches.open("b", action(), vec![asked("a")]);
        batches.open("b", action(), vec![asked("z")]);
        assert_eq!(batches.list().len(), 1);
        assert_eq!(batches.list()[0].items[0].key, "a");
    }
}
