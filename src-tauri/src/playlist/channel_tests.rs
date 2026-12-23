use std::collections::HashSet;

use rusqlite::Connection;

use super::*;
use crate::actions;
use crate::fixtures;
use crate::playlist::{self, NewPlaylist, PlaylistOrder, PlaylistPatch};
use crate::release::{Availability, Release};

/// A space with clips on the channel and playlists of them, and the channel
/// as a plugin reads it.
struct Bench {
    conn: Connection,
    profile_id: String,
    linked: HashSet<String>,
}

impl Bench {
    /// Clips out on the days of January, one after another.
    fn new(titles: &[&str]) -> Self {
        let (conn, profile_id) = fixtures::workspace();
        let clips: Vec<Release> = titles
            .iter()
            .enumerate()
            .map(|(at, title)| {
                let work = fixtures::video(&conn, &profile_id, title);
                let day = format!("2026-01-{:02}", at + 1);
                fixtures::release(&conn, &work.id, "youtube", Some(&day))
            })
            .collect();
        Self {
            linked: clips.iter().map(|one| one.id.clone()).collect(),
            conn,
            profile_id,
        }
    }

    fn id(&self, title: &str) -> String {
        let space = self.space();
        let found = space.releases.values().find(|item| item.title == title);
        found.unwrap().release_id.clone()
    }

    fn playlist(&self, title: &str, releases: &[&str]) -> String {
        let made = actions::playlist::create(
            &self.conn,
            NewPlaylist {
                title: title.into(),
                ..NewPlaylist::default()
            },
        )
        .unwrap();
        for one in releases {
            actions::playlist::add(&self.conn, &made.id, &self.id(one)).unwrap();
        }
        made.id
    }

    fn edit(&self, id: &str, patch: PlaylistPatch) {
        actions::playlist::update(&self.conn, id, patch).unwrap();
    }

    fn space(&self) -> Space {
        Space::with(&self.conn, &self.profile_id, self.linked.clone()).unwrap()
    }

    /// The channel's playlist, of the named releases; a name of none is a
    /// video kilna does not know.
    fn there(&self, page: &str, title: &str, releases: &[&str]) -> ChannelPlaylist {
        let space = self.space();
        ChannelPlaylist {
            id: page.into(),
            url: format!("https://video.example/playlist?list={page}"),
            title: title.into(),
            description: String::new(),
            state: "open".into(),
            playlist: None,
            items: Some(
                releases
                    .iter()
                    .map(|name| ChannelItem {
                        url: format!("https://video.example/watch?v={name}"),
                        title: (*name).into(),
                        release: space
                            .releases
                            .values()
                            .find(|item| item.title == *name)
                            .map(|item| item.release_id.clone()),
                    })
                    .collect(),
            ),
            featured: None,
        }
    }

    fn apart(&self, channel: &[ChannelPlaylist]) -> ChannelApart {
        compare(&self.space(), &reading_of(channel))
    }

    fn titles(&self, ids: &[String]) -> Vec<String> {
        let space = self.space();
        ids.iter()
            .map(|id| space.releases[id].title.clone())
            .collect()
    }

    /// What a playlist holds, in the order it is read in.
    fn inside(&self, id: &str) -> Vec<String> {
        self.titles(&playlist::order_of(&self.conn, id).unwrap())
    }
}

fn reading_of(channel: &[ChannelPlaylist]) -> Reading {
    Reading {
        plugin: "kilna-plugin-test".into(),
        read_at: "2026-12-20T10:00:00Z".into(),
        playlists: channel.to_vec(),
        prices: [("add".to_owned(), 50.0)].into(),
    }
}

fn names(items: &[PlaylistItem]) -> Vec<&str> {
    items.iter().map(|item| item.title.as_str()).collect()
}

fn all(playlist_id: &str) -> Settled {
    Settled {
        playlist_id: Some(playlist_id.into()),
        page: None,
        words: true,
        here: true,
        there: true,
        order: true,
    }
}

/// What differs is said by what it is: what is here alone, there alone, out
/// of its place, and what neither side can settle.
#[test]
fn two_sides_are_told_apart() {
    let mut bench = Bench::new(&["One", "Two", "Three", "Four", "Five"]);
    let night = bench.playlist("Night Roads", &["One", "Two", "Three", "Five"]);
    bench.playlist("Deep Work", &["Four"]);
    // Planned, with no video there yet.
    let five = bench.id("Five");
    bench.linked.remove(&five);

    let apart = bench.apart(&[
        bench.there(
            "PLn",
            "🌌 Night Roads",
            &["Three", "Stranger", "One", "Four"],
        ),
        bench.there("PLw", "Deep work", &["Four"]),
    ]);

    assert_eq!(apart.same, 0, "a name spelt otherwise is a difference");
    let [roads, work] = &apart.apart[..] else {
        panic!("two")
    };
    assert_eq!(roads.playlist_id.as_deref(), Some(night.as_str()));
    assert_eq!(names(&roads.here), ["Two"]);
    assert_eq!(names(&roads.there), ["Four"]);
    assert_eq!((roads.moves, roads.unknown, roads.waiting), (1, 1, 1));
    let words = roads.words.as_ref().unwrap();
    assert_eq!(words.title_there, "🌌 Night Roads");
    assert!(work.here.is_empty() && work.words.is_some());
}

/// A playlist one side has is said once, and one set aside is no business of
/// the comparison - nor is its twin on the channel something new.
#[test]
fn a_playlist_one_side_has_is_one_difference() {
    let bench = Bench::new(&["One"]);
    let only = bench.playlist("First Light", &["One"]);
    let old = bench.playlist("Old Days", &[]);
    bench.edit(
        &old,
        PlaylistPatch {
            aside: Some(true),
            ..PlaylistPatch::default()
        },
    );
    let apart = bench.apart(&[
        bench.there("PLo", "Old Days", &["One"]),
        bench.there("PLr", "Rain, Wind & Snow", &["One", "Stranger"]),
    ]);
    let [here, there] = &apart.apart[..] else {
        panic!("two")
    };
    assert_eq!(
        (here.playlist_id.as_deref(), &here.page),
        (Some(only.as_str()), &None)
    );
    assert_eq!(names(&here.here), ["One"]);
    assert_eq!(there.playlist_id, None);
    assert_eq!(there.title, "Rain, Wind & Snow");
    assert_eq!((names(&there.there), there.unknown), (vec!["One"], 1));
}

/// A release nobody can open is not asked to be put in there; one open by its
/// link is.
#[test]
fn a_closed_release_is_not_said_to_be_missing() {
    let bench = Bench::new(&["One", "Two"]);
    bench.playlist("Night Roads", &["One", "Two"]);
    for (title, state) in [("One", Closed::Private), ("Two", Closed::Unlisted)] {
        let closed = Availability {
            state,
            since: "2026-12-01".into(),
            reason: None,
        };
        bench
            .conn
            .execute(
                "UPDATE release SET availability = ?2 WHERE id = ?1",
                params![bench.id(title), serde_json::to_string(&closed).unwrap()],
            )
            .unwrap();
    }
    let apart = bench.apart(&[bench.there("PLn", "Night Roads", &[])]);
    assert_eq!(names(&apart.apart[0].here), ["Two"]);
}

/// The text under a playlist is one text there: its hashtags are its last
/// line, and come back as hashtags.
#[test]
fn the_text_there_is_the_description_with_the_hashtags_under_it() {
    let bench = Bench::new(&[]);
    let id = bench.playlist("Night Roads", &[]);
    bench.edit(
        &id,
        PlaylistPatch {
            description: Some(Some("Slow.\n\nAfter dark.".into())),
            hashtags: Some(vec!["night".into(), "drive".into()]),
            ..PlaylistPatch::default()
        },
    );
    let text = text_of(&playlist::require(&bench.conn, &id).unwrap());
    assert_eq!(text, "Slow.\n\nAfter dark.\n\n#night #drive");
    assert_eq!(
        read_text("Slow.\r\n\r\nAfter dark.\r\n#night\r\n\r\n#drive \r\n"),
        (
            Some("Slow.\n\nAfter dark.".into()),
            vec!["night".into(), "drive".into()]
        )
    );
    assert_eq!(
        read_text("Play #1 first"),
        (Some("Play #1 first".into()), vec![])
    );
    assert_eq!(read_text(""), (None, vec![]));

    // Blank lines a platform folds are no difference.
    let mut there = bench.there("PLn", "Night Roads", &[]);
    there.description = "Slow.\nAfter dark. \n#night #drive".into();
    assert!(bench.apart(&[there]).apart.is_empty());
}

/// Asked for all of it, the channel is told how the playlist stands here;
/// asked for less, what is left unsettled is told to stay.
#[test]
fn the_channel_is_told_how_a_playlist_is_to_stand() {
    let bench = Bench::new(&["One", "Two", "Three", "Four"]);
    let night = bench.playlist("Night Roads", &["One", "Two", "Three"]);
    let there = [bench.there("PLn", "Roads", &["Three", "Four", "One"])];
    let mut there = there;
    there[0].playlist = Some(night.clone());
    let reading = reading_of(&there);
    let space = bench.space();
    let wanted = |asked: Settled| desired(&space, &reading, &asked).unwrap();

    let whole = wanted(all(&night));
    assert_eq!(bench.titles(&whole.items.unwrap()), ["One", "Two", "Three"]);
    assert_eq!(
        (whole.title.as_str(), whole.description.as_deref()),
        ("Night Roads", Some(""))
    );
    assert_eq!(
        whole.url.as_deref(),
        Some("https://video.example/playlist?list=PLn")
    );

    let only_new = wanted(Settled {
        words: false,
        there: false,
        order: false,
        ..all(&night)
    });
    // "Four" stays by the one it stands after.
    assert_eq!(
        bench.titles(&only_new.items.clone().unwrap()),
        ["One", "Two", "Three", "Four"]
    );
    assert_eq!(
        (only_new.title.as_str(), only_new.description.clone()),
        ("Roads", None)
    );
    assert!(!only_new.order);

    // What stood there is what puts it back: the parts the change touches.
    let back = stood(&space, &reading, std::slice::from_ref(&only_new));
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].url, only_new.url);
    assert_eq!(
        (back[0].title.as_str(), &back[0].description),
        ("Roads", &None)
    );
    assert_eq!(
        back[0].items.clone().unwrap(),
        releases_in(&space, &reading.playlists[0])
    );

    let words = wanted(Settled {
        here: false,
        there: false,
        order: false,
        ..all(&night)
    });
    assert_eq!(words.items, None);

    // One the channel has not is made whole, whatever was ticked.
    let reading = reading_of(&[]);
    let made = desired(
        &space,
        &reading,
        &Settled {
            playlist_id: Some(night.clone()),
            ..Settled::default()
        },
    )
    .unwrap();
    // Made there, it has nothing to go back to.
    assert_eq!(stood(&space, &reading, std::slice::from_ref(&made)), []);
    assert_eq!((made.url, made.items.unwrap().len()), (None, 3));
    assert_eq!(made.description.as_deref(), Some(""));
}

/// Taking the channel's side writes its words, what is in it and its order,
/// and one undo takes it all back.
#[test]
fn the_channel_s_side_is_written_here_as_one_gesture() {
    let bench = Bench::new(&["One", "Two", "Three", "Four"]);
    let night = bench.playlist("Night Roads", &["One", "Two", "Three"]);
    let mut roads = bench.there("PLn", "🌌 Night Roads", &["Three", "Four", "One"]);
    roads.description = "After dark.\n#night".into();
    let rain = bench.there("PLr", "Rain, Wind & Snow", &["Two", "One", "Stranger"]);
    let reading = reading_of(&[roads, rain]);
    let new = Settled {
        playlist_id: None,
        page: Some("PLr".into()),
        ..all("")
    };

    let before = playlist::views(&bench.conn, &bench.profile_id).unwrap();
    let taken = actions::playlist::take(&bench.conn, &bench.space(), &reading, &[all(&night), new])
        .unwrap();
    assert_eq!(taken.len(), 2);

    let found = playlist::require(&bench.conn, &night).unwrap();
    assert_eq!(found.title, "🌌 Night Roads");
    assert_eq!(found.description.as_deref(), Some("After dark."));
    assert_eq!(found.hashtags, ["night"]);
    assert_eq!(found.ordering, PlaylistOrder::Hand);
    assert_eq!(bench.inside(&night), ["Three", "Four", "One"]);
    // Its order there is the newest first: no order by hand is made of it.
    let made = playlist::require(&bench.conn, &taken[1]).unwrap();
    assert_eq!(made.ordering, PlaylistOrder::Newest);
    assert_eq!(
        made.url.as_deref(),
        Some("https://video.example/playlist?list=PLr")
    );
    assert_eq!(bench.inside(&taken[1]), ["Two", "One"]);
    let after = bench.apart(&reading.playlists);
    assert!(after.apart.is_empty(), "{:?}", after.apart);

    let offer = crate::undo::last(&bench.conn).unwrap().expect("offered");
    crate::undo::undo(&bench.conn, &offer.operation_id).unwrap();
    let back = playlist::views(&bench.conn, &bench.profile_id).unwrap();
    let plain = |views: &[PlaylistView]| -> Vec<(String, Vec<String>)> {
        views
            .iter()
            .map(|one| {
                let items = one.items.iter().map(|item| item.title.clone());
                (one.playlist.title.clone(), items.collect())
            })
            .collect()
    };
    assert_eq!(plain(&back), plain(&before));
}

/// What is not ticked is left alone.
#[test]
fn only_what_is_ticked_is_taken() {
    let bench = Bench::new(&["One", "Two", "Three"]);
    let night = bench.playlist("Night Roads", &["One", "Two"]);
    let reading = reading_of(&[bench.there("PLn", "Night roads", &["Three", "One"])]);
    let asked = Settled {
        words: false,
        here: false,
        order: false,
        ..all(&night)
    };
    actions::playlist::take(&bench.conn, &bench.space(), &reading, &[asked]).unwrap();
    assert_eq!(bench.inside(&night), ["One", "Two", "Three"]);
    let found = playlist::require(&bench.conn, &night).unwrap();
    assert_eq!(
        (found.title.as_str(), found.ordering),
        ("Night Roads", PlaylistOrder::Oldest)
    );
}

/// The reading is kept until the next one, and learns what was done since.
#[test]
fn a_reading_is_kept_and_learns_what_came_after() {
    let bench = Bench::new(&["One", "Two"]);
    let night = bench.playlist("Night Roads", &["One", "Two"]);
    let (conn, space) = (&bench.conn, bench.profile_id.as_str());
    let item = |name: &str| bench.there("x", "x", &[name]).items.unwrap().remove(0);
    let reading = reading_of(&[bench.there("PLn", "Night Roads", &["One"])]);

    // Never read, there is nothing to learn it into.
    learn(conn, space, &reading.plugin, &reading.playlists, None).unwrap();
    assert_eq!(readings(conn, space).unwrap(), []);

    keep_reading(conn, space, &reading).unwrap();
    let joined = ChannelPlaylist {
        playlist: Some(night.clone()),
        items: None,
        ..reading.playlists[0].clone()
    };
    let made = ChannelPlaylist {
        id: "PLnew".into(),
        playlist: None,
        items: None,
        ..joined.clone()
    };
    let first = HashSet::from([night]);
    learn(
        conn,
        space,
        &reading.plugin,
        &[joined, made],
        Some((&item("Two"), &first)),
    )
    .unwrap();

    let kept = readings(conn, space).unwrap().remove(0);
    let titles = |at: usize| -> Vec<String> {
        let items = kept.playlists[at].items.iter().flatten();
        items.map(|item| item.title.clone()).collect()
    };
    assert_eq!(titles(0), ["Two", "One"], "at its top, as it was asked");
    assert_eq!(titles(1), ["Two"]);
    assert_eq!(kept.prices["add"], 50.0);
}

/// A playlist found on the channel by its name is given its page, and so is
/// one whose page the channel no longer has: deleted there and made again, it
/// is the same playlist. A page the channel has stays, whatever it is called.
#[test]
fn the_pages_found_are_the_ones_missing_or_gone_here() {
    let bench = Bench::new(&[]);
    let night = bench.playlist("Night Roads", &[]);
    let work = bench.playlist("Deep Work", &[]);
    let rain = bench.playlist("Rain", &[]);
    let page = |id: &str| format!("https://video.example/playlist?list={id}");
    for (id, at) in [(&work, "PLold"), (&rain, "PLr")] {
        bench.edit(
            id,
            PlaylistPatch {
                url: Some(Some(page(at))),
                ..PlaylistPatch::default()
            },
        );
    }
    let reading = reading_of(&[
        bench.there("PLn", "night roads", &[]),
        bench.there("PLw", "Deep Work", &[]),
        bench.there("PLr", "Rain, Wind & Snow", &[]),
    ]);
    let mut found = pages(&bench.space(), &reading);
    found.sort();
    let mut wanted = vec![(night, page("PLn")), (work, page("PLw"))];
    wanted.sort();
    assert_eq!(found, wanted);
}
