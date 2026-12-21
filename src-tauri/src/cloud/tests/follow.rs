//! A file the cloud holds, moved on the disk (v0.257, ADR 0152): the record
//! follows at once, the copy follows through a move in the queue, and the
//! bytes never come down.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::super::carry::Finished;
use super::super::follow;
use super::*;

const TAKE: &str = "2026-12/Low Tide.wav";
const MOVED: &str = "2026-12/takes/Low Tide.wav";

fn remote(written: &str) -> String {
    format!("{FOLDER}/{written}")
}

/// A space whose cloud holds `TAKE`, sent up from the disk.
fn sent() -> (Place, FolderCloud) {
    let place = place();
    let cloud = FolderCloud::new();
    place.lay(TAKE, b"a take");
    place.ask(TAKE, Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();
    assert_eq!(cloud.sent.get(), 1);
    (place, cloud)
}

impl Place {
    /// Move the file at `from` to `to` on the disk, and let the cloud
    /// follow as a gesture does.
    fn shift(&self, from: &str, to: &str) -> bool {
        let (from, to) = (local_of(&self.root, from), local_of(&self.root, to));
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::rename(&from, &to).unwrap();
        follow::moved(&self.conn, &self.profile_id, &self.root, &from, &to, AT).unwrap()
    }

    fn transfers(&self) -> Vec<queue::Transfer> {
        queue::list(&self.conn, &self.profile_id).unwrap()
    }

    fn known(&self, written: &str) -> Option<record::CloudFile> {
        record::get(&self.conn, &self.profile_id, &key_of(written)).unwrap()
    }
}

fn listing(cloud: &FolderCloud) -> Vec<Entry> {
    let cancel = AtomicBool::new(false);
    cloud
        .list(
            FOLDER,
            Run {
                limit: Duration::from_secs(5),
                cancel: &cancel,
                on_progress: &mut |_| {},
            },
        )
        .unwrap()
}

/// How many times the window was told the queue changed.
static TOLD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[test]
fn a_copy_asked_to_follow_wakes_the_runner_and_tells_the_window_at_once() {
    use std::sync::atomic::Ordering;
    queue::tell_with(|| {
        TOLD.fetch_add(1, Ordering::SeqCst);
    });
    let (place, _cloud) = sent();
    // Whatever woke it before is spent.
    queue::rest(Duration::ZERO);
    let told = TOLD.load(Ordering::SeqCst);

    assert!(place.shift(TAKE, MOVED));

    // A move waiting behind a transfer under way shows on its file now, not
    // once that transfer is over and the runner says so.
    assert!(
        TOLD.load(Ordering::SeqCst) > told,
        "the window was not told"
    );

    // Not a minute later, at the end of the runner's rest: a rename on the
    // disk asks no command of the cloud's that would wake it otherwise.
    let resting = std::time::Instant::now();
    queue::rest(Duration::from_secs(20));
    assert!(
        resting.elapsed() < Duration::from_secs(5),
        "the move left the runner resting"
    );
}

#[test]
fn a_file_moved_on_the_disk_takes_its_copy_along_without_sending_it_again() {
    let (place, cloud) = sent();

    assert!(place.shift(TAKE, MOVED), "the cloud held it");

    // At once: the file is up where it is now, and nothing where it was;
    // the record knows the copy is still where it went up.
    assert_eq!(place.standing(MOVED), Some(Standing::Up));
    assert_eq!(place.standing(TAKE), None);
    assert_eq!(place.known(MOVED).unwrap().remote, remote(TAKE));
    let waiting = place.transfers();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].direction, Direction::Move);
    assert_eq!(waiting[0].written, MOVED);
    assert_eq!(waiting[0].moved_from.as_deref(), Some(TAKE));
    assert_eq!(waiting[0].size, 6);

    let finished = place.carry_next(&cloud, Freed::Delete).unwrap();

    assert_eq!(finished, Finished::Moved);
    assert!(cloud.at(&remote(MOVED)).is_file());
    assert!(!cloud.at(&remote(TAKE)).exists(), "moved, not copied");
    assert_eq!(cloud.sent.get(), 1, "no byte went up again");
    assert_eq!(place.known(MOVED).unwrap().remote, remote(MOVED));
    assert!(place.transfers().is_empty());
    assert_eq!(place.standing(MOVED), Some(Standing::Up));
}

#[test]
fn a_file_the_cloud_does_not_hold_asks_for_no_move() {
    let place = place();
    place.lay(TAKE, b"never sent");

    assert!(!place.shift(TAKE, MOVED));

    assert!(place.transfers().is_empty());
    assert_eq!(place.standing(MOVED), None);
}

#[test]
fn a_file_moved_on_before_its_copy_followed_is_moved_once() {
    let (place, cloud) = sent();
    let further = "2026-12/kept/Low Tide.wav";

    place.shift(TAKE, MOVED);
    place.shift(MOVED, further);

    let waiting = place.transfers();
    assert_eq!(waiting.len(), 1, "one move, from where the copy is");
    assert_eq!(waiting[0].written, further);
    assert_eq!(waiting[0].moved_from.as_deref(), Some(TAKE));

    place.carry_next(&cloud, Freed::Delete).unwrap();
    assert!(cloud.at(&remote(further)).is_file());
    assert_eq!(place.standing(further), Some(Standing::Up));
}

#[test]
fn a_file_moved_back_before_its_copy_followed_asks_for_nothing() {
    let (place, _cloud) = sent();

    place.shift(TAKE, MOVED);
    place.shift(MOVED, TAKE);

    assert!(
        place.transfers().is_empty(),
        "the copy is where the file is"
    );
    assert_eq!(place.known(TAKE).unwrap().remote, remote(TAKE));
    assert_eq!(place.standing(TAKE), Some(Standing::Up));
}

#[test]
fn a_move_goes_before_what_was_asked_of_the_file_and_that_follows_it() {
    let (place, cloud) = sent();
    place.lay("2026-12/Dusk.wav", b"another");
    place.ask("2026-12/Dusk.wav", Direction::Up, false);
    // Freed when it is there: asked before the move, and asked of the file
    // where it is now.
    place.ask(TAKE, Direction::Up, true);

    place.shift(TAKE, MOVED);

    let waiting = place.transfers();
    assert_eq!(waiting.len(), 3);
    assert_eq!(waiting[0].direction, Direction::Move, "{waiting:?}");
    let freeing = waiting
        .iter()
        .find(|one| one.direction == Direction::Up && one.free)
        .unwrap();
    assert_eq!(freeing.written, MOVED, "the asking followed the file");

    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Moved
    );
    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Up
    );
    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Freed
    );
    assert_eq!(cloud.sent.get(), 2, "the moved file went up once, before");
    assert!(
        !local_of(&place.root, MOVED).exists(),
        "freed where it is now"
    );
    assert_eq!(place.standing(MOVED), Some(Standing::OnlyThere));
}

#[test]
fn a_copy_at_the_new_steps_already_is_taken_and_the_old_one_let_go() {
    let (place, cloud) = sent();
    place.shift(TAKE, MOVED);
    std::fs::create_dir_all(cloud.at(&remote(MOVED)).parent().unwrap()).unwrap();
    std::fs::copy(cloud.at(&remote(TAKE)), cloud.at(&remote(MOVED))).unwrap();

    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Moved
    );
    assert!(
        !cloud.at(&remote(TAKE)).exists(),
        "the copy left behind goes"
    );
    assert!(cloud.at(&remote(MOVED)).is_file());

    // Done already, its answer lost: nothing more to do.
    place.shift(MOVED, TAKE);
    std::fs::rename(cloud.at(&remote(MOVED)), cloud.at(&remote(TAKE))).unwrap();
    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Moved
    );
    assert_eq!(place.known(TAKE).unwrap().remote, remote(TAKE));
}

#[test]
fn a_move_onto_another_file_in_the_cloud_is_refused() {
    let (place, cloud) = sent();
    place.shift(TAKE, MOVED);
    std::fs::create_dir_all(cloud.at(&remote(MOVED)).parent().unwrap()).unwrap();
    std::fs::write(cloud.at(&remote(MOVED)), b"another file").unwrap();

    let refused = place.carry_next(&cloud, Freed::Delete).unwrap_err();

    assert_eq!(refused.refusal().map(|r| r.code), Some("cloud.moveTaken"));
    assert_eq!(
        std::fs::read(cloud.at(&remote(MOVED))).unwrap(),
        b"another file"
    );
    assert!(
        cloud.at(&remote(TAKE)).is_file(),
        "the copy stays where it was"
    );
    assert_eq!(place.transfers()[0].state, queue::TransferState::Failed);
}

#[test]
fn nothing_goes_up_over_a_copy_that_waits_to_follow_its_file() {
    let (place, cloud) = sent();
    place.shift(TAKE, MOVED);
    // The move failed, and a new file came to stand where the old one was.
    let waiting = place.transfers()[0].id.clone();
    queue::fail(&place.conn, &waiting, &serde_json::json!("offline"), AT).unwrap();
    place.lay(TAKE, b"a new take, longer");
    place.ask(TAKE, Direction::Up, false);

    let refused = place.carry_next(&cloud, Freed::Delete).unwrap_err();

    assert_eq!(refused.refusal().map(|r| r.code), Some("cloud.placeHeld"));
    assert_eq!(std::fs::read(cloud.at(&remote(TAKE))).unwrap(), b"a take");
}

#[test]
fn taking_stock_while_a_move_waits_keeps_the_copy_with_its_file() {
    let (place, cloud) = sent();
    place.shift(TAKE, MOVED);
    let media = tempfile::tempdir().unwrap();

    let stock = stock::take(
        &place.conn,
        &place.profile_id,
        &place.root,
        media.path(),
        FOLDER,
        &listing(&cloud),
        AT,
    )
    .unwrap();

    assert_eq!(stock.matched, 1);
    assert_eq!(stock.only_there, 0, "the copy is the moved file's");
    assert!(stock.lost.is_empty());
    assert_eq!(place.standing(MOVED), Some(Standing::Up));
    assert_eq!(place.standing(TAKE), None);
    assert_eq!(place.known(MOVED).unwrap().remote, remote(TAKE));
    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Moved
    );
}

#[test]
fn a_move_called_off_leaves_the_copy_only_there() {
    let (place, _cloud) = sent();
    place.shift(TAKE, MOVED);
    let waiting = place.transfers().remove(0);

    follow::called_off(
        &place.conn,
        &place.profile_id,
        waiting.moved_from.as_deref().unwrap(),
        &waiting.written,
    )
    .unwrap();

    assert_eq!(place.standing(TAKE), Some(Standing::OnlyThere));
    assert_eq!(place.standing(MOVED), None, "never sent from here");
}

#[test]
fn a_file_under_way_or_onto_another_copy_stays_where_it_is() {
    const RENAMED: &str = "2026-12/takes/Low Tide (kept).wav";
    let (place, _cloud) = sent();
    let (from, to) = (local_of(&place.root, TAKE), local_of(&place.root, RENAMED));
    let hindrance = |place: &Place| {
        follow::hindrance(&place.conn, &place.profile_id, &place.root, &from, &to)
            .unwrap()
            .and_then(|refused| {
                refused
                    .refusal()
                    .map(|r| format!("{} {}", r.code, r.params["name"].as_str().unwrap()))
            })
    };
    assert_eq!(hindrance(&place), None);

    // Named as it is: the file on its way is the one there now.
    let id = place.ask(TAKE, Direction::Up, true);
    queue::start(&place.conn, &id, AT).unwrap();
    assert_eq!(
        hindrance(&place).as_deref(),
        Some("cloud.underWay Low Tide.wav")
    );
    queue::done(&place.conn, &id).unwrap();

    // Named as it was to be: that name is the one taken.
    record::found(
        &place.conn,
        &place.profile_id,
        &Placed {
            key: key_of(RENAMED),
            written: RENAMED.into(),
            remote: remote(RENAMED),
        },
        12,
        false,
        AT,
    )
    .unwrap();
    assert_eq!(
        hindrance(&place).as_deref(),
        Some("cloud.nameTaken Low Tide (kept).wav")
    );
}

#[test]
fn the_files_of_a_folder_follow_it() {
    let place = place();
    let cloud = FolderCloud::new();
    for written in ["Songs/Low Tide/v1/take.wav", "Songs/Low Tide/cover.png"] {
        place.lay(written, written.as_bytes());
        place.ask(written, Direction::Up, false);
        place.carry_next(&cloud, Freed::Delete).unwrap();
    }
    place.lay("Songs/Low Tide Two/kept.wav", b"another work's");
    place.ask("Songs/Low Tide Two/kept.wav", Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();
    let (from, to) = (
        local_of(&place.root, "Songs/Low Tide"),
        local_of(&place.root, "Songs/High Tide"),
    );
    std::fs::rename(&from, &to).unwrap();

    let followed = follow::shifted(
        &place.conn,
        &place.profile_id,
        (&place.root, &place.root),
        &from,
        &to,
        AT,
    )
    .unwrap();

    assert_eq!(followed, 2, "a folder whose name begins alike is another");
    assert_eq!(
        place.standing("Songs/High Tide/v1/take.wav"),
        Some(Standing::Up)
    );
    assert_eq!(
        place.standing("Songs/Low Tide Two/kept.wav"),
        Some(Standing::Up)
    );
    place.carry_next(&cloud, Freed::Delete).unwrap();
    place.carry_next(&cloud, Freed::Delete).unwrap();
    assert!(cloud.at(&remote("Songs/High Tide/cover.png")).is_file());
    assert!(cloud.at(&remote("Songs/High Tide/v1/take.wav")).is_file());
    assert!(!cloud.at(&remote("Songs/Low Tide/cover.png")).exists());
    assert!(Path::new(&cloud.at(&remote("Songs/Low Tide Two/kept.wav"))).is_file());
}

#[test]
fn a_file_whose_copy_waits_to_follow_comes_down_from_where_the_copy_is() {
    let (place, cloud) = sent();
    place.shift(TAKE, MOVED);
    let waiting = place.transfers()[0].id.clone();
    queue::fail(&place.conn, &waiting, &serde_json::json!("offline"), AT).unwrap();
    std::fs::remove_file(local_of(&place.root, MOVED)).unwrap();
    assert_eq!(place.standing(MOVED), Some(Standing::OnlyThere));

    place.ask(MOVED, Direction::Down, false);
    assert_eq!(
        place.carry_next(&cloud, Freed::Delete).unwrap(),
        Finished::Down
    );

    assert_eq!(
        std::fs::read(local_of(&place.root, MOVED)).unwrap(),
        b"a take"
    );
    assert_eq!(place.standing(MOVED), Some(Standing::Up));
}
