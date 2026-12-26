---
title: The dashboard
description: The screen you start from — what goes out this week, what is being made, and what is worth doing.
---

![The dashboard of a demo space: the releases of the next seven days, the works in hand kind by kind, and what happened since the last visit](/kilna/screens/dashboard.png)

The dashboard is the first screen of the menu, and it asks one question: **what
do I go on with?** Not what exists — the [catalogue](/kilna/guides/the-catalogue/)
answers that — but what goes out next and what is being made.

Almost nothing on this screen changes anything: a row or a tile is a way into
somewhere else.

The screen is two columns of panels, each scrolling on its own: on the left
what goes out and what is being made, on the right what is glanced at. A list
on the right scrolls inside its own panel: a short one stands whole, a long one
takes the height that is left.

## Set it up

**Set up**, at the top, turns the panels into things to arrange (v1.19):

- drag a panel by its grip, or press its arrows; `Alt` with an arrow does the
  same from anywhere in it;
- the button with two columns gives a panel on the left half the width. Two
  halves that follow each other stand side by side; one alone keeps the width;
- the cross takes a panel off. **Add on the left** and **Add on the right**
  hold the ones that are off;
- **Back to the usual** returns the dashboard kilna came with.

While you arrange, the panels stand one under another and the empty ones are
shown too. Each change is kept as you make it, for this space alone, and
`Ctrl+Z` takes it back.

A panel of works is drawn four ways, chosen at its corner at any time:
**tiles**, a **table**, **chips**, and **large, with covers**.

On the left there can be the week and a panel for each kind of work. On the
right:

| Panel | What it says |
| --- | --- |
| Opened lately | The last four works you opened in this space (v0.245). The clock in the title bar and `Ctrl+Tab` have the rest |
| Running now | What the assistant and the batches are doing |
| Worth doing | [What the workspace noticed](#what-the-workspace-noticed) |
| Kept in view | [Your own lines](#your-own-lines) |
| Since your last visit | [What happened](#since-your-last-visit) meanwhile |
| Unanswered comments | The newest comments with no answer and none drafted; pressing one opens it |
| The week in numbers | [Views and subscribers](#the-week-in-numbers) of the last seven days |
| The month's rhythm | This month and the next: how many releases of how many the [rhythm](/kilna/guides/planning-a-release/#the-rhythm-and-the-auto-layout) makes room for |
| Works | The catalogue in figures: how many, judged, not judged, out |
| Plugin services this month | What the plugins' services were spent |
| What worked | The genres and themes that did better than your usual |

The first five are there from the start. A panel with nothing to say about this
space - no plugin that spends, no work opened yet - is not drawn.

## Next 7 days

Everything holding a slot inside the week, soonest first, ready or not — the
week as it actually stands. A release that is ready appears here with a tick
and nothing else to do; that is the point of seeing it. A release that is not ready shows
what it lacks by its marks, and the bell says it in words. Each row carries the
mark of what its work feels like, as the cards of **Closest to release** do:
a week reads as a run of moods before it reads as a run of titles.

### Their day has passed

A planned release dated in the past is one of two things: it went out and
nobody marked it, or it did not go out. When there are any, they are counted
here with the two answers as two buttons (v0.111):

- **Mark as out** marks every one of them released on the day it was booked
  for - not today - with one line in [History](/kilna/guides/the-history/)
  for the lot. No link is asked for; a release out with no link kept is a
  finding of its own, a couple of days later.
- **Take off the calendar** returns them to the queue with no day. Nothing is
  deleted.

Each asks once before it does it, because neither is taken back in one step:
a mark is undone on its own release (*It did not go out*), a release taken
off is given a day again. This is the one place on the dashboard that changes
anything - there is no single place these are answered, there are as many as
there are releases.

### Closest to release

The nearest booked releases, when the next seven days hold none: what the week
would show, further off. Four at most.

## In hand

A panel for each kind of work with something being made - songs, videos,
shorts - in the profile's order (v1.18). A kind with nothing in hand has no
panel. A tile says what the work is called, how far along it is, its status, its
mood and the day it goes out; pressing it opens the work, and the star is
switched right there. The first few stand at once, and the button under them
opens the rest.

A work is in hand when nothing of it has gone out and its
[stage](/kilna/guides/statuses/) is between the first and the last. One at the
first stage is here when you starred it or gave it a day. A work you put aside
with a status of your own, such as *Shelved*, is not. The nearest day comes
first, then the starred, then the last one touched.

A song goes out as its audio and its clips, so its day is the nearest of
theirs, and once one of them is out the song is no longer in hand.

## Worth doing

Two panels on the right: standing complaints the workspace noticed about itself,
and lines you put there yourself. The two look alike and behave differently, and the difference is worth knowing.

### What the workspace noticed

Things that are true today and were true last week. A score that describes a
draft you have since rewritten. The weakest work holding a slot while something
stronger waits. A draft nobody has opened in a month. And, since v0.97, the
day after a release: one whose day has passed and that is still not marked
out, and one out for two days with no link kept for it - see
[after the day](/kilna/guides/planning-a-release/#marking-released). Since
v0.104, a month that holds fewer releases than the
[rhythm](/kilna/guides/planning-a-release/#the-rhythm-and-the-auto-layout)
makes room for, with how many wait in the queue; pressing it opens the
calendar on the month. Since v0.111, a month that holds fewer releases of a
tier or of a kind of work than the profile's
[monthly goals](/kilna/guides/planning-a-release/#the-rhythm-and-the-auto-layout)
ask - *November: 2 releases of the tier "Strong" short of the month's goal* - and, since v1.36, this week and the next against
the weekly ones.
Since v0.105, one of [your own lines](#your-own-lines) whose day has come. And
since v0.252 what is wrong with a [playlist](/kilna/guides/playlists/#what-kilna-checks) -
releases in it nobody can open, shorts, nothing at all, a season come or gone -
and, in one line, how many releases went out and stand in no playlist by
theme; pressing it opens the list to sort them from. Since v0.253, how many
playlists stand otherwise
[on the channel](/kilna/guides/playlists/#against-the-channel) than here, as of
the last time you read it there.

**Findings stand in groups, one per reason**, each with its count: planned
days coming, days passed and not marked out, lines whose day came, playlists
in season, releases out without a link, months short of the rhythm or of their
goals first; then weak work holding a slot, work judged and not booked,
releases in no playlist, what is wrong with playlists and how many stand
otherwise on the channel, scores older than
their text, work with no score and drafts that have not moved. A reason with a day
to it stands open; the others are folded until you open them, and kilna
remembers what you opened and folded.

**Nothing here changes anything.** A finding names a work and what is off about
it; clicking the text opens the work at the tab that answers it. Where a profile
action fits the complaint, it is offered as a button — pressing it starts that
action in a chat of its own, exactly as it would from the work's own card. The
answer arrives as a proposal you apply or ignore. The assistant never writes to
your workspace.

Works with no score are not listed here: a young catalogue has nothing else.
The **Works** panel counts them, and the catalogue's funnel lists them.

A finding says nothing about a slot you settled by hand, or about work that has
gone out or a date that has passed - except to ask for the mark or the link
the record still lacks - the same rule the catalogue's gap filters follow:
**the automation shows what can still be done**. And the weak-slot complaint
stays quiet unless there is genuinely something stronger to put there; telling
you a work is weak with no alternative is a remark, not a finding.

A finding has no pin and no place in an order you set. It does not need one: it
appears when its complaint becomes true and leaves the moment it stops being
true, without anything having to remember it.

### Heard it

The **×** on a finding puts that complaint away. What is remembered is the
complaint itself, not the work and not the kind — so the same complaint stays
quiet, and a changed one is news again.

That distinction is the whole point. A draft you dismissed after a month of
silence comes back when it has sat four; a work you told kilna you had heard
about its missing score says nothing more about the score, but still speaks up
when its slot turns out to be the weak one. Hiding is answering *this*, not
silencing the work.

Everything put away is behind a count at the bottom of the board — `3 put away`
— which opens into the list. Clicking one shows it again. Nothing is hidden
permanently and nothing is hidden by accident beyond recovery.

Old marks to check (since v1.39) are said once a month for each kind of work, with
how many are left, and open
[their screen](/kilna/guides/scoring-a-work/#whether-an-old-mark-still-means-the-same).
Put away, they stay away until the next month.

Complaints about a work you later delete are forgotten the next time kilna
starts.

### Your own lines

**Add a line** puts a note on the board: something to keep in front of you that
kilna would never notice on its own — a question for a collaborator, an artwork
you are waiting on, a decision you want to sleep on.

A note is yours, so it behaves the opposite way to a finding. It stays until you
rub it out. You can drag it by its handle to put it where you want, and pin it
to keep it at the top. The automation never removes one and never reorders one.

The **⋯** of a line gives it a day - today, tomorrow, in a week, or none - and
ties it to a work, or unties it. A line tied to a work is the way to it: its
words open the work's card. A line with a day shows the day beside it, in the
warning colour once it has come; and on its day:

- it stands under **Today**, at the top of the board - at most three lines,
  the oldest day first: the day's plan, not a second list;
- it is said among the findings - *"Ask the label" - its day was Oct 27* -
  until it is rubbed out or given another day.

## Since your last visit

The panel lists what happened since you last marked the
[history](/kilna/guides/the-history/) seen, newest first, and above it one
line counts it: the events still unread, and the assistant's runs that ended
meanwhile - and how many of them failed - which the history does not list
one by one.

## The week in numbers

What the last seven days brought: views, how that stands against the week
before, new subscribers, and the release watched the most (v1.19). It is read
off the numbers your releases keep - from
[YouTube Studio's export or a plugin](/kilna/guides/planning-a-release/#how-a-release-did) -
as the difference of two readings about a week apart, two days either way. The
seven days end on the last reading, and the panel names it.

Nothing is guessed. A release nobody read a week earlier is left out, unless it
went out since; and the week before is compared only when every release of this
one was read then too.

## When it is quiet

A workspace where nothing is begun and nothing is booked — and where nothing
was found worth doing — says so in a single line. One standing finding is
enough to keep the screen from saying it.

The right column stays on a quiet morning even when the left has nothing: your own
lines and the way back to what you put away are the parts of this screen that
are yours, and a quiet day is exactly when they are worth reading.
