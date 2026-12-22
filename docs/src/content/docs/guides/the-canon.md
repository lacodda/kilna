---
title: The canon
description: The world your works share, kept as cards of facts — each with a layer, a state, a source and a time — so every task reads exactly what it may, and the assistant proposes what a new text adds.
---

![The canon of a demo space: a card of the songs' theme, with what is known of it by section and the place it is tied to](/kilna/screens/canon.png)

A body of work that runs for years grows a world: the people in it, the
places they go back to, what happened to them, and the channel itself — its
marks, its palette, its voice, the words it never uses. The **canon** keeps
that world as **cards**, and what a card knows as **facts**: one short
statement each, with who may hear it, whether it is settled, where it came
from and when it happened in the world.

A card is a note of a kind the profile gives sections — in the Studio
profile a channel, characters, locations, objects, groups, events, themes
and lore. Notes of those kinds live here rather than on the
[Notes](/kilna/guides/notes/) screen; the note itself is still there, as the
card's free text. A craft whose profile names no kind of card has no canon
and no Canon screen. The kinds and their sections are words of the craft,
in the [profile document](/kilna/reference/profile-document/#cards-of-the-canon).

## The Canon screen

**Canon** in the menu opens every card: the list on the left, grouped by
kind — the project passport first, the heroes of single works last — the
open card in the middle, its pictures and relations on the right.

**Every shipped profile but the blank one has a canon** since v0.141, and
each has a **passport** - the root card of the project: *Project / Brand* in
Studio, *World / Book* for a novel, *Publication / Blog* for a blog, *Show /
Podcast* for a podcast. A new space is made with its passport, named after
the space, and while the canon holds nothing else the screen offers a
**quick start**: fill in the passport, make the first card, or set it up
with the assistant in a chat of its own. A blog's canon also keeps personas,
topics and cases; a podcast's, guests and segments.

- **The search** finds a card by its name, its other names and its facts.
- **The chips** narrow the list to cards holding settled facts, drafts to
  settle, or live zones. A card with drafts shows how many beside its name.
- **New card** asks for a kind and a name; a card can live at one work — a
  hero of one song — from the start.

The cards that are somebody have a screen of their own, by their faces and
their groups: [Characters](/kilna/guides/characters/).

## A card

Along the top: the card's face (its newest portrait, or its initial), its
name, its **other names** — the forms the texts use, comma separated, which
is how kilna finds where it appears — and **who may know it exists**:
known to all, internal only, or only in the works.

**The summary comes first**, under the name (v0.142): what the card is, in
a few sentences read before its facts - the card's free note. Write it by
hand, or press **Summarize from the facts** for the assistant to propose one
(kept with one press), and **Gather facts from the summary** to have what
it says proposed as facts under the sections.

**A card shows the sections that hold something.** The rest wait under
**+ Add section**, which opens the one you pick ready for its first fact; a
section turned off in the profile is not offered there, though one that
holds facts still shows them. When the assistant has proposed facts nobody
has settled, a line over the card says how many, with **Review** - to the
first of them - and **Accept all**.

Every section folds by the arrow beside its name, which also says how many
entries it holds; **Fold all** and **Unfold all** do it for the whole card,
and the folds are remembered for the kind of card - the next character opens
as the last was left. A section of more than eight facts shows its first
five and **Show all**. A card of ten facts or more has a **search** of its
own and the state chips: only the matching facts show, in the sections that
hold them, opened. The groups of the list on the left fold too.

Every section is a list. **+ fact** opens the editor - **One line** or
**As a list**: a pasted list becomes one fact a line, its bullets and
numbers taken off, all of them added as one change an undo takes back. The
editor holds the statement, and under **More options** the layer, the state, the source and when it
happened - a new fact is public and settled unless you say otherwise, and a
fact that already says otherwise opens with them on show. `Ctrl+Enter`
saves, `Esc` leaves.

The layers' letters and the states' words appear on a card only where they
say something: a card holding a fact that is not public, or one still a
draft or a live zone - or while a task's reading is looked at. A card of
public, settled facts reads as a plain list.

**The passport** is a board of panels, every main one on show - it is a form
to fill - and the templates a release's text is written from (Studio's
description template, moves, assemblies, pinned forms, captions and signature
details) folded under **Advanced publication templates**.

### Layers

Every fact has one of three layers, marked **A**, **B** and **C** beside it:

- **A — public.** Said anywhere: a cover, a release's text, a reply.
- **B — internal.** The works take the detail, never the name, the date or
  the address. "Lives above a bakery" goes into a verse; which bakery never
  does.
- **C — only in the works.** Never said outside them; asked directly, the
  answer is the formula the channel uses.

A card has a layer too: a card that is internal does not exist for a cover
or a public text, whatever its facts say.

### States

- **Canon** — settled.
- **Open** — a live zone, left open on purpose: the next song is meant to
  settle it. The works read it; a cover does not.
- **Draft** — proposed and not settled yet. Everything the assistant
  proposes arrives as a draft; **Make it canon** settles it. A section
  holding several drafts says **Make all N drafts canon** beside its name:
  read them, and settle the section in one go - one undo takes them all back
  to drafts, and a fact that was canon before stays canon.
- **Retired** — no longer true. Retiring asks why, and the fact is kept
  crossed out with its reason, so the next picture or text does not bring
  it back. **Bring back into the canon** undoes it.

### Source and time

A fact can cite **a work** and the line it was read off (the source links to
the work), **a decision**, or **a document**. A fact can be marked as
holding for one work only — an outfit for a single release.

**When in the world** is written as told — *winter 2022/23*, *the summer
before the flood* — and kilna places it on the timeline from the words when
it can: a year, a month, a season, a day. When it cannot, or places it
wrong, type the place yourself as `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.

**Timeline**, at the top of the screen, lays every dated fact of every card
out in the order it happened, year by year, each under the card it is a
fact of; the lens dims it the way it dims a card. Click a name to open the
card.

### Sections of other shapes

Most sections hold statements. Some hold more than words, which is what
lets the channel be a card like the others:

- **Slots** — a caption's slot and its words; a template's parts. A
  section may offer the names its slots take (v0.147): a place's angles
  offer *wide*, *medium* and *detail*, its passport *type*, *scale*,
  *palette*, *textures* and *key objects* - one press fills the name in,
  and a slot of another name is kept as written.
- **Details** — a signature detail: its name, an English template for a
  picture generator, where it acts (covers, frames, scenes) and whether it
  is on by default. `[[card:id]]` in a template brings in that card's
  description.
- **Palette** — a colour and what it is for.
- **Marks** — a variant of the mark: its code, what it means, its
  description for a generator.
- **House styles** — bricks of the [style dictionary](/kilna/guides/styles/).
- **Dressing kits** (v0.147) — what the channel is dressed in: an avatar, a
  banner, a watermark. A kit has a name, the prompt it is drawn from, what
  a picture of it keeps out and the idea of it; the pictures drawn of it
  hang under it, and **Use this one** on a picture rings it as the one in
  use. **Before the rebranding** sends a kit to the archive - kept, said
  apart, and out of the way of the current look. Kits are for people and
  generators: a text written beside a work never reads them.
- **Quotas** and **Bank** (v0.151) — the rules the works are checked
  against, and a pool of themes taken in turn: see
  [Quotas and banks](#quotas-and-banks).
- **Playlists** (v0.251) — the space's own [playlists](/kilna/guides/playlists/),
  under their topics. They are written on their own screen; what is written
  here are the rules for all of them, such as how many a release goes into.
- **Bans** — what must not appear. A cover reads a picture's bans into its
  negative; a public text reads the bans of texts. Studio keeps them apart on
  the channel and on a character - *Bans* for what is said, *Picture bans*
  for what is drawn - so moderation words and the rules of the voice stay
  out of a picture's prompt.

Each shape has its reader in the [cover constructor](/kilna/guides/the-cover/):
details are its switches, marks the family a cover picks from, the palette
its accents, house styles the bricks it offers first, slots the captions of
a dressing, picture bans its negative.

The channel card lays these out as a board of panels rather than one
column.

### Quotas and banks

A channel that puts out thirteen tracks a month keeps rules a person would
otherwise count by hand: a Suno prompt of 400 to 500 characters, no more
than four tracks of a month in one playlist, at least five angles of a cover,
no artist's name in a title. Since v0.151 these are entries of the
passport's **Quotas** section, each a rule a machine can measure:

- **the field** - `title`, `tags`, `cover`, a text's role (`suno_prompt`,
  `lyrics`), an overview field (`genre`, `angle`), a release's field
  (`playlists`, or `youtube.title` for one door's) - playlists are counted by
  what stands in each, one set aside not at all (v0.251);
- **what is measured** - its characters, its words, how many works carry
  each value, how many values differ, how many times a pattern matches, which
  share of the works have it, or words it must not say;
- **against what** - between two numbers, at least, at most, exactly;
- **over which works** - each work alone, a month's or a collection's works
  together, or all of them;
- **how strict** - a warning, or a must; and whether it is checked at all.
  **Only where** narrows a rule to the works whose field says one of a few
  values - only the tracks, or every work but the clips.

**Check** beside the section measures the whole space; **Check the month's
quotas** in the calendar's menu measures the month on screen, and **Check
quotas** under a collection's **More** its works. A month holds the works with a day in
it and, since v0.179, the ones with no day yet whose collection is that
month's. Each breach names the rule, the work
- or the works together - what was measured and what the rule wants. A
prompt written beside a work is told the rules that are on, so a model keeps
to the numbers the check measures, and the assistant reads the same check
through MCP (`quotas`). No number is written in kilna: they are the space's.

A work that breaks a rule of its own says so on its card (v0.179): **2 quotas
broken** stands in the header beside its status, and a press opens the report.
A work that holds every rule says nothing. What an assistant or an agent
proposes for a work is read the same way before you apply it - see
[Applying](/kilna/guides/the-assistant/#read-before-it-is-applied).

A **Bank** is a pool of themes taken in turn - the traditions a channel
draws its tracks from. An item has its name, its group, what it is made of,
how many months it rests after a use, when it was last used and by which
works, and whether it is locked for good. The card says where each stands
today - available, resting until a month, locked - and narrows to one of
them. **Mark used by a work…** on an item records a use; a bank whose
section names a work field (`binds` - the music channel's `tradition`)
marks its item by itself when a release of a work naming it goes out, and
one undo takes back the mark and the use. A prompt about a work is handed only
the items free on the day it goes out (v0.180), and one about no work, or about
a work with no day, those free today.

Such a field offers the bank where it is written (v0.179), on the work's
**Overview** and in a collection's **Table**. Click it and the items drop
down: the free ones first, with their group and what they are made of, then
the rest, each with why it is not free - *resting until* a month, *locked*, or
*named by* another work that is not out yet. Free is read on the day the work
goes out, or today for a work with no day, so a theme that rests until April
is free for a track booked in May. Choosing writes the field and nothing else;
the item is marked used when the work goes out. You can pick one that is not
free, or type words no bank has.

### Places in detail

Since v0.147 a place of Studio and of a novel has more than its look:

- **Passport** - its type (interior, exterior, landscape), scale, palette,
  textures and key objects, each a named slot.
- **For a generator** - the place in English, the way a picture generator
  reads it: a description, and one more per light or epoch when the place
  has them.
- **Angles** - wide, medium and detail: what each shows, with its reference
  pictures pasted onto the angle itself.
- **Picture bans** - what a picture of it keeps out, read into the negative
  of a cover it is the hero of.

The description for a generator is written from the passport, the words
for a generator and the look together.

**A variant of a place** - its epoch, its state, the mill in the twenties -
is a card of its own, joined to its base by the relation **Variant of**.
Everything the base holds holds for the variant unless the variant says
otherwise: a task reading the variant reads its own facts and then the
base's, said as the base, and the variant's description is written from
both. A base is never read as its variant's.

### Cards that are never drawn

A kind of card may be marked as never drawn (v0.147): Studio's
**Competitor** - another channel, its strengths, what does not work for it
and what to take from it. It stands in the canon and is read by tasks like
any card, but is never offered as a cover's hero, and no description for a
picture is written of it.

### Relations and where it appears

**Draw a relation** joins two cards: a kind from the profile (*family*,
*neighbour*, *member*, *place*…), a word for each side — *neighbour* one way,
*neighbour and first listener* the other — and a layer of its own. A
relation is one line between two cards; it shows on both, from each side.
The kinds are named in **Settings → Profile → Canon**, under **Kinds of
relation**.

**The graph** (v0.143). On the right of an open card, under **Around it**,
the card is drawn among the cards it is related to: itself in the middle,
the others on a ring in their kinds' glyphs and colours. Hover a card for the
whole relation and who may know of it; press it to open it. A card related to
many others shows the nearest of them - the kinds of relation in the order the
profile lists them - and a node with the number of the rest, which opens them
[on the map](#the-map-of-the-canon). **All relations** lists every one under
the drawing, and **Add a relation** draws another.

**Where it appears** is counted, never typed: the works it is the hero of,
the scenes that point at it, the texts that name it or one of its other
names as a whole word, the covers that picture it, the works its facts
cite. A hero of one work seen in three says it may belong to the whole
channel; **Raise to the channel** lets it go of the work.

### Pictures and the description

Paste a picture (`Ctrl+V`) or drop one onto the side panel. Each has a
role — portrait, reference, outfit, mood, still, mark, kit — and the newest
portrait is the card's face. A picture opens large on a click, is copied
with `Ctrl+C` and can be dragged into another program, as
[any picture in kilna](/kilna/guides/files-and-covers/#any-picture-anywhere).

A picture generator does not know who the card is; it needs the card in
words, the same words every time. The box **For the generator** holds that
description, in English, under the section it is written from — a
character's looks. **Describe** asks the assistant to write it from the
settled public facts of those sections and the reference pictures; you can
also write it by hand. When one of those facts changes, the box says the
description is **stale**. A scene or a template naming a card is given its
description, never its name.

## The map of the canon

The **graph** button over the cards opens the whole canon as a map: every card
that is related to another, every relation a line. A card is larger the more it
is related to. The cards land in the same places every time, so you can learn
where someone stands.

- **A card with a portrait** wears it; the ring round it says its kind (v1.21).
- **Press a card** to open it beside the map - the card itself, to read and to
  write in. Its relations light up and say what they are. **Press it twice**,
  or **Open the card**, to go into it; the way back finds the map as you left it.
- **1 step** and **2 steps** over the open card leave only what stands around
  it: the cards related to it, or those and the ones related to them. Press
  another card there, and the map is drawn around that one.
- **Drag** the ground to move the map; the wheel zooms where the pointer is.
  Names come up as there is room for them. The button with four corners shows
  all of it again, and the arrows beside it give the map the whole window -
  `Esc` steps back.
- **Find on the map** marks the cards with that name, or with that other name.
  `Enter` opens the first of them, and again the next.
- The chips hide kinds of card. **Relations** hides kinds of relation, and the
  cards and relations of a layer - to see what may be said in public, leave
  only that.
- **Not related** in the corner counts the cards nothing is related to, and
  shows them in rows under the rest.

A line is whole when the relation is public and broken when it is not. By the
keyboard, `Tab` stops on the map once and the arrows go from card to card;
`Enter` opens a card beside the map, and once more goes into it; `+`, `-` and
`0` zoom and show all.

## Through the eyes of a task

**How the AI reads this**, over the cards, opens a switch — **Everything**,
**Cover**, **The work**, **Public text** — that shows the card as that task
sees it, dimming what it may not read; the button says the lens while one is
on, and nothing dims until you pick one:

- **The work** — a lyric, a chapter, a script — reads every fact that is
  not retired, drafts and live zones included.
- **A cover** reads only settled, public facts of a public card, in the
  sections the profile gave covers — a character's looks, outfits, symbols
  and picture bans in the Studio profile.
- **A public text** — a release's text, a reply to a comment — reads only
  settled, public facts in the sections given to it. A card that publicly
  does not exist is not seen at all.

Which sections a cover or a public text reads is the profile's to say:
**Settings → Profile → Canon**, under each section, **Read by, beside the
work**.

It is one rule, and everything reads through it: this screen, the
assistant's actions and an agent over [MCP](/kilna/reference/mcp/). A draft
of a reply to a [comment](/kilna/guides/comments/) is given the canon a
public text may see, and nothing more; a release's fields read it the same
way (`{canon:public}` in the
[profile document](/kilna/reference/profile-document/#template-placeholders)). **Show
what a task receives** opens the very text the assistant is handed for the
card through the lens chosen.

A section may be a **pool** the profile draws from: Studio's channel keeps
its moves of a description, the assemblies they are put together by and the
forms of a pinned comment, a hundred-odd entries between them. A prompt is
handed a few of each, drawn at random every time it is written - eight moves,
three assemblies, four forms - so no two texts start from the same handful:
a writer handed the whole pool reaches for the same few. The card shows every
entry and says beside the section's name how many a prompt reads; the
section's `draw` in [the profile
document](/kilna/reference/profile-document/#cards-of-the-canon).

## The assistant proposes

The assistant never writes the canon. It proposes, and you keep what you
want:

- **On a song** — *Gather facts into the canon* reads the text and
  proposes the cards, facts and relations it adds, each fact citing the
  song and the line it was read off.
- **On a selection** — select lines in a version's text and press **To the
  canon** in the version's tools: the facts come back with that version and
  those lines as their source.
- **On a card** — *Gather facts from the note*, in the card's menu, turns
  its free note into facts under its sections; *Describe for the
  generator*, under the description, writes the description.

A proposal lists every item under a box: new cards, facts on cards old or
new, sharper wordings of facts already there, facts to retire with the
reason, relations. A fact that **contradicts** one the card already holds
shows both, side by side, before anything is written. **Keep all**, or
untick what you do not want and keep the rest. Waiting proposals for a card
show in its side panel with **Review**.

An agent outside the window reads the canon through the `canon` tool and
proposes through `propose_canon`; its proposals land in the same review.
It can also bring a card its **pictures** — files on this machine, each with
a role, on the card or on one fact of it, such as an outfit — and its
**description for the generator**. They are items like the rest: a picture
is copied into the workspace only when you keep it, and a description kept
replaces the one in the box, its facts taken as they stand at that moment.
See [the MCP server](/kilna/reference/mcp/).

## Undo, history and the trash

Every change to the canon is in the [history](/kilna/guides/the-history/)
and undone one at a time: a fact added, reworded, moved, retired; a
relation drawn or changed; a picture's role. Deleting a card sends it to
the [trash](/kilna/guides/the-trash/) with its facts, relations and
pictures; restoring it brings them back. A relation to a card that is
itself in the trash waits there and comes back with it.
