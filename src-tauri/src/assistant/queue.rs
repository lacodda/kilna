//! Tasks waiting for a slot.
//!
//! Only so many runs may be alive at once ([`Runs::limit`], three unless the
//! person said otherwise), and until now asking for one more was simply
//! refused. That is the right answer for a person
//! typing into the panel — they are watching, and being told the machine is
//! busy is information they can act on. It is the wrong answer for a bulk
//! action: ticking ten works and being handed three runs and seven errors is
//! not "the limit protected you", it is the feature not working.
//!
//! So a bulk action queues instead. What waits here is what a task *is* — the
//! action and the work — never a run, because there is no run yet. When a slot
//! frees, the next entry is started with exactly the call a single task would
//! have made; nothing downstream can tell the difference, which is the point.
//!
//! **The queue is memory, not a table.** A queued task has produced nothing
//! yet: no chat, no prompt, no row anywhere. Closing the application drops it,
//! and that is honest — the alternative is a workspace that starts spawning
//! CLI processes the moment it opens, for work asked of a session that is
//! gone.
//!
//! [`Runs::limit`]: super::run::Runs::limit

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

/// What a waiting task is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// An action on a work.
    Work(String),
    /// Phrases of a composition to be explained (v0.175): one batch of a
    /// list longer than one task takes, waiting its turn like any other.
    Phrases {
        composition: String,
        phrases: Vec<super::task::PhraseAsked>,
    },
    /// A screenshot of a comment to be read (v0.178): one picture of a
    /// batch pasted together, kept in the temporary folder until its turn.
    /// Until then a picture past the free slots was refused as "busy".
    Screenshot {
        path: std::path::PathBuf,
        channel: String,
        work_id: Option<String>,
    },
}

/// A task that has not started yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub subject: Subject,
    pub action: String,
    /// The person's day when the batch was asked for, for `{week}`: a task
    /// that waits past midnight still reads the week it was asked in.
    pub today: Option<String>,
    /// Asked for by nobody: a text scored by itself (FR-01). It waits behind
    /// everything a person asked for, and starts only while a slot would
    /// still be free after it - a person pressing a button never finds the
    /// machine busy with something they did not ask for.
    pub background: bool,
}

impl Pending {
    /// The key this task will run under, the same one a card builds.
    ///
    /// Waiting and running share a key space on purpose: it is what lets the
    /// same button say "working" whether the task is third in line or already
    /// talking to the CLI.
    pub fn key(&self) -> String {
        match &self.subject {
            Subject::Work(work_id) => super::task::key(&self.action, work_id),
            Subject::Phrases {
                composition,
                phrases,
            } => super::task::phrases_key(&self.action, composition, phrases),
            Subject::Screenshot { path, channel, .. } => {
                super::task::screenshot_key_of(&self.action, channel, path)
            }
        }
    }

    /// The work it is about, when it is about one. A screenshot pasted on a
    /// work is about that work's comments, not the work: its task's key is
    /// the channel's.
    pub fn work_id(&self) -> Option<&str> {
        match &self.subject {
            Subject::Work(work_id) => Some(work_id),
            Subject::Phrases { .. } | Subject::Screenshot { .. } => None,
        }
    }
}

/// Tasks waiting for a slot, oldest first.
#[derive(Default)]
pub struct Queue {
    waiting: Mutex<VecDeque<Pending>>,
    /// Told whenever a task joins or leaves the line (v0.107): a queue alone
    /// keeps the application busy, since closing would drop it.
    watcher: crate::activity::Watcher,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Who to tell when the line changes.
    pub fn watch(&self, hook: crate::activity::Hook) {
        self.watcher.set(hook);
    }

    fn waiting(&self) -> MutexGuard<'_, VecDeque<Pending>> {
        self.waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Put `task` at the back, unless it is already waiting.
    ///
    /// Returns whether it was added. The duplicate check is by key, matching
    /// the one the registry does for live runs: asking twice for the same
    /// action on the same work is one request, whichever side of the limit it
    /// lands on.
    pub fn push(&self, task: Pending) -> bool {
        {
            let mut waiting = self.waiting();
            let key = task.key();
            if waiting.iter().any(|held| held.key() == key) {
                return false;
            }
            if task.background {
                waiting.push_back(task);
            } else {
                // Ahead of whatever nobody asked for.
                let at = waiting
                    .iter()
                    .position(|held| held.background)
                    .unwrap_or(waiting.len());
                waiting.insert(at, task);
            }
        }
        self.watcher.changed();
        true
    }

    /// Take the oldest waiting task, if there is one.
    pub fn pop(&self) -> Option<Pending> {
        self.pop_within(true)
    }

    /// Take the next task that may start: the oldest a person asked for, or -
    /// when `background` says there is room for one - the oldest nobody did.
    pub fn pop_within(&self, background: bool) -> Option<Pending> {
        let next = {
            let mut waiting = self.waiting();
            match waiting.front() {
                Some(front) if front.background && !background => None,
                _ => waiting.pop_front(),
            }
        };
        if next.is_some() {
            self.watcher.changed();
        }
        next
    }

    /// Whether a task by this key is waiting.
    pub fn holds(&self, key: &str) -> bool {
        self.waiting().iter().any(|task| task.key() == key)
    }

    /// Keys of everything waiting, so a screen can show those buttons busy
    /// too.
    pub fn keys(&self) -> Vec<String> {
        self.waiting().iter().map(Pending::key).collect()
    }

    /// How many are waiting.
    pub fn len(&self) -> usize {
        self.waiting().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drop everything waiting and say what it was, by key: a batch those
    /// tasks belonged to counts them as stopped (v0.178).
    ///
    /// Used when a person cancels a batch: the runs already going are stopped
    /// by the registry, and this is the rest of that same gesture.
    pub fn clear(&self) -> Vec<String> {
        let held: Vec<String> = {
            let mut waiting = self.waiting();
            waiting.drain(..).map(|task| task.key()).collect()
        };
        if !held.is_empty() {
            self.watcher.changed();
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(action: &str, work: &str) -> Pending {
        Pending {
            subject: Subject::Work(work.into()),
            action: action.into(),
            today: None,
            background: false,
        }
    }

    #[test]
    fn what_nobody_asked_for_waits_behind_what_a_person_did_and_for_room() {
        let queue = Queue::new();
        let auto = |work: &str| Pending {
            background: true,
            ..task("score", work)
        };
        assert!(queue.push(auto("a")));
        assert!(queue.push(task("critique", "b")));
        assert!(queue.push(auto("c")));
        assert!(queue.push(task("critique", "d")));
        // The same score, asked for by hand while it waits, is one request.
        assert!(!queue.push(task("score", "a")));

        assert_eq!(
            queue.keys(),
            ["critique:b", "critique:d", "score:a", "score:c"]
        );
        // With no room to spare, only what a person asked for starts.
        assert_eq!(
            queue.pop_within(false).map(|t| t.key()).as_deref(),
            Some("critique:b")
        );
        assert_eq!(
            queue.pop_within(false).map(|t| t.key()).as_deref(),
            Some("critique:d")
        );
        assert_eq!(queue.pop_within(false), None);
        assert_eq!(queue.len(), 2, "the rest wait, they are not dropped");
        assert_eq!(
            queue.pop_within(true).map(|t| t.key()).as_deref(),
            Some("score:a")
        );
    }

    /// Phrases past what one task explains wait in the same line, each batch
    /// under the key its run will have (v0.175).
    #[test]
    fn a_batch_of_phrases_waits_under_its_own_key() {
        use super::super::task::{PHRASES_AT_ONCE, PhraseAsked, phrases_key};
        let phrases: Vec<PhraseAsked> = (0..PHRASES_AT_ONCE + 5)
            .map(|n| PhraseAsked {
                phrase: format!("phrase {n}"),
                count: 1,
            })
            .collect();
        let queue = Queue::new();
        for batch in phrases.chunks(PHRASES_AT_ONCE) {
            assert!(queue.push(Pending {
                subject: Subject::Phrases {
                    composition: "suno".into(),
                    phrases: batch.to_vec(),
                },
                action: "explain-phrases".into(),
                today: None,
                background: false,
            }));
        }
        assert_eq!(queue.len(), 2, "two batches, two keys");
        let second = phrases_key("explain-phrases", "suno", &phrases[PHRASES_AT_ONCE..]);
        assert!(queue.holds(&second));
        let first = queue.pop().unwrap();
        assert_eq!(first.work_id(), None);
        assert_eq!(
            first.key(),
            phrases_key("explain-phrases", "suno", &phrases[..PHRASES_AT_ONCE])
        );
    }

    /// A screenshot waits under the key its run will have: the channel's,
    /// with the picture's name, as a card's reading builds it (v0.178).
    #[test]
    fn a_screenshot_waits_under_the_key_its_run_will_have() {
        let queue = Queue::new();
        let shot = Pending {
            subject: Subject::Screenshot {
                path: std::path::PathBuf::from("shots").join("3f2a.png"),
                channel: " live: main ".into(),
                work_id: Some("w1".into()),
            },
            action: "read-comment".into(),
            today: Some("2026-12-08".into()),
            background: false,
        };
        let key = super::super::task::screenshot_key("read-comment", "live: main", "3f2a");
        assert_eq!(shot.key(), key);
        assert!(queue.push(shot.clone()));
        assert!(!queue.push(shot), "the same picture is one reading");
        assert!(queue.holds(&key));
        assert_eq!(queue.pop().unwrap().work_id(), None);
    }

    #[test]
    fn tasks_come_out_in_the_order_they_went_in() {
        let queue = Queue::new();

        queue.push(task("critique", "w1"));
        queue.push(task("critique", "w2"));
        queue.push(task("critique", "w3"));

        assert_eq!(queue.pop(), Some(task("critique", "w1")));
        assert_eq!(queue.pop(), Some(task("critique", "w2")));
        assert_eq!(queue.pop(), Some(task("critique", "w3")));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn the_same_task_is_not_queued_twice() {
        let queue = Queue::new();

        assert!(queue.push(task("critique", "w1")));
        assert!(!queue.push(task("critique", "w1")));

        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn the_same_action_on_another_work_is_a_different_task() {
        let queue = Queue::new();

        assert!(queue.push(task("critique", "w1")));
        assert!(queue.push(task("critique", "w2")));

        assert_eq!(queue.len(), 2);
    }

    #[test]
    fn another_action_on_the_same_work_is_a_different_task() {
        let queue = Queue::new();

        assert!(queue.push(task("critique", "w1")));
        assert!(queue.push(task("score", "w1")));

        assert_eq!(queue.len(), 2);
    }

    #[test]
    fn a_waiting_task_is_findable_by_its_key() {
        let queue = Queue::new();
        let waiting = task("critique", "w1");

        queue.push(waiting.clone());

        assert!(queue.holds(&waiting.key()));
        assert!(!queue.holds(&task("critique", "w2").key()));
    }

    /// A waiting key has to look exactly like a running one, or a button
    /// cannot use the two lists together.
    #[test]
    fn a_queued_key_matches_the_one_a_card_builds() {
        assert_eq!(
            task("critique", "w1").key(),
            super::super::task::key("critique", "w1")
        );
    }

    #[test]
    fn taking_a_task_stops_it_being_held() {
        let queue = Queue::new();
        let waiting = task("critique", "w1");
        queue.push(waiting.clone());

        let taken = queue.pop().unwrap();

        assert_eq!(taken, waiting);
        assert!(!queue.holds(&waiting.key()));
    }

    #[test]
    fn clearing_drops_everything_and_says_how_much() {
        let queue = Queue::new();
        queue.push(task("critique", "w1"));
        queue.push(task("critique", "w2"));

        assert_eq!(queue.clear(), ["critique:w1", "critique:w2"]);
        assert!(queue.is_empty());
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn clearing_an_empty_queue_is_nothing_happening() {
        let queue = Queue::new();

        assert!(queue.clear().is_empty());
    }

    /// The queue must refuse what the registry is already running, and the
    /// only thing making that possible is that both name a task the same way.
    /// If these ever diverge, a batch would queue a second copy of every task
    /// already going.
    #[test]
    fn a_queued_task_is_refused_by_the_key_the_registry_uses() {
        let queue = Queue::new();
        let running = super::super::task::key("critique", "w1");

        // What `start_tasks` does with a work already running: it holds the
        // registry's key and asks the queue about it.
        assert!(!queue.holds(&running));
        queue.push(task("critique", "w1"));
        assert!(
            queue.holds(&running),
            "the queue answers to the registry's key, or nothing can be deduplicated across the two"
        );
    }

    #[test]
    fn keys_list_everything_waiting() {
        let queue = Queue::new();
        queue.push(task("critique", "w1"));
        queue.push(task("score", "w2"));

        let keys = queue.keys();

        assert_eq!(keys.len(), 2);
        assert!(keys.contains(&super::super::task::key("critique", "w1")));
        assert!(keys.contains(&super::super::task::key("score", "w2")));
    }

    /// The window counts what is waiting from what it is told (v0.107):
    /// every change of the line is said once, and a change that did not
    /// happen - a duplicate turned away, a clear of nothing - is not.
    #[test]
    fn the_line_says_when_it_changes_and_only_then() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let queue = Queue::new();
        let told = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&told);
        queue.watch(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        let heard = || told.load(Ordering::SeqCst);

        assert!(queue.push(task("critique", "w1")));
        assert_eq!(heard(), 1);
        assert!(!queue.push(task("critique", "w1")));
        assert_eq!(heard(), 1, "a duplicate changes nothing");

        queue.push(task("score", "w2"));
        assert!(queue.pop().is_some());
        assert_eq!(heard(), 3);
        assert_eq!(queue.clear().len(), 1);
        assert_eq!(heard(), 4);

        assert!(queue.pop().is_none());
        assert!(queue.clear().is_empty());
        assert_eq!(heard(), 4, "nothing taken, nothing said");
    }
}
