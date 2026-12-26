use time::OffsetDateTime;
use time::format_description::well_known::Iso8601;
use time::format_description::well_known::iso8601;

/// The one shape every stored timestamp takes: `2026-09-01T22:31:05.123Z`.
///
/// Fixed-width on purpose. `Rfc3339` omits the fraction when the nanoseconds
/// happen to be zero, so a moment landing exactly on a second came out as
/// `…:05Z` while its neighbours were `…:05.4Z` — and `'Z'` sorts after `'.'`,
/// so that message jumped to the end of its own second. It cost a chat its
/// order on a CI runner fast enough to hit the whole second; the same coin
/// flip was waiting on every machine.
const STAMP: iso8601::EncodedConfig = iso8601::Config::DEFAULT
    .set_time_precision(iso8601::TimePrecision::Second {
        decimal_digits: std::num::NonZeroU8::new(3),
    })
    .encode();

/// Current UTC instant as RFC 3339 — the only timestamp format stored.
///
/// Text timestamps sort lexicographically in SQLite, which is what the calendar
/// and the journal rely on. That only holds while every stamp has the same
/// shape, which is what `STAMP` is for.
pub fn now() -> String {
    OffsetDateTime::now_utc()
        .format(&Iso8601::<STAMP>)
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00.000Z"))
}

/// A moment given in seconds since 1970, in the shape every stored one has.
pub fn moment(seconds: i64) -> String {
    OffsetDateTime::from_unix_timestamp(seconds)
        .ok()
        .and_then(|at| at.format(&Iso8601::<STAMP>).ok())
        .unwrap_or_else(|| String::from("1970-01-01T00:00:00.000Z"))
}

/// The time of day at such a moment where the person is, `HH:MM`. Asked of
/// `SQLite`, as [`today`] is.
pub fn clock(conn: &rusqlite::Connection, seconds: i64) -> String {
    conn.query_row(
        "SELECT strftime('%H:%M', ?1, 'unixepoch', 'localtime')",
        [seconds],
        |row| row.get(0),
    )
    .unwrap_or_else(|_| moment(seconds)[11..16].to_owned())
}

/// The day it is where the person is, `YYYY-MM-DD`. Asked of `SQLite`, which
/// knows the machine's offset on every system and in every thread.
pub fn today(conn: &rusqlite::Connection) -> String {
    conn.query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))
        .unwrap_or_else(|_| now().chars().take(10).collect())
}

/// A moment the window sent - its local midnight, say, as `toISOString`
/// writes it - in the shape every stored timestamp has, so it compares with
/// them as text. `None` for anything that is not an RFC 3339 moment.
pub fn instant(text: &str) -> Option<String> {
    let parsed =
        OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339).ok()?;
    parsed
        .to_offset(time::UtcOffset::UTC)
        .format(&Iso8601::<STAMP>)
        .ok()
}

/// Whether `text` is a time of day as the profile and a release write one:
/// `HH:MM`, twenty-four hours, no seconds.
pub fn is_clock_time(text: &str) -> bool {
    let Some((hours, minutes)) = text.split_once(':') else {
        return false;
    };
    let digits = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
    digits(hours)
        && digits(minutes)
        && hours.parse::<u8>().is_ok_and(|h| h < 24)
        && minutes.parse::<u8>().is_ok_and(|m| m < 60)
}

/// Whether `text` is a calendar date as slots and due dates write one:
/// `YYYY-MM-DD`, and a day that exists.
pub fn is_date(text: &str) -> bool {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    text.len() == 10 && time::Date::parse(text, &format).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Duration;
    use time::format_description::well_known::Rfc3339;

    fn stamp(at: OffsetDateTime) -> String {
        at.format(&Iso8601::<STAMP>).unwrap()
    }

    /// The window's midnight arrives as `toISOString` writes it, or with an
    /// offset; either way it comes out in the stored shape, in UTC, so that
    /// it compares with stored moments as text (v0.107).
    #[test]
    fn a_moment_from_the_window_takes_the_stored_shape() {
        assert_eq!(
            instant("2026-11-03T03:00:00.000Z").as_deref(),
            Some("2026-11-03T03:00:00.000Z")
        );
        assert_eq!(
            instant("2026-11-03T00:00:00-03:00").as_deref(),
            Some("2026-11-03T03:00:00.000Z")
        );
        assert_eq!(
            instant("2026-11-03T03:00:00Z").map(|s| s.len()),
            Some(now().len())
        );
        for bad in ["2026-11-03", "yesterday", "", "2026-13-01T00:00:00Z"] {
            assert_eq!(instant(bad), None, "{bad}");
        }
    }

    #[test]
    fn seconds_become_a_moment_and_a_time_of_day() {
        assert_eq!(moment(1_798_000_000), "2026-12-23T04:26:40.000Z");
        assert_eq!(moment(1_798_000_000).len(), now().len());
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        assert!(is_clock_time(&clock(&conn, 1_798_000_000)));
    }

    /// The width `now()` actually produces.
    ///
    /// Every assertion below is anchored to this rather than to `STAMP`
    /// directly: a test that formats its own timestamps proves something about
    /// the formatter, not about the function the whole app calls. Verified by
    /// mutation — swapping `now()` back to `Rfc3339` left the first version of
    /// these tests entirely green.
    fn width_of_now() -> usize {
        now().len()
    }

    #[test]
    fn now_is_rfc3339_and_sorts_chronologically() {
        let first = now();
        let parsed = OffsetDateTime::parse(&first, &Rfc3339);
        assert!(parsed.is_ok(), "`{first}` is not RFC 3339");

        // Same format for every instant, so string order is time order.
        assert!(first.as_str() > "2020-01-01T00:00:00Z");
    }

    /// Every stamp is the same width, whatever the nanoseconds happen to be.
    ///
    /// This is the property the whole scheme rests on, and it used to be only
    /// a comment. `Rfc3339` drops the fraction on a whole second, and `'Z'`
    /// sorts after `'.'` — so a message written exactly on the second came
    /// back last within that second. It cost a chat its order in CI; the
    /// promise now has a test.
    #[test]
    fn a_whole_second_is_stamped_the_same_width_as_any_other() {
        let whole = OffsetDateTime::from_unix_timestamp(1_787_868_720).unwrap();

        let on_the_second = stamp(whole);
        let just_after = stamp(whole + Duration::milliseconds(500));

        assert_eq!(
            on_the_second.len(),
            just_after.len(),
            "`{on_the_second}` and `{just_after}` are different widths, so they sort by shape rather than by time"
        );
        // And the shape under test is the one `now()` writes into the database.
        assert_eq!(
            on_the_second.len(),
            width_of_now(),
            "`now()` does not produce the shape these assertions are about"
        );
        assert!(
            on_the_second < just_after,
            "`{on_the_second}` must sort before `{just_after}`"
        );
    }

    /// Order in the string is order in time, across a second boundary too.
    /// `now()` itself never emits a bare-second stamp.
    ///
    /// The one that matters: whatever the clock reads, the stored string is the
    /// same width. Sampling cannot prove it for every instant, so the shape is
    /// asserted directly — a fraction, three digits, then the zone.
    #[test]
    fn now_always_carries_its_fraction() {
        let stamped = now();
        let (_, tail) = stamped.split_at(stamped.len() - 5);
        assert!(
            tail.starts_with('.')
                && tail.ends_with('Z')
                && tail[1..4].chars().all(|c| c.is_ascii_digit()),
            "`{stamped}` does not end in a three-digit fraction; a whole second would sort after its own neighbours"
        );
    }

    #[test]
    fn stamps_sort_in_the_order_the_instants_happened() {
        let base = OffsetDateTime::from_unix_timestamp(1_787_868_720).unwrap();
        let moments = [
            Duration::ZERO,
            Duration::milliseconds(1),
            Duration::milliseconds(500),
            Duration::milliseconds(999),
            Duration::seconds(1),
        ];

        let stamped: Vec<String> = moments.iter().map(|d| stamp(base + *d)).collect();
        let mut sorted = stamped.clone();
        sorted.sort();

        assert_eq!(stamped, sorted, "string order disagrees with time order");
    }

    #[test]
    fn a_clock_time_is_two_digits_a_colon_and_two_digits() {
        for good in ["00:00", "09:30", "23:59"] {
            assert!(is_clock_time(good), "{good}");
        }
        for bad in ["24:00", "9:30", "12:60", "12:30:00", "noon", "", "12-30"] {
            assert!(!is_clock_time(bad), "{bad}");
        }
    }

    #[test]
    fn a_date_is_a_day_that_exists() {
        assert!(is_date("2026-02-28"));
        assert!(is_date("2028-02-29"));
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "26-02-01",
            "2026-2-1",
            "2026-02-01T00:00",
            "",
        ] {
            assert!(!is_date(bad), "{bad}");
        }
    }
}
