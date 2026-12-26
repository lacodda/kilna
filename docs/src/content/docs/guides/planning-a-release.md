---
title: Planning a release
description: Queue, slots and the auto-layout — how a release gets a date, how a month is read at a glance, and how one click paces the whole queue to your rhythm.
---

![The calendar in its month view: two releases booked on their days, and the queue of works waiting for a date beside it](/kilna/screens/calendar.png)

A **release** is a plan to ship a specific work through some place — YouTube,
the streaming services, a newsletter send, a feed — on some date, or with no
date yet at all. Creating a release doesn't schedule it; scheduling is a
separate step, and it's the one where kilna pushes back.

**A publication goes out once.** A work has one release: the clip on
YouTube is one publication, the same clip as a premiere is another, each with
its own title, cover, comments and numbers. Where it goes out is chosen when
it is made (**Make… → Audio → Streaming**) and can change until it goes;
once it went out, it went out there.

**A door belongs to the work that goes through it.** In Studio a song has no
door at all: it goes out as what is [made from it](/kilna/guides/made-from/).
Its audio release is an **Audio** work - the track under one picture - going
out on YouTube (and, when you add one, on streaming); a clip is a Video work
going out on YouTube; a [short](/kilna/guides/shorts/) is a Short work going
out through its own door. The song's overview lists them with where each
stands; the calendar shows each of them once, on the work it is.

:::note[This changed in v0.74]
Until then a song had three doors — clip, short and audio — and a clip
release on the song said "this goes out as a video" without being able to
say which video. The first time a workspace opened on v0.74, every clip and
short release of a song was moved onto a Video or Short work of its own,
made from the song as its donor, with the song's title and overview fields.
No date, link or text was lost: the release kept its slot, its pin, the day
it went out, its link and everything written under it — only the work it
hangs on and the door it goes through changed. History says how many moved.
See [ADR 0030](https://github.com/lacodda/kilna/blob/main/docs/adr/0030-a-door-belongs-to-the-work-that-goes-through-it.md).
:::

:::note[And in v0.90]
A work that held two releases was split the first time v0.90 opened it: the
work kept its first release, and each other one became a publication of its
own — the same kind, fields, cover and frame, made from the same song, its
files with it. A release's own title, which no screen showed any more, moved
into its title field where that was empty, and was kept beside it as
`former_title` where the field already said something else. See
[ADR 0051](https://github.com/lacodda/kilna/blob/main/docs/adr/0051-a-publication-goes-out-once.md).
:::

:::note[And again in v0.86]
The song's last door, the audio release, came off it too. The first time a
workspace opened on v0.86, every audio release planned on a song moved onto
the song's **Audio** work - one already made from it, a video named after the
song and the audio release (_"Harbour lights — audio release"_), which became
an Audio work keeping its versions and releases, or a new one titled as the
song - going out through YouTube from there, with every day, link and word it
had. Clips named the way kilna names them and made before a link could say so
were linked to their songs. An Audio work left holding two releases through
one door - a plan and the upload it became - is named in History for you to
keep one. Then every song's status was read again through its publications.
See [ADR 0047](https://github.com/lacodda/kilna/blob/main/docs/adr/0047-a-song-goes-out-as-what-is-made-from-it.md).
:::

## The queue

A release with no `scheduled_at` sits in the **queue** — planned, but not yet
claiming a calendar date. The queue is sorted strongest first, by each
release's work's score, with unscored releases sorting last. This is where you
look when deciding what deserves the next open date.

**Which score** is the one the catalogue shows: the current version's, or the
strongest if no version is current — see
[Scoring](/kilna/concepts/scoring/). The queue, the catalogue and the calendar
all read that one number: until v0.24 this screen used the most recent snapshot
instead, and a work showed one figure here and another there.

**The tier is the tier of what it is made from** (v0.111). A clip, a short
and an audio release are seldom judged themselves, so until then they stood in
the queue and on the calendar with no tier at all. Now each carries its
song's - through the clip a short was cut from - and the one you hold the
song at before the one its score gives. A work made from nothing carries its
own.

**Finding one of a few hundred.** The pane's head has a search by title, the
kind of work, and the funnel of the catalogue's **Stage** column - the five
dials in a row: press the stops to see what stands at any of them - the last
two together are "what is closest to going out", the first is what nobody has
touched yet.
The funnel fills while it narrows the list.

## Picking a day

**The month under a slot date shows what each day holds** (v0.246). A day
that is taken wears the cover of what stands on it, two side by side when it
holds two, a square of four when it holds more; the foot of the month says in
words what the day under the pointer holds, with its kind and its hour. Works
[planned on a day](#planned-slots) are there too, and a
[closed day](#time-off) is hatched and named. It is the same month wherever a
day is picked for something that goes out: on a work's card, in a release's
form, beside the queue and in a planned slot. The release you are placing is
left out of it, so its own day does not read as somebody else's.

Press the month's name for any other month, with how many releases each
holds. From the keyboard the arrows walk the days, <kbd>PageUp</kbd> and
<kbd>PageDown</kbd> turn the month and <kbd>Enter</kbd> picks. A taken day can
be picked as well: two things may go out on one day.

## The rhythm and the auto-layout

The profile can state a [rhythm](/kilna/reference/profile-document/#rhythm) —
how many days the craft keeps between releases, and the hours releases usually
go out at. With a rhythm set, **Lay out the queue** plans a date for
everything waiting, in one click; without one, the button explains what to set
first.

**Usual hours** (v0.182) are rules, set in **Settings → Rhythm**: a kind of
work or any kind, days of the week or every day, and the hour - songs at 10:00,
songs on Saturdays at 08:00, shorts every day at 11:00. A planned release that
names no hour of its own goes out at the hour of the rule that fits it best: a
kind on given days first, then a kind on any day, then given days for any kind,
then the rule for every release. Nothing is copied into the release: change a
rule and every release that follows it moves, while a release you gave an hour
keeps it. Two rules that would both fit one release best - the same kind and a
day in common - are said in the editor and refused on save.

A rhythm can also keep to **days of the week** (v0.150): Tuesday, Thursday
and Saturday, say, with **Releases a month** set to thirteen. Each month is
then a grid of those days; a month with more of them than the target can
**leave out the weakest day** - the one closest to the slot before it - and a
month with fewer can **add a floating slot for the peak**, in the middle of
its widest gap. The layout keeps to the grid, one release a day, and the
dashboard counts a month's room by it. The **time zone** says whose noon a
release goes out at, summer time and all.

The plan is a **preview, not a booking**. Ghost chips — dashed, in each
work's own colour — show where every queued release would land, and a bar
above the grid says how many and between which dates. Nothing is written
until you approve it; cancelling leaves the calendar untouched. Approving
books **exactly the previewed plan**: if the calendar changed in between — a
slot claimed by hand, a release scheduled from its card — the whole plan is
refused rather than partially applied, and you preview again from what the
calendar holds now.

The layout follows six rules, in this order:

- **Nothing already on the calendar moves.** Booked days, pinned or not, are
  ground the layout builds around — it fills empty days only, and never puts
  anything beside what is already there.
- **Closed days stay empty.** A holiday, a fortnight away — the days you
  closed as [time off](#time-off) are stepped over, and the rhythm picks up on
  the first open day after them.
- **Spacing.** A planned date keeps at least the rhythm's distance from every
  release that has a date — planned or already released. Something that went
  out yesterday sets the pace exactly as a booked slot would.
- **Scatter.** Two releases of the same work never land on neighbouring days.
  With a rhythm of two days or more, spacing already guarantees this; on a
  daily rhythm it is what keeps one work from occupying a whole week.
- **Deadlines first.** A release whose work - or the song it is made from -
  belongs to a [collection](/kilna/guides/collections/) with a day it is
  meant to be done by is walked before the rest, the nearest deadline first.
  An album due in three weeks is a promise; strength decides among the works
  nobody promised.
- **Order.** The queue is walked strongest first, each release taking the
  earliest day the rules allow.

The same inputs always produce the same plan, and placement starts tomorrow —
today is already underway. Applying writes one line to
[History](/kilna/guides/the-history/) for the whole batch, and the works'
[statuses](/kilna/guides/statuses/) catch up silently, the way the mass
resync does it. A booked plan is one step back: **Undo** (or `Ctrl+Z`)
returns everything it placed to the queue.

**A month short of its rhythm** is said on the
[dashboard](/kilna/guides/the-dashboard/): a rhythm of every three days
makes room for ten releases in a thirty-day month, and a month with six
booked - planned or already out - is four short. The rest of this month,
from tomorrow, and all of the next are looked at; the line says how many
releases wait in the queue to fill the gap, and pressing it opens the
calendar on that month.

**A month short of a goal** is said beside it (v0.111). The rhythm paces the
whole output and says nothing of what it is made of - a month can keep "every
two days" on shorts alone. **Settings → Profile → Monthly goals** says what a
month is held to: so many releases of a tier, so many of a kind of work
([`rhythm.monthly`](/kilna/reference/profile-document/#rhythm)). A release
counts by the tier it carries and by the kind of its work, planned or already
out, and the whole month is counted, the days gone by with it: _November: 2
releases of the tier "Strong" short of the month's goal_. This month and the
next are looked at. Since v1.36 a week can be held to goals of its own, from
Monday to Sunday, under **Weekly goals**: this week and the next are looked at.

### A plan from a spreadsheet

A plan kept in a spreadsheet comes in through the calendar's **⋯** menu,
**Read a plan from a CSV file**. Each row is a day, a work and, optionally,
the door it goes out on:

```csv
Date,Work,Door
2026-11-03,Tide (audio),YouTube
10.11.2026,Harbour (short 2),
```

A first row that is not a day is a header. Cells may be separated by commas
or semicolons and quoted; a file saved by a spreadsheet in a Russian locale
reads as it is. A work is named by its title, or by its id when two share
one; a door by its key or its name in either language, and only when the
work waits to go out on more than one.

The file becomes the same preview the auto-layout makes - ghosts on the
days, the count in the bar - and **Book it** books it whole, with one undo.
A row that cannot be placed is listed under the bar with its line and why: a
day that is not a day, a work the workspace does not have, nothing of the
work waiting in the queue, a day already taken or closed. The import places
what waits in the queue and nothing else: it moves nothing already booked
and makes no releases.

### The month as a table, the calendar on a phone

The same menu saves what the calendar holds:

- **Save the month as Markdown** - the month on screen as a table of its
  releases in day order: date, time, work, kind, door, status, link, headed
  in the window's language. For the plans kept in notes.
- **Save the calendar for a phone (.ics)** - every dated release as an
  iCalendar file any calendar app imports: a day-long event, or a timed one
  in the release's own time zone. A release keeps its id as the event's, so
  importing a newer file again updates the events rather than doubling them.

## Month, week and agenda

The plan is read three ways, chosen in the head: **Month**, **Week** and
**Agenda**. All three stand on the same day, so switching keeps your place —
the week opened from a month is a week of that month — and the choice is
remembered between visits. The arrows walk a month, or a week in the week
view; **Today** comes back to today, whose date is filled in the accent
colour.

**Press the month's name to go to any other** (v0.236): the years stand in a
row, the months under them, each with how many releases it holds - March 2024
is two presses from anywhere. From the keyboard <kbd>PageUp</kbd> and
<kbd>PageDown</kbd> turn the month or the week and <kbd>Home</kbd> comes back
to today, wherever the focus is but in a field; the agenda keeps the first two
for its own scrolling.

**The wheel turns the calendar too** (v1.0): a month at a time over the month,
a week at a time over the week. A day whose list is longer than the day takes
the wheel first, to its end. For a plan that runs across the turn of a month,
**Settings → General → The wheel over the month** draws it as a ribbon
instead: five weeks with no edge between months, a turn of the wheel sliding
them by one. Every other month stands on a quieter ground and says its name on
its first day; the heading, and everything done to a whole month from the
**⋯** menu, is about the month in the middle. The arrows, the month's name and
**Today** go to a month from its first week.

The calendar keeps its place: the month or week
you left it on, the kind chosen above the grid, the **Planned slots** chip,
the pane's tab and its search and filters. Go into a work and come back - by
**Back**, by the rail, from the search - and it stands where you were. A
finding that names a day, on the Dashboard or in the bell, still opens on that
day. kilna started again finds it too (v0.245), but for a month gone by since:
December left open in December opens on January in January.

- **Month** asks "is that week empty". Weeks start on Monday in every
  language, and only the weeks the month touches are drawn, with the
  neighbouring days on a quieter ground at either end. A day that has no room
  for all it holds folds the rest into a count — _3 more_ — that opens the
  day in place. The month is one stop for <kbd>Tab</kbd>: the arrows walk its
  days, <kbd>PageUp</kbd> and <kbd>PageDown</kbd> turn it, and <kbd>Tab</kbd>
  from a day goes into that day's releases.
- **Week** is the same seven columns, one row tall, and each release in it is a
  card: its cover, its hour and its marks, and its title whole (v0.237). A day
  holding more than its column is tall scrolls on its own. It is the month's
  grid cut to one row, so the keys are the month's: the arrows walk its days and step into the next week
  at either end, <kbd>PageUp</kbd> and <kbd>PageDown</kbd> turn a week.
- **Agenda** is the month as a list. Each day with something on it gets a
  heading — today always does — with every release under it, and the days
  between fold into one line that says how many: _4 days with nothing
  planned · Sep 16 – Sep 19_. A run of [closed days](#time-off) folds into a
  line of its own, by its name, so a gap the plan should fill does not read
  like days nobody meant to fill. The month today is in opens at today, with
  the days behind it above; **Today** brings it back there. Releases are dropped on a day's heading;
  the folded lines are for reading.

Each booked release shows as a chip in its day, in the colour the
work carries everywhere else in kilna: its cover over the whole height of the
chip (v0.246), its title, then the [ready marks](#ready-marks), the lock if
the date is pinned, and the glyph for the kind of release — and its stage
where the day is wide enough. The cover and the title come first: on a narrow
day - a month on a small window - the chip is those two, and a gap in its
readiness or a repeat is a dot in its colour; the glyphs come back where the
day is wider.

**A chip is as tall as its day has room for.** A day with one release on it
shows the cover large and the name whole; with more, each takes two lines; a
day fuller than that goes back to a line each. A work with no cover yet gives
the room to its title. The agenda, which scrolls, draws every cover tall.

A title is shortened only where the chip has no room for it (v0.237), and a
song, its video and its shorts, whose titles begin alike, keep the end that
tells them apart: _Coffee with a… (short 2)_. Where a chip has more than one
line, that end has a line of its own.

Hover it for the whole of it: the kind of the work as well — _Video_, _Song_ —
once the profile has more than one, because two kinds of work may ship the
same kind of release under the same glyph, and a video's YouTube release
should not read as a song's audio release. The dashboard's week says the same
beside each release.
Already-released chips are drawn quieter — a weaker fill, softer ink, still
readable: they are history sitting on a date, not a plan competing for one.

Which glyph stands for which kind comes from the profile — kilna does not know
whether your craft ships clips or beta reads, so the profile says both what the
kinds are and what they look like. See
[kind glyphs](/kilna/reference/profile-document/#kind-glyphs). Hovering the
title opens a card with the work's score, its tier, what it still needs and the
link it went out on, if it has one — everything the release dialog shows, one
hover earlier.

**Filtering by kind.** Above the grid sits a row of chips: one per kind of
release the calendar holds, plus **All**, each with the count behind it.
Choosing one shows only those releases; choosing it again goes back to all of
them. The row doubles as the legend for the glyphs on the chips, and it stays
out of the way when the calendar holds only one kind of release. The queue is
not filtered with it: the queue is what still needs a date, and hiding part of
it would hide work waiting to be scheduled. A
[layout preview](#the-rhythm-and-the-auto-layout) on screen is narrowed to
match, so the plan never shows what the month is hiding — booking still books
every placement, filter or no filter.

**Clicking a chip opens its work**, on the Overview, where the release's
form is too - and **Back** comes to the calendar on the month you left. To
change a release without leaving the month, right-click its chip:
**Edit the release…** opens its dialog over the calendar, before the day's own
actions.

**Picking a release in the queue turns the grid into a way to answer "when".**
Days become clickable; clicking one gives the release that date.

**The pane beside the calendar lists three things.** **Releases** is what is
waiting for a date. **Plans** is the open [planned slots](#planned-slots),
nearest first, each with its day, its work's stage dial and vibe, and the
clock that turns warm once it is time to make what goes out; pressing one
opens the slot. **Works** is the catalogue as the calendar needs it: every
work that could go out and has nothing planned yet — no release out, booked or
waiting — strongest first. Picking a work and clicking a day, or carrying the
work onto a day, books it there: a release through its kind's first door,
already holding that date, as the day's **+** books one. A song never goes
out itself, so it is not listed; the works made from it are. The search and
the filters at the top - the kind, the stage, and the **vibe** where the
profile words one - narrow whichever list is up, and every row carries the
mark of what its work feels like: a week is filled by its mood as much as by
what is ready.

**The day's + chooses a work that exists.** It opens the list every "which
work" question shares - a box for the name, the kinds as chips, the stage
beside each row - for the day it was pressed on. Works with a release that
only waits for a day stand first, and picking one gives that release the day
(v1.0), as carrying it from the queue does; a work with no release gets one.
The work under the highlight
is asked about before it is picked: if its song would say a rare word within
the [guard's](/kilna/guides/the-guard-of-repeats/) window of a song out or
booked near that day, the foot of the list says so - _Too close: пульсар — in
"Tide", out Sep 20_. It is a warning; Enter books it all the same.

## Ready marks

Every chip and every queue row carries a small readiness row, answering the
one question a calendar is read for: **can this actually go out?**

- **Two ticks** — it already went out. One that is not open to everyone any
  more wears a link, a struck-out eye or a bin instead - see
  [who can still see it](#who-can-still-see-it).
- **One tick** — everything the place asks for is there.
- **Otherwise, one glyph per gap** — a page for a missing version, a gauge
  for a missing score, a picture for a missing cover, a pen for a field
  nobody wrote. A one-line chip shows the first gap and keeps the rest for
  its tooltip. Hover for the list in words.

What a place asks for is its **checklist**, written in the profile for each
kind of release (v0.97): the versions it needs - a clip needs a plot, a beta
read the text - a score when the work is judged, a cover when the place will
not go out without a picture, and the fields it cannot go out with empty, a
title or a description. Studio asks a clip for a cover, a title and a
description, a streaming release for a cover and a title, and a short for a
title alone: YouTube takes a frame of a short when nobody gives it a
picture. What the place does not ask for is not counted: _not asked_ and
_missing_ are different answers, and only the second one blocks a release.
See [what a place needs](/kilna/reference/profile-document/#what-a-place-needs-before-it-goes-out);
the boxes are ticked in **Settings → Profile**, under each kind's release
kinds.

**The checklist itself** stands under the head of the **Release** block on
a publication's overview, and in the release dialog the calendar opens,
while anything is missing: every item in the place's order, a tick on what is
there and the glyph on what is not. A gap is a button to where it is closed -
a field to its box right below, a version to the Versions tab, the score to
the Score tab, the cover to the Cover tab (to Files for a kind that builds no
cover of its own). The dashboard's cards for releases that are close and not
ready open on the same tab. The release's own row counts the gaps -
_Missing: 2_ - and leaves naming them to the checklist under it; a pointer
resting on the count reads the names.

**Plugins look inside.** kilna knows that a cover is chosen; how loud the sound is, or
whether the title is read when the cover is small, is for a
[plugin](/kilna/guides/writing-a-plugin/#checking-a-work) to say (v1.40). With one that
checks installed, the checklist is a list of lines, and what the plugin found stands
among them with its name on the right: a tick, a doubt or a cross, why, and a button to
the file or to more about it. A check runs by itself when what it looks at changes - a
new render, another cover - and not at every glance: the answer is kept with the work,
and an old line is dimmed until the new one comes. **Check again** asks every one now.
**Who checks**, beside the list, has a switch for each.

A cross from a plugin is said and holds nothing back. To have a place wait for it, tick
the plugin under **Checks** in **Settings → Profile**, beside the versions, the picture
and the fields: then the release is ready once the plugin has looked and found nothing
bad. The calendar goes by the last answer.

**The colour belongs to the deadline, not to the gap.** The same missing
style prompt is a quiet grey note in the queue or a month out, amber inside a
week, and red two days before the slot. What changed is not the work — it's
how much time is left to do it.

At the same distance the amber starts, the journal starts talking: a release
due inside the coming week that is not ready writes a warning to
[History](/kilna/guides/the-history/) — once per release and date, checked at
startup and after every calendar change.

**The day before the slot it is said again, out loud.** A release due
tomorrow that is still not ready writes a second line, which takes the place
of the first in the bell (since v1.37), and kilna tells you with what it still
lacks: a message in the window, or a notification when the
window is not in front, whose click opens the work. Once, like the first
warning; a window left open overnight, or waiting behind the tray, notices it
when the day turns. Since v1.13 the week is looked over in every space of this
machine, open or not: what is said of another names it, and its click opens it.

### Not being reminded

Some gaps you know about and do not want to hear of again. **Do not remind me
of this** - the crossed-out bell - stands on the warning itself (v0.268): on
the checklist in the release dialog and on the overview, on a dashboard row,
on a line under the bell; on the calendar it is in the menu a right click on a
chip opens. It asks which gap, and the answer holds for **every work of that
kind**: silence the concept on one video and no video asks for it.

A silenced item is still on the checklist, in grey, while the list is shown.
It gives no mark on the calendar, no row on the dashboard, no line in the
history and no notification, and publishing does not stop to ask about it. A
warning already under the bell that spoke only of it is marked seen. Silence
the **score** of a kind and the dashboard stops listing its works to score,
and scores to renew, too.

**Settings → Reminders** lists, under what the bell tells of at all, everything
each kind of work is asked for, with
a tick on what is silenced; take the tick off to be reminded again. This is
the space's own, kept in its profile. To say that a place does not need the
thing at all, untick it in **Settings → Profile** instead.

## Moving a release

**Pick a chip up anywhere on it** and carry it to another day. The chip itself
travels under the pointer — title, marks and all — and the day underneath
lights up as you cross it. A press only becomes a drag once the pointer has
moved a little way, so a click still opens the release; the grip on the left
stays as the sign that a chip can be moved at all.

**Carry it to either edge and the month turns.** Rest the pointer in the strip
down the left or right side of the grid and the calendar walks back or forward
a month at a time — a week at a time in the week view — so a date in April is
reachable from January without putting anything down. **Escape** puts the chip back where it was.

Dropping on another day writes that date. Nothing is refused and nothing is
evicted: a day holds as many releases as you put on it. Dropping it on the
queue — anywhere on the pane, or on the strip in the head when the calendar
has the full width — returns it to the queue, exactly as unscheduling does.

**A row of the pane is carried the same way.** A queued release let go over a
day takes that day; a work from **Works** is booked there. The row stays in the
pane and its title travels beside the pointer.

**A day already holding something says so** while a release hovers over it, and
the drop goes through anyway. It is a note about what is there, not a warning
about what will fail. A [closed day](#time-off) says so too — _Closed: Away_ —
and takes the release all the same.

**A day speaks once the pointer rests on it** (v0.111) - a sixth of a second -
so the days a chip crosses on its way say nothing and cost nothing. Letting go
writes the date at once; what the day repeats is said with the line that it
landed, a moment after. Before, every day crossed was asked about in turn and
the date waited behind all of them: on a workspace of a few hundred songs,
several seconds after the drop.

:::note[This changed in v0.44]
Until then a day held exactly one release, and dropping onto a taken one
started a contest: the stronger work kept the date and the weaker went back to
the queue. The only thing that ever asked for a date was a person pointing at a
day, and a rule that argues with a deliberate gesture reads as a fault rather
than as care — so the contest was retired. What remains of it is the pin, with
a narrower promise: see [Keeping a date](#keeping-a-date).
:::

A day with more than two releases shows the first two and folds the rest into
**+N more**; clicking it opens the day, and **Show fewer** closes it again.

## Keeping a date

Some dates are decided rather than proposed: an announced launch, a slot
booked around something else, a release someone is waiting on. Open the
release and tick **Keep this date**.

**A pin is a message to the auto-layout.** It never puts anything on a pinned
day, so the date stays yours while the queue is laid out around it. The lock on
the chip is how you see it from the month view.

It does not stop you. Dropping a second release onto a pinned day works like
any other drop — you can see the lock, and meaning it is the whole point of a
gesture. Until v0.44 the pin also refused other releases outright, because
scheduling was a contest; now that nothing contests a date, that half of the
promise has nothing to refuse.

The pin belongs to the date, so losing the date loses the pin: unscheduling or
clearing the date drops it, and pinning a release that holds no date is
refused.

**A week or a month at once.** The calendar's menu (**⋯** in the head) has
**Keep every date this week** — or _this month_, in the month and the agenda —
and **Free every date** beside it. It pins every planned release of the period
on screen in one step: the month's own days, never the neighbouring days that
fill its weeks. A date already kept keeps the moment it was kept, what already
went out is history and is left alone, and **Undo** takes back exactly the pins
it set.

## Planned slots

A song goes out nowhere itself - its audio, its video and its shorts do - so
until v0.138 putting it on a day was refused. Now a work whose kind has no
door of its own, chosen for a day from the day's **+** or carried onto it,
is **planned** there: a dashed line marked as a plan, warmer once it is time
to make what goes out, with the work's stage dial and its vibe beside the
clock where the day is wide enough. A work has one slot; planning it again moves it. A
slot is not a release: it marks nothing out, counts toward no rhythm, is no
unready release and asks nobody whether it went out - but the guard of
repeats reads its day, so a song is checked against what is planned around
it.

Pressing the line opens its work; right-clicking it and choosing **Edit the
planned slot…** opens the slot: its day, a note, and one press that makes
it real - **Create audio**, **Create video**, **Create short** for a song,
**Book its release** for a work that goes out itself - which makes the work,
books its release on the slot's day - at the usual hour of its kind on that
day, until you give it one - and takes the slot
away, all as one change an undo takes back. **Take off the calendar** leaves
the work as it was. The **Planned slots** chip hides or shows them.

A slot is carried as a release is (v0.237): onto another day, and it moves
there; onto the pane, and it comes off the calendar. Either is said with its
undo.

A slot closes by one rule, the same that silences its reminder: the work's
own release is on the calendar, or something made from it is booked within
`plan_match_window_days` of the slot's day (a week either side unless the
rhythm says otherwise) - a short two months later closes nothing. From
`plan_lead_days` before its day (a week) the Dashboard says the slot -
days left, today, or days late - and the bell warns once when its time comes
and once when its day is past. Both windows are set under **Settings ->
Profile -> The craft -> Planned slots**, beside the rhythm they belong to.

## Planning a period

A channel plans its year before a track of it exists. **Plan a period…** in
the calendar's menu (v0.152) lays out a **month**, a **quarter** or a
**year** from a month you pick, by the profile's rhythm: a rhythm of
weekdays gives each month its grid - Tuesdays, Thursdays and Saturdays, the
weakest day left out of a month with too many, a floating day added for the
peak of a month with too few - and a rhythm of spacing walks its days apart.
Every day is shown before anything is made: a floating day dashed, a day off
and a day something already stands on struck through and passed over.

**Make** then makes, as one change an undo takes back whole, a collection
for each month - of the kind you pick, _Music channel_ gives _Month pack_,
meant to hold the rhythm's target; one of that title already there is used -
and a draft of the kind you pick for each day, at the first stage with
nothing written, [planned](#planned-slots) on its day. A draft has no folder
on disk until something of it is kept there. The collection says which month
it is (v0.179), and the month's arc is written beside it. Open a month's
collection and switch it to **Table** to fill the drafts in one sitting; the
music channel's skill `channel-plan-period` walks the assistant through the
same - the month's arc, a tradition from the bank's free items for each draft,
the neighbouring channels' pictures of the same day kept apart, what those
channels still have in their queues, and the quotas checked.

### A month in one pass

The drafts of a month are written together, not one chat at a time: an agent
that reads the passport, the quotas, the bank's free items, the register and
the neighbouring channels' days answers with **propose_batch_prompts** - a
title, the fields and the Suno prompt for every draft, and the tradition each
takes from the bank. The proposal waits in the agent's chat with a
**checklist**: the space's [quotas](/kilna/guides/the-canon/#quotas-and-banks)
read over the month as it would stand, before anything is written - a prompt
too short, a playlist used too often, a title saying a forbidden word - each
named with the work and the numbers - and the bank's items it takes while
they rest or are locked, or that two of its works take at once (v0.180), and
the register's spent words its titles, prompts and covers say. **Apply all** writes the whole month, marks the bank, keeps
the terms the agent proposed for the register, and one undo takes it back. In a month's
[table](/kilna/guides/collections/#an-open-collection) each row then copies
its prompt and its cover, and **Copy the month** copies them all.

## Putting out by hand

A platform's API quota is often nothing, and a robot filling its upload form
is how a channel gets banned - so since v0.159 kilna's way of putting a batch
out is a walk through it by hand. A door can also go out
[through a plugin](#putting-out-through-a-plugin), on the platform's own API
(v0.224). The walk starts from three places:

- the calendar's menu, **Put out the coming days…**: what is planned for the
  next two weeks, today with them, and has no link yet (v0.180);
- **Put out by hand…** under a collection;
- the same button in the catalogue's bar of ticked works.

Each release goes out at its own place: one batch may hold a clip for
YouTube and a track for a streaming service, and every step is headed by the
place it is for (v0.180 - before, the walk was YouTube's alone). What the
place is handed - the video or the track - is set under its kind in **Settings ->
Profile**, _The file handed over_, and what its links look like is in
[the profile](/kilna/reference/profile-document/#what-a-release-goes-out-as).
The steps come in the order the releases go out; the works left out are named
at the end with why: no release is planned, it is already out, its video or
its track is not made yet.

Each release is one step:

- **Show the video** (or **Show the track**) and **Show the cover** open the
  folder with the file picked, to drag into the browser; **Open the folder**
  opens the work's.
- Every field - the date and the time, the title, the description, the tags,
  the playlists - has **Copy** beside it, which turns to **Copied** once the
  clipboard took it, so a skipped field shows.
- The day and time are in the channel's zone, with its offset. When summer
  time makes that day's offset another than today's, it is said in so many
  words: an upload form asks in your machine's zone.
- Paste the link the platform gave and **Keep the link and go on →**. A link
  to another place is refused before the press; a place whose profile names
  no address takes any. A release whose moment has come is marked out with
  it; one booked for later keeps the link. **Skip this one** goes on without
  a link.

### What goes out by itself

A release booked on its platform goes out there without you, and since v0.180
it is marked out here the same way. When a planned release holds a link of
its place and its moment is past - its day and time in its zone, or its day
when no time is set - kilna marks it released on the day it was booked for,
with the same line in the history and the same use of the bank a mark by hand
makes, and says so. It looks at start and every half minute while kilna runs,
its window open or [behind the tray](/kilna/concepts/the-interface/#with-the-window-closed)
- and since v1.13 in every space, not only in the one on the screen.

Undo takes the mark back, and a release taken back is not marked by itself
again: if it did not go out, kilna does not argue. A release with no link, or
with a link to somewhere else, is left for you to mark.

## Putting out through a plugin

A door can go out through a plugin instead of by hand (v0.224): the
platform's own API, under your own account and your own quota - not a robot
at its upload form. In **Settings -> Profile**, under the kind, _Goes out
through_ names the plugin for each door. A release of that door then has
**Put out on YouTube…** in its details, which shows what goes - the work, the
moment, the file, the cover - and sends nothing until you press. What the
release still lacks of what its door asks for - a cover, a description - is
said there too, and it goes only once you tick **Put it out without that**
(v0.244). The bar fills as the file goes, and **Stop** stops it; until it is
there or stopped, the window stays open. What comes back is recorded as
a link kept by hand would be: a release that went public is marked out on its
day, one booked for later keeps its link and is marked out when its moment
comes, and one undo takes the record back - not the upload.

A plugin's sign-in belongs to the space: each space signs in on its own, in
**Settings -> Plugins**, so two spaces are two channels.

For YouTube the plugin is
[`kilna-plugin-youtube`](https://github.com/lacodda/kilna-plugin-youtube)
(v0.225), through a Google Cloud project of your own. Before it sends
anything, it checks that the day's quota can pay for the whole run - a
project gets 100 uploads a day for every channel, and 10 000 units for the
rest, of which a cover and a playlist take about 100. A video already on the
channel under the release's title is linked, never sent twice. The video is
booked for the release's moment, or goes public at once when the moment is
gone; its cover is put on - a short's only once YouTube has processed it - and it is added to the
[playlists](/kilna/guides/playlists/) the release is in, by their pages rather
than their names since v0.253, so a playlist renamed on either side is still
the same one. An upload cut short goes on where it broke off
the next time, and putting a release out again sends only what is left: a
cover that waited, a playlist that was missing.

**A month in one go** (v0.226). The calendar's **⋯** menu has **Put out the
month on YouTube…** - or the week, in the week's view: every release of the
period on screen that is still planned from today on, has no link yet and
goes out through the plugin, in the order they go out. kilna checks once which
account the space is signed in as, then puts them out one after another, each
recorded as soon as it is there, so closing the window partway loses nothing
that went. A release that cannot go - its title too long, its file gone - is
said in its row, and the rest go on. One that lacks something its door asks
for is left out, with what it lacks in its row, unless you tick that it goes
too (v0.244). **Stop after this one** lets the upload under way finish first.

**When YouTube stops.** A day's quota runs out after five or six uploads, and
a sign-in can be withdrawn. Then the release, or the rest of the month, can
still go out by hand: **Put it out by hand…** opens the walk described above,
with each release's file, cover and words to carry over, and keeps the links
you bring back. Or wait for the quota: it comes back at midnight in
California, and the month put out again takes up where it stopped.

**Links from YouTube.** What went out from elsewhere - by hand in YouTube
Studio, or before kilna - is found with **Find links on YouTube…**, in the
same menu and in **Settings -> Plugins**. The plugin reads the channel once
and matches its videos to releases by title, without the channel's name or
punctuation; the day only tells two of one title apart, and a private video
with no time to go out is left alone until it is booked. What it found is
ticked; untick what is wrong, and **Keep** records the rest as one step, which
one undo takes back. What it could not tell apart, or found with no release,
is listed with why.

**Pinned comments on YouTube** (v0.229). The comment a release's channel pins
under its video is written in the release's **pinned** field, with its other
words. **Pinned comments on YouTube…**, in the same menu and in **Settings ->
Plugins**, looks under the videos of the releases that are out, and writes
nothing: each pinned comment not up yet is **New**, and one whose words
changed here since is a **Change** of the channel's comment there, shown
with what it says now. One already up as written is counted and remembered.
Untick what should not go, and **Put up** sends the rest - each costs 50 of
the day's units. A changed comment keeps its pin. YouTube lets no program
pin a comment, so each new one is listed with **Open to pin**: its menu
there has **Pin**. A video not public yet takes no comment and waits for the
next run, and one with several of the channel's comments under it is left
to change in Studio, since YouTube does not say which of them is pinned.

**Put up by themselves** (v1.14). **Pinned comments go up by themselves**, in
the plugin's place in **Settings -> Plugins**, does it without you for what
goes out from that day on: once a release is out, its pinned comment is put
up at the next [read of the comments](/kilna/guides/comments/#getting-comments-in-read-them-off-the-platform),
outside the quiet hours. It is off until you turn it on, for each space and
on each machine: turn it on where kilna runs most, and on one only. A comment
that is there with other words is left for you to settle, and so is what went
out more than a week ago. Pinning stays yours: the notification opens the
work.

## How a release did

YouTube Studio's Advanced mode exports a table of every video - views,
impressions, click-through, how much of it was watched, likes, subscribers.
Since v0.160 **Settings → Data → Numbers from YouTube Studio** reads that CSV
(in English or in Russian, as Studio wrote it) and matches each row to its
release: by the video's id in the release's link, else by its exact title.
It shows what it found - and the rows that match no release - before
anything is kept; **Keep the numbers** writes them all as one step, and one
undo takes them back.

The numbers then stand under the release on the work's card, with the day
they were read, and the catalogue has a **Views** column (off until chosen in
**Columns**) to sort by. Read the export again next month and the new numbers
join the old ones (v0.180): the card says how the views grew since the
reading before, and **earlier readings** opens the rest. A second reading of
one day corrects the first. The readings of the last two months are all kept;
an older month keeps its last.

### Numbers from the plugin

When a door goes out through a plugin that reads numbers - such as
`kilna-plugin-youtube` 0.3 - there is no file to export (v0.227). A release
that is out with its link has **Refresh numbers from YouTube…** under its
fields, and **Settings → Plugins** has the same for every such release of the
space at once. Nothing is read until you press **Read the numbers**: a
reading spends a little of the platform's daily allowance.

The plugin reads the views, likes and comments everyone sees, and - where the
platform's own analytics answer - the watch time, how much was watched and
the subscribers gained. Each number belongs to its release by the release's
own link, so nothing waits to be ticked: what was read is kept at once,
beside the readings before it, and one undo takes it back. A reading keeps
only what it read: click-through, which only the export has, stays with the
export's reading under **earlier readings**.

### What worked

Once there are numbers, the dashboard has **What worked**: the genres and the
themes whose releases were watched more than usual, best first, with how many
works that rests on - and **Plan the next month** beside them.

_Usual_ is the middle release of the same place: a short is watched ten times
as often as a clip, and that says nothing of either. So `×2.5` means two and a
half times the middle one, whatever the place. A place is compared once three
of its releases have numbers, and a value is named once two works share it; a
song counts once, however many clips and shorts it has.

What is compared is the profile's: the fields marked **Releases are compared
by it** in **Settings → Profile → Fields** - a channel's genre, tradition and
mood as shipped - and the meanings the
[register](/kilna/guides/the-register/) ties to works.

An agent planning the month reads the same thing (v0.200). The `calendar` tool
answers with `what_worked`, each value with the number of works it rests on.
**Write with the assistant** on a collection asks the assistant to lean the
month toward those values.

## Time off

Some days nothing should go out on: a holiday, a fortnight away, the week of
a move. Close them as **time off** — from the calendar's menu (**Time off…**),
or by right-clicking a day (**Close this day…**). A span has two ends, both
inside it, and a name the calendar shows on every day it closes; one day is a
span whose ends meet. Spans may overlap — _New Year_ inside _Away_ — and both
stay true.

A closed day is drawn hatched, its name beside the date, and in the agenda a
run of closed days is one line by its name.

**It closes the days to the auto-layout, not to you.** The layout never plans
anything onto a closed day, and a plan previewed before a day was closed is
refused when you book it. Putting a release there by hand still works: the
day says _Closed: Away_ while the release hovers over it, and takes it.

**Closing a day moves nothing.** When a span you save closes days something is
already planned on, kilna says how many and offers **Move them out** — a
[shift](#shifting-the-plan) from the span's first day by its length, previewed
on the calendar like any other. The list of spans offers the same for each one
still to come.

The time off is part of what [MCP](/kilna/reference/mcp/) clients read with the
calendar, and of the [markdown export](/kilna/reference/data/#export-to-markdown)
(`time-off.md`). See
[ADR 0062](https://github.com/lacodda/kilna/blob/main/docs/adr/0062-a-closed-day-closes-the-layout-not-the-hand.md).

## Shifting the plan

A week lost to illness, a fortnight away added after the plan was made: the
whole plan from a day on has to move. **Shift the plan…** in the calendar's
menu, or **Shift the plan from here…** on a day's right-click, asks three
things — from which day, by how many days, later or earlier — and shows the
answer on the calendar before anything moves: every release that would move is
a ghost on its new day, and a bar above says how many, by how much, and what
stays.

- **What moves** is every planned release dated on or after that day.
- **What stays**: anything already out, and every [kept date](#keeping-a-date).
  The bar names how many kept dates stay; to move them too, free the period's
  dates first.
- **By plain days.** Every release moves by the same number of days, so the
  gaps between them — your rhythm — stay as they were. A release that would
  land on a closed day is counted in the bar rather than pushed past it:
  stepping over would bunch the days after the closure.
- **Never into the past.** A shift that would put something before today is
  refused, naming the release.

**Shift** books exactly what the bar showed; if the calendar changed in
between, the whole shift is refused and you preview again. One line goes to
[History](/kilna/guides/the-history/), and **Undo** puts every release back on
the day it left.

## Claiming a slot

A calendar **slot** is a date, and a date holds as many releases as you put on
it. Scheduling a release for a day — from the queue, by dragging a chip, or by
typing the date into the release itself — writes that date. Nothing is
compared, nothing is refused, and nothing already there is moved.

Two exceptions to "nothing else happens", both about the queue rather than the
date: a release that had no date leaves the queue when it gains one, and a
release that loses its date returns to it.

:::note[This changed in v0.44]
A slot used to hold exactly one release. Claiming a taken one started a
contest — the stronger work kept the date, the weaker returned to the queue
with its plan intact, a tie went to whoever was already there, and an unscored
release could never take a date from a scored one. The rule was retired when
it became clear the only thing it ever argued with was a person choosing a
date deliberately. The score still orders the queue and still drives the
auto-layout; it just no longer decides who may have a day.
:::

## A day that has passed

Let go over a day behind today, nothing is put there at once (v0.237): the day
says it has passed while you are still over it, and kilna asks which of two
things you mean.

- **It went out that day…** puts the release on the day and opens the mark
  with that day already in it, for the link - entering what shipped, as it
  shipped.
- **Put it there as planned** keeps a plan on the day it was for. It is overdue
  from that moment, and the Dashboard will say so.

A planned slot is offered the second only: it is no release, and cannot have
gone out. Choosing a work for a passed day with the day's **+**, or picking a
day for a release from the queue, asks the same.

## Rescheduling and released slots

Scheduling a release into the day it already holds writes the same date again
and changes nothing else. Once a release has been marked **released**, its
date is history rather than a plan — it stays on the calendar, dimmed, and
takes part in nothing.

## Marking released

When a release actually goes out, mark it **released**, optionally attaching
the link it shipped under. This is a state change kilna records, not an
action it performs — nothing is published, uploaded, or posted from here.
Marking a release without a link a second time keeps whatever link was
already recorded rather than clearing it.

**The link says where and when** (v0.97). The dialog - the same from the
calendar and from the **Release** block - asks for the link first, and reads
what you paste into it:

- **Where.** Each place of a kind knows what its addresses look like (the
  door's [`links`](/kilna/reference/profile-document/) in the profile), so a
  Spotify link on an audio release planned for YouTube picks _Streaming_,
  and a `youtube.com/shorts/` link picks the short. The most specific
  pattern wins; when two places match equally well - a premiere and an
  upload are both a watch page - nothing is picked rather than guessed.
- **When.** A link whose path carries its day - `/2026/10/14/the-post`,
  `/posts/2026-10-14-the-post` - fills the day it went out.

Either is said under its box, _Read from the link_, and fills only a box you
have not picked by hand. A release whose link was written before the mark
opens with what that link says. The place is changed **as part of the
mark**: one undo puts back the mark, the place and the title's tail
together.

**The day is yours to name.** It starts from the day the release was planned
for and can be changed. Marks are often made after the fact - days later, or
while entering something that shipped long ago - and a mark that could only
ever say "now" made every late one quietly wrong.

**A mark can be taken back.** _It did not go out_ returns the release to
planned and clears the day it shipped, leaving the work's
[status](/kilna/guides/statuses/) to follow on its own. **The link is kept**:
an undone mark is usually a mis-click or a release pulled after the fact, and
the address it was published under is the one part worth not retyping. Clearing
it is a separate edit.

**After the day, kilna asks** (v0.97). A release whose day has passed and
that is still planned is a [finding](/kilna/guides/the-dashboard/) - _its day
has passed and it is not marked out_ - from the day after: it went out and
the mark is missing, or it did not and needs another day. A release out for
two days with no link kept for it is another - _it went out, and no link is
kept for it_. Both open the publication's overview, where the release is
marked and its link written; a dismissed one comes back only when the
complaint changes, as a passed day moved to another day that passes.

**Many at once** (v0.111). When plans have piled up behind today - a plan
carried over from elsewhere, a month nobody marked - the dashboard gathers
them under [Their day has passed](/kilna/guides/the-dashboard/#their-day-has-passed)
with the two answers as two buttons: **Mark as out**, each on the day it was
booked for, or **Take off the calendar**, back to the queue.

## Who can still see it

A release that went out does not always stay in front of everyone: a video is
closed because the song was mixed anew, left to those who have its link, or
deleted. It still went out - its day, link and numbers stay as they were - so
since v0.249 kilna keeps that beside the mark rather than in place of it.

**Availability…**, in the menu of a release that is out, says how it stands
there: **Open** to everyone, **By link**, **Closed** to all but its owner, or
**Deleted** - with the day since when, and why, in your own words. The card
then says it beside the release's day, in colour: _Closed since 3 Dec · Mixed
anew_. A press there opens the same form. The ready mark, the calendar's hover
card, the list of a song's publications and the status in the
[catalogue](/kilna/guides/the-catalogue/) wear its glyph, and the catalogue
gains a slice, **Not open to everyone**.

A release taken down is left out of what the platform is asked about: its
numbers, comments and pinned comments are no longer read. Taking back the mark
that it went out takes this back with it.

**On YouTube.** With `kilna-plugin-youtube` 0.6 the same form does it there:
choose how it should stand, leave **Change it on YouTube now** ticked, and the
button says what it will do - _Close on YouTube_. The video is changed first
and the record after, as YouTube answers. One undo takes back the record, not
what was changed on YouTube: open the video again the same way.

**Check on YouTube** in that form reads how the video stands there, and
**Check what is open on YouTube…**, in the calendar's **⋯** menu and in
**Settings → Plugins**, reads every release that is out through it. What was
closed, opened or deleted there since the last look is kept at once and
listed, as one step. **Refresh numbers** notices it too.

**kilna deletes nothing on a platform.** There is no button for it: a deleted
video does not come back, with its views and comments. Delete it in YouTube
Studio, and say **Deleted** here - or let the next check find it gone.

## What a release goes out as

A release carries the text it ships under — a title, a description, tags, a
comment to pin beneath it. Which boxes appear is your profile's answer, not
kilna's: a video's YouTube release is asked for four things, a beta read for
two, and a kind that names no fields simply shows none. The list is the
release kind's `fields` — see
[the profile document](/kilna/reference/profile-document/).

The boxes are in the **Release** block of the publication's overview, under
its place, day and hour. They save as you leave each one, and each can be
copied on its own, which is what you are doing with them: pasting them into
the place the thing is actually being published.

### A title for the audience, and its tail

A publication's own name is kilna's word for it — _Harbour lights (audio)_ —
and the audience never sees it: Studio's title fields read **`{origin}`**,
the title of the song the publication is made from, even for a short cut
from the clip.

A field may keep a **tail**: write one, and the title of an audio's YouTube
release always ends with, say, _" (audio)"_, a clip's with none. Studio ships
no tail since v0.128 - a tail is a channel's own convention - and a space
that had one keeps it. The release keeps it whoever writes
the rest — you typing, the template, the assistant, an agent — and takes it
off again when the release moves to a place that keeps no tail. An empty
title stays empty. The tail is the field's `suffix` in
[the profile document](/kilna/reference/profile-document/).

A tail may also say that the release **opens its song**. The audio a song
premieres with - the first of what was made from the song to go out, or the
one booked for the earliest day - can go out as _Harbour lights (Song premiere 2026)_, while an audio that follows its clip keeps the plain tail. The year is the
year it goes out, and the words are those of the title's language: a title in
Cyrillic letters takes _(Премьера песни 2026)_. kilna settles it again every
time the release or one of its siblings is booked, moved, made, marked out or
taken back - book the clip a day earlier and the audio's title loses the
premiere; move the audio into January and the year changes. A short never
takes the premiere, even out a day before as a teaser: it is an excerpt. What
went out keeps the title it went out under. The premiere's tail is the
field's `premiere`, and a short is a kind with `excerpt`, in the profile
document.

A premiere is old news by spring, so Studio's audio keeps **two titles for
later** beside the one it premieres under: the song's name and a hook after a
dash - a line of it, an image, a mood, the genre - each built unlike the
other, with the plain tail and never the premiere's. The
assistant writes them with the rest; months on, copy one to the platform, and
type it into the title if kilna should say what the track is listed under
now. A title is counted to 100 characters, YouTube's own limit.

### Without the singer's marks

A description that quotes the lyric — the audio's `{donor:lyrics}` — reads it
as the public does: the capital vowels that mark stresses for the singer are
lowered and every respelling you keep is put back (_МарсЭль_ becomes
_Марсель_). The same goes for what the assistant or an agent proposes for a
field. What you type into a field yourself is left as you typed it. See
[Singing a text](/kilna/guides/singing-a-text/).

### Writing them from the work

A field may carry a **template**, and then kilna can fill it for you. The
template is written in the same language an [assistant
action](/kilna/guides/the-assistant/) uses — `{title}`, `{role:lyrics}`,
`{scenes}` — and it means exactly the same thing in both places.

**Write these from the work** fills every templated field at once. Fields
without a template are never touched: those are the ones you type by hand, and
overwriting them with nothing is the one thing the button must not do. If a
field reads a version role the work has not been written in yet, it is not
filled blank — kilna says which field is waiting on what, and the rest are
still written.

Once something is written, the button asks before replacing it.

### What it goes out under

A template fills a field from the work's own words. Writing a description a
channel would post is a different job: it reads the song the release goes out
for, the channel's voice and signature, and the eight releases that went out
or are booked closest to now, so this one is not built the way they were.
That is the **Release meta** button on a release - an [assistant
action](/kilna/guides/the-assistant/) about one release (`"scope": "release"`).

Studio's method treats the channel's description template as a set of moves
to choose from, not an order to fill in: a release takes two or three of
them, and no two releases running are built of the same moves. It reads the
recent ones as shapes - how each opened, how long it was, whether it said
what the song is about, how it ended, how its pinned comment was made - and
takes another; the habits that give a machine away (the same skeleton every
time, _this song is about..._, a favourite line in every pinned comment, the
emoji in the same place) are named so it avoids them. The title is the song's
name alone; the tail is kilna's. When the channel's card keeps pools of moves,
assemblies and forms of a pinned comment, the method is handed a few of each
drawn at random for this text, builds from them, and says which it took - see
[the canon](/kilna/guides/the-canon/#through-the-eyes-of-a-task).

It runs in the background. When the answer comes, **the fields nobody has
written yet are filled** at once - you asked for them. The ones you had already
started are not touched: what the answer says about them waits under the
release, each field beside what you wrote, to take one at a time or all
together, or to turn down. A proposed field is shown with the tail the place
adds, so a title that differs from yours only by _(audio)_ or its premiere is
not offered as a change.

Running it again on a release that already has words asks for **another
take**, not a polish. What the fields hold is handed over as an earlier take
to stay away from: the new one is written from the song as it stands now -
its current text, its fields, the card - with another opening,
other details, other moves, another form of the pinned comment, other titles
for later and the tags gathered again. Only the title stays the song's name.
A clip, an audio release or a short made with
**Make…** starts it on its first release by itself, and its Cover tab says
while it is writing.

An agent working through [MCP](/kilna/reference/mcp/) proposes the same way
(`propose_release`), and fills nothing: its fields all wait for you. Since
v0.250 it may also propose a field empty - the card says _cleared_ - and when
the release goes out: its day, hour and time zone stand above the fields as
one thing to take or leave. A day you moved after the proposal was made stays
yours; only what it says of the slot is written.

### A character count, not a limit

A field may state how many characters the place it is going will accept. The
count is shown beside the box and turns red past the limit, and that is all it
does. kilna is not the authority on what a platform accepts this month, and a
box that refuses to hold what you typed is a box you would type somewhere
else.

### A month at once

On the calendar, **Write what they go out as** fills every release still
planned in the month on screen. It reads the whole month rather than what the
kind chips are showing: narrowing the view is a way of looking, not an
instruction about which releases to write.

What has already gone out is never touched. Its metadata is the record of what
it went out under, and rewriting that from today's text would quietly rewrite
history.

## The link

A release's link opens in your browser and can be copied from the row's menu.
It is shown as its host and path rather than in full, so a long address does
not push everything else off the row; hovering shows the whole thing, and
copying copies the whole thing.

Only ordinary web addresses open. A link is typed by a person, and a `file:`
address or a scheme belonging to some other installed program is not something
a note about a publication should be able to launch — the field says so while
you type rather than failing silently later.

## Editing a release

Clicking a chip opens the release: its place, its date, its hour and the
link. The same fields stand in the **Release** block at the top of the
publication's overview, whose menu carries the rest of the actions on this
page: marking it released, taking that mark back, returning it to the queue,
copying the link, and deleting it. What the calendar can do to a release and
what its work can do to it are the same list, minus the drag that only a grid
can offer.

**The hour** is for the places that ask for one. While the box is empty, the
release goes out at the usual hour of its kind on its day (the
[rhythm](#the-rhythm-and-the-auto-layout)'s _usual hours_), and the line under
the box says which - _Goes out at its usual hour, 08:00_. Typing an hour gives
the release one of its own, which a rule changed later leaves alone. The hour
is said in a **zone**:
the first time you set one it is the zone this computer is in, and the
**Zone** box beside it - type a city, _asun_, _mosc_ - says whose clock it
is on: the platform's, the audience's. When the release's zone is not this
computer's, the box says the same moment on your clock - _06:00 on your
clock_, with the day too when the hour crosses midnight. The zone is kept
with the release, so it still means one moment when it is read elsewhere.

A day's releases are listed in the order they go out - by the hour, its own or
the usual one, the ones with neither after - in the agenda, in the week and in
the release dialog's day. The week's cards show the hour over the
title, the agenda's rows before it, and the hover card says it with its zone;
a usual hour reads fainter, and the hover card calls it one. The calendar
files and the batch put out by hand go out at the same hour.

Changing
the date here **moves** the booking rather than bidding for a new one — a date
typed into a form is a correction, and the app pushing back mid-edit would be
answering a question nobody asked. Clearing the date returns it to the queue,
which is the same thing unscheduling does.

The move is written to [History](/kilna/guides/the-history/) and the work's
[status](/kilna/guides/statuses/) is worked out again, exactly as when a slot
is claimed. A release that moved without either would leave the work calling
itself scheduled after its date was cleared.

## Taking a release out of the calendar

**Take off the calendar** clears a release's date without touching anything
else: the release stays exactly as planned, just without a slot, and returns to
the queue. A [planned slot](#planned-slots) has the same button, in the same
place: the slot goes and its work stays.

## From a slot to its work

A click on a chip goes to its work. A slot's dialog, opened from the chip's
menu, always ends with **Open the work** as well, whether the release is
planned or out. A slot that went out says so at its foot, with the link when
one was recorded; marking it released and taking it off its day are offered
only while it has not (since v0.117 - a released slot with no link recorded
had no foot at all until then, and no way from the calendar to its card).
