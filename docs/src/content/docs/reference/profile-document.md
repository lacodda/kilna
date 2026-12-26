---
title: Profile document
description: Every field of a profile configuration, with its type, illustrated from the Music profile.
---

![The Profile section of a space's settings: the craft open, with the kinds of work it makes, its kinds of collection and its flags](/kilna/screens/settings.png)

A profile is a JSON document with a `key`, a `name`, a `description`, and a
`config` object holding everything that shapes the craft. This page documents
every field of `config`, using the built-in **Studio** profile
(`src-tauri/profiles/music.json`, key `music`) for examples. See
[Profiles](/kilna/concepts/profiles/) for the reasoning behind the shape.

## Where the vocabulary lives

Since v0.57 the vocabulary a work is judged and shipped by — `axes`,
`tiers`, `version_roles`, `release_kinds`, `statuses` — belongs to the
**kind** of work, not to the profile. A studio makes songs and the videos cut
to them, and a video judged on *hook* and *lyrics* is nonsense: each kind
names its own.

```jsonc
{
  "format": 4,
  "work_kinds": [
    { "key": "song",  "label": "Song",  "axes": [...], "tiers": [...], "version_roles": [...], "release_kinds": [...], "statuses": [...] },
    { "key": "video", "label": "Video", "axes": [...], "tiers": [...], "version_roles": [...], "release_kinds": [...], "statuses": [...] }
  ],
  "collection_kinds": [...],
  "work_meta_fields": [...],
  "marks": [...], "stages": [...], "prompts": [...], "rhythm": {...}
}
```

The lists a kind leaves out are empty for works of that kind: a kind with no
`axes` is scored empty, a kind with no `statuses` cannot hold a work and the
editor says so. What stays on the profile is what is genuinely about the
profile: collection kinds, meta fields, marks, stages, prompts, the rhythm, the
catalogue columns.

An agent outside the window reads the document a piece at a time and
proposes changes to pieces of it by path - `prompts/critique/method`,
`rhythm/hours` - which the person keeps as one edit of the profile (v0.187):
see [Changing the profile](/kilna/reference/mcp/#changing-the-profile).

**A flat document still reads.** A profile written the old way — the five
lists beside `work_kinds` — is taken as *every kind gets these*: each kind
that declares nothing of its own receives the flat lists, all of them, and
the document comes out in format 2. A kind that names even one list is taken
to have named its vocabulary on purpose and receives nothing from the flat
ones. The shipped Novel, Blog and Podcast profiles are written flat for that
reason; Studio writes `song` flat and gives `video`, `audio` and `short` their
own. A stored profile still in the old shape is rewritten once,
at the next start.

**A kind that arrives later arrives without its judgement.** When a kilna
update ships a new kind into a profile your workspace already has — the way
v0.57 shipped `video` and `short` into Studio — the kind arrives with its
statuses, roles and kinds of release, and *without* its axes and tiers. Your
axes are your own words; a stranger's would not appear silently beside them.
Works of the new kind are scored empty until you write its axes in the
profile editor. A fresh workspace gets the whole kind.

**What kilna ships later reaches your copy entry by entry** (since
v0.125). The lists kilna goes on shipping - the actions (`prompts`), a kind's
`statuses`, the `stages`, the `marks`, the `work_meta_fields`, the
`fields` of a kind of collection (v0.179), the
`note_kinds` and their `sections`, and the words of the `vibe` - are carried
by one rule at every start:

- an entry you never changed takes the newer version by itself;
- an entry you changed keeps your words, and a newer version waits beside it
  under **Settings → Profile → What kilna ships now**, with what differs, to
  be kept or taken - **Take the standard** is an edit like any other, and an
  undo brings yours back;
- an entry you deleted stays deleted - until you bring it back from the list
  of deleted shipped entries under **Settings → Profile** (or **Settings →
  Skills** for a skill), which puts it where it ships (v0.181);
- an entry shipped since arrives after the one it follows in the shipped list.

**What kilna ships now** names each field that differs in the window's
language - *Icon*, *Description*, *Message* - rather than by its key in the
document (v0.181).

A kind's statuses, a kind of note's sections and the vibe's words are lists
you write as a whole: one met for the first time without some of what ships
keeps them out. The actions, marks, fields and kinds of note gain what ships
since, as they always did.

What your copy was given of each entry - the fingerprint of the version last
written into it - is kept beside the document, not in it, so the document you
read, edit and pass on holds only your words. The first start of v0.125 meets
every entry once: one reading exactly as it ships is taken as untouched, and
one reading otherwise - your edit, or a wording older than this build knows -
is yours, with the current version offered beside it. Nothing of yours is
written over. The starter set of the style dictionary follows the same rule
([`style_set`](#style_set)). See
[ADR 0087](https://github.com/lacodda/kilna/blob/main/docs/adr/0087-what-ships-is-given-once-and-offered-after.md).

The sections below describe each list; every one of them sits under a kind.

## A document that stands on another

Since v1.40 a document may say `extends`, the key of a profile kilna ships, and
hold only what is its own:

```jsonc
{
  "key": "music",
  "name": "Rap",
  "extends": "music",
  "config": {
    "rhythm": { "every_days": 5 },
    "work_kinds": [
      {
        "key": "song",
        "axes": [
          { "key": "hook", "weight": 3 },
          { "key": "flow", "label": "Flow", "weight": 1.5, "scale": 10 },
          { "key": "production", "removed": true }
        ]
      }
    ]
  }
}
```

- A field said here is this document's; one left out is the base's; `null` takes
  it away.
- An entry of a list is found by its `key` and merged into the base's. One the
  base does not have stands after the entry written before it.
- `"removed": true` takes an entry of the base out.
- An entry of nothing but its key changes nothing and says where it stands: write
  the keys in an order of your own to have them in that order.
- A list of anything without keys is replaced whole.
- `axes`, `tiers`, `version_roles`, `release_kinds` and `statuses` are written
  under their kind. Beside `work_kinds`, where a document that holds everything
  itself may still have them, they are refused: which of the base's kinds they
  are for, nothing would say.

This is what **Export…** writes and what a type is kept as. A document without
`extends` holds everything itself, as before. A kilna older than v1.40 does not
read one that has it.

A type written to a file also has `styles`, the bricks of its
[dictionary](/kilna/guides/styles/), each with its `type`, `family`, `label`,
`description` and the rest of its words. Sample pictures are not in the file.
**Import…** in the profile's section reads the profile and leaves the styles;
**Import a type…** reads both.

## Top level

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stable identifier for the profile itself. |
| `name` | string | Display name — "Studio", "Novel". |
| `description` | string | One sentence shown when choosing a profile. |
| `config` | object | Everything below. |

## `work_kinds`, `release_kinds`, `collection_kinds`

Each is an array of **kind** entries — the vocabulary a work, a release, or a
collection can take:

```jsonc
{ "key": "song", "label": "Song" }
```

A **work kind** carries the five lists described on this page — its `axes`,
`tiers`, `version_roles`, `release_kinds` and `statuses` — beside its key
and label, and, for a kind whose works are made in scenes, the two lists of
[its storyboard](#shot_types-layers-scene_blocks-and-cover); `release_kinds` therefore sit inside the work kind whose works go
out that way. A door belongs to the work that goes through it: the clip cut to
a song is a `video` with doors of its own, its audio release an `audio` work,
its shorts `short` works. `collection_kinds` stay on the profile.

**A kind of collection may keep fields of its own** (v0.179), in `fields`:
the same entries as [`work_meta_fields`](#work_meta_fields), stored in the
collection's `meta` and edited on its page. The music channel's month pack has
three:

```jsonc
{
  "key": "month_pack",
  "label": "Month pack",
  "fields": [
    { "key": "month", "label": "Month", "type": "month" },
    { "key": "cross_checked", "label": "Held against the neighbours", "type": "boolean" },
    { "key": "arc", "label": "Arc of the month", "type": "multiline" }
  ]
}
```

The field of type `month` is the month the collection stands for, whatever its
key: **Plan a period** fills it, and a work of the collection with no day of
its own counts in that month. A kind has one at most; a kind with none is read
by the key `month`. What only a work means by a field - `kinds`, `own`,
`numbered_from`, `protected`, `register` - says nothing here.

**A kind may have no door at all.** Since v0.86 Studio's `song` lists no
`release_kinds`: a song is the thing - its text, its style, its score - and it
goes out as what is [made from it](/kilna/guides/made-from/). Its status is
read from those works' releases (see [Statuses](/kilna/guides/statuses/)), its
card has no Files tab and no release, its overview lists its publications, and its
comments are summed up from theirs. A release planned on a kind with no door is
refused with that reason.

A work kind may also say:

| Field | Type | Meaning |
| --- | --- | --- |
| `icon` | string, optional | The glyph a work of this kind stands under where it has no cover, in the row of [works it belongs with](/kilna/guides/made-from/#a-songs-publications): a name from [the list](#kind-glyphs). Absent is the glyph of the first place it goes out to, or else a page. Added in v1.0. |
| `cover` | boolean, optional | Its works go out under a cover built in the [constructor](/kilna/guides/the-cover/): a picture, a negative and a title written from what is chosen. The card draws a **Cover** tab. Absent is no cover. See [below](#shot_types-layers-scene_blocks-and-cover). |
| `frame` | boolean, optional | Its works play under one picture for their whole length - an audio release on a video platform - and so have a [frame](/kilna/guides/files-and-covers/#the-frame): a still, a loop of what moves in it, and a negative. The card draws a **Frame** tab. Absent is no frame. |
| `made_title` | string or map, optional | What a work of this kind is called when it is made from another: `{title}` is the title of what it is all made from - the song, even for a short cut from its clip - and `{n}` its number among the works of this kind made from it. Studio's are one string for every language: `"{title} (video)"`, `"{title} (audio)"`, `"{title} (short)"`. A template without `{n}` numbers only the second and later ones, inside a closing bracket when it ends with one: *Tide (short)*, *Tide (short 2)*. A title one of them already has is skipped. A map per language is still read, in the window's language. Absent means the source's title as it is. |
| `open_on` | string, optional | The tab a work of this kind opens on when the address names none - from the catalogue, the calendar, a search hit: `versions`, `score`, `scenes`, `cover`, `frame`, `files`, `links`, `notes`, `comments`, `assistant`, `history` or `overview`. Studio's song could open on `versions`, its short on `scenes`. kilna writes it when you choose in **Settings › The work card**. A tab the kind's works do not have, or a word this build does not know, opens the Overview; absent is the Overview. Added in v0.90.1 - before, one tab for every card was kept on the machine. |
| `tabs` | array, optional | The tabs of the card in an order of the kind's own, each `{ "key": "scenes" }`, with `"hidden": true` for one its works do without. The keys are those of `open_on`, with `trials`, `build` and `cuts`. The Overview is always there and always first. A tab not named stands after the one it follows by default, so one a later kilna adds finds its place; a word this build does not know is passed over. A hidden tab comes back on a work that holds something only it shows. Absent is the order kilna ships. Set in **Settings › Profile**. Added in v1.40. |
| `colour` | string, optional | The colour the kind's glyph stands on, `#RRGGBB`: on the card, among the works made from one another, on the dashboard. Absent is a plain ground. Added in v1.40. |
| `folder` | string, optional | Where a work of this kind keeps its files on disk, under the media folder this machine names for the workspace (**Settings › Files**): `songs/{origin.title}`. See [A work's folder on disk](#a-works-folder-on-disk). Absent is no folder. Added in v0.93. |
| `file` | string, optional | Which file in that folder a work of this kind is finished as - what a short is cut from, what a cutter made: `video/*.mp4`. See [A work's finished file](#a-works-finished-file). Absent is no rule: only a file chosen by hand. Added in v0.101. |
| `excerpt` | boolean, optional | A work of this kind is a piece of what it is made from - Studio's short - rather than the whole of it. An excerpt never opens a song: a teaser out before the track leaves the track the [premiere](#what-a-release-goes-out-as). Absent is a whole work. Added in v0.100.1. |
| `quiet` | object[], optional | What works of this kind are [not to be reminded of](/kilna/guides/planning-a-release/#not-being-reminded): items of the [checklist](#what-a-place-needs-before-it-goes-out), as `{"kind": "role", "key": "plot"}`, `{"kind": "score"}`, `{"kind": "cover"}`, `{"kind": "field", "key": "title"}` or `{"kind": "check", "key": "kilna-plugin-sound"}`. The requirement stands; nothing chases it. Absent is every reminder. Added in v0.268. |

The window's order of `work_kinds` is the order the **Make…** menu lists
them in.

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stable value stored on the row. Never shown directly. |
| `label` | string or object | What the screen displays. Renamable at any time. See [Labels in more than one language](#labels-in-more-than-one-language). |

### A work's folder on disk

`folder` names, under the media folder, the folder a work of the kind keeps
its files in - found by that name and looked at, never attached or owned (see
[Files and covers](/kilna/guides/files-and-covers/#the-works-folder-on-disk)).

- `{id}` reads the work's id and `{kind}` its kind's key: `{kind}s/{id}`,
  what the shipped profiles name since v0.120 - a folder a rename never
  moves.
- `{title}` reads the work's title, `{key}` the field of that key from
  `work_meta_fields` - or any field the work carries.
- `{origin.title}` and `{origin.key}` read the same off what the work is all
  made from - the song, for its clip and a short cut from the clip - and off
  the work itself when it is made from nothing.
- `{n}` reads the work's number among the works of its kind made from the
  same origin - the 2 of *Tide (short 2)*: `songs/{origin.title}/shorts/{n}`.
  A work made from nothing has none, and its folder says so.
- Several placeholders between `|` take the first that holds a value
  (v0.163): `songs/{source_id|title}` keeps a work imported with a source id
  under it, and one made in kilna under its title. When none holds one, the
  Files tab names them all.
- `{month}` reads the `YYYY-MM` the work goes out in - its first release,
  out or booked, else its planned day (v0.164). A work with neither has no
  month, and its folder waits for one.
- `/` (or `\`) separates the folders. A template is refused when it is a
  place on a disk (`C:/…`, `/…`), steps out with `.` or `..`, has an empty
  step, writes a character no folder may hold, or a placeholder that is none
  of the above.

A folder several works share - a channel's month, `Music/{month}/DC - {month}`
- names each work's files after it with `files_named` (v0.164), one step read
with the same placeholders: `Demo Channel – {title}`. A file is the work's
when it is called so, or so with more after it in brackets - `Demo Channel –
First Light (Folk x Broken Beat).mp3`; a file attached to the work takes
that name; the Files tab and the finished file look at nothing else.

A title or field is made safe for a folder's name: the characters
`< > : " / \ | ? *` are left out, spaces run together, trailing dots dropped.
A field the template reads and the work leaves empty - or a list, or a yes-or-no - names
no folder, and the Files tab says which.

The media folder itself is not in the profile: it is a place on one machine,
kept out of exports and of the profile you might share.

### A work's finished file

`file` names, inside the work's folder, the file the work is finished as (see
[Files and covers](/kilna/guides/files-and-covers/#the-finished-file)).

- `/` (or `\`) separates the steps; each step is matched against one name,
  whatever its case. `*` stands for any run of characters and `?` for one:
  `v*/video/*.mp4` finds `v1/video/v2.mp4` and never `v1/video/hd/scene.mp4`.
- The newest file the rule matches - by when it last changed - is the work's,
  unless one was chosen on the Files tab.
- A rule is refused when it is a place on a disk, steps out with `.` or `..`,
  has an empty step or writes a character no file may hold.

A workspace whose kind keeps its folder where the shipped profile does is
given the shipped rule when it opens; one whose folders are laid out its own
way is not, since the rule is a path inside a folder it did not name.

### Labels in more than one language

A label is either a plain string or a map from locale to string:

```jsonc
{ "key": "scored", "label": "Scored" }
{ "key": "scored", "label": { "en": "Scored", "ru": "Оценено" } }
```

Both shapes are read wherever a label is read — `label`, `description` and
`hint`, at every depth of the document, including an axis's `rubric` marks and
a release kind's `fields`. The window shows the entry for the language it is
in; it falls back to `en`, and then to whatever the map does hold, so a profile
carrying only one language still shows a word rather than a blank.

The profiles that ship with kilna - all five - carry English and Russian,
because a window set to Russian reading *Scored · Song* was the interface
translated around a hole in its own vocabulary. A label **you** write stays
exactly as you write it: a plain string is never rewritten into a map on your
behalf. Renaming a word in Settings rewrites it in the language the window
speaks: a word kept in two languages keeps the other one, and a word that is
one string stays one string.

A space made before a word spoke two languages holds it as the plain English
string it shipped as. At start, a stored word that still reads exactly as the
shipped one does in English takes the shipped pair (v0.112); a word you
changed, in any language, differs from it and is left as you wrote it.

`template` and `method` are deliberately **not** translated. They are
instructions to a model rather than words on a screen, and translating one
changes what the assistant does rather than what the window says.

Studio's `work_kinds` are `song`, `video`, `audio` and `short` (the
instrumental of earlier versions is now a `variant` of an audio release); its
`collection_kinds` are `album`, `single` and `cycle` — a **collection** groups
works one level deep, without nesting.

A **release kind** - a door a work goes out through - carries more than a
key and a label:

```jsonc
{
  "key": "streaming",
  "label": "Streaming",
  "requires": [],
  "icon": "disc",
  "cover_format": "1:1",
  "requires_cover": true,
  "links": ["open.spotify.com", "music.apple.com", "music.youtube.com"]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `requires` | string[], optional | Version roles a release of this kind cannot ship without. Drives the [ready marks](/kilna/guides/planning-a-release/#ready-marks) and the not-ready warning. |
| `icon` | string | Glyph the [calendar](/kilna/guides/planning-a-release/) draws this kind with, from the list below. |
| `axis_weights` | object, optional | Axis weights that apply when a work is judged *for this kind* of release, keyed by axis key: `{ "hook": 4.0, "visual": 3.0 }`. An axis not named keeps the weight the axis itself declares. Absent means the axes' own weights — one tier for every kind. |
| `cover_format` | string, optional | The shape of the picture a release of this kind goes out with, width to height: `"16:9"` for a video platform's preview, `"9:16"` for a vertical short, `"1:1"` for a streaming cover. The place decides the shape, so a work that goes out in two places needs two covers; the **Cover** tab lists the shapes of a work's releases. Refused at save when it is not two whole numbers with a colon. |
| `cover_title` | object, optional | How the title of this place's cover is set (v0.255): `band` (`top`, `middle`, `bottom`, or `frame` - where the frame puts it), `cut` (what the place cuts off or covers, in percent: `{ "top": 15, "bottom": 20, "left": 0, "right": 0 }`), `lines` (the most lines a long title breaks into, 1 to 6), `smallest` (the smallest letters, in percent of the height, 1 to 20) and `align` (`left`, `centre`, `right`), each optional. Said in every cover prompt of the door's shape and drawn on its scheme; doors of one shape share one cover and its strictest rules, and two of them that set `band` or `align` two ways are refused. Unsaid, a tall cover's title stands in the middle band. An empty `{}` is rules taken off: an update does not bring the shipped ones back. See [the cover](/kilna/guides/the-cover/#where-it-goes-out-sets-the-title). |
| `requires_cover` | boolean, optional | A release of this kind cannot go out until a cover is chosen for its work - one of the [checklist](#what-a-place-needs-before-it-goes-out)'s items. Not read off `cover_format`: a shape says what a picture would be, not that the place refuses to go without one. `false` is kept as written, so a requirement you took off a shipped door stays off. |
| `links` | string[], optional | What an address of this place looks like, so a link pasted when a release is [marked released](/kilna/guides/planning-a-release/#marking-released) names the door it went out through: a host, and the start of a path where the host alone is shared - `youtube.com/shorts/`, `youtu.be`, `open.spotify.com`. A host matches itself and its subdomains (`youtube.com` holds `m.youtube.com`, never `notyoutube.com`). Refused at save with a scheme, a query or a host without a dot. Doors at one host share their links: a short handed back as `youtu.be/…` fits a door known by `youtube.com/shorts/` when another door of the profile is known by both hosts. |
| `takes` | `video` or `audio`, optional | What the place is handed when a release is [put out by hand](/kilna/guides/planning-a-release/#putting-out-by-hand): the video, or the track - a streaming service takes the sound of a release whose finished file is a video. Absent is what the kind's [`file`](#a-works-finished-file) rule names; a kind with no rule hands over no file. Added in v0.180. |
| `publisher` | string, optional | The [plugin](/kilna/guides/writing-a-plugin/#putting-releases-out) a release of this kind goes out through: its executable, such as `kilna-plugin-youtube`. The release then has a button that puts it out on the plugin's platform and keeps the link it comes back with. Absent is a place put out by hand. Chosen in Settings - Profile, under "Goes out through". Added in v0.224. |
| `checked_by` | string[], optional | The [plugins](/kilna/guides/writing-a-plugin/#checking-a-work) a release of this kind waits for the word of, by their executables: `["kilna-plugin-sound"]`. Each is one of the [checklist](#what-a-place-needs-before-it-goes-out)'s items. Ticked in Settings - Profile, under "Checks". Added in v1.40. |

A premiere lives or dies on its dynamics — the room is watching it live;
the same video as an ordinary upload is carried by its fit to the track.
`axis_weights` lets one score answer both questions: the tier a work earns
*as a premiere* can differ from the tier it earns *as an upload*, from the
same axis values. Every key must name an axis in `axes`, and every weight
must be zero or above. The verdict per kind is computed by the same rule as
the plain total (see
[Scoring](/kilna/concepts/scoring/)) and shown on the score panel, under the
total, once at least one kind names weights of its own — see
[What each release makes of it](/kilna/guides/scoring-a-work/#what-each-release-makes-of-it).
A profile where no kind reweighs anything shows nothing there: every row would
carry the number the total already gives.

Every key in `requires` must name a role in `version_roles`. An empty or
absent list asks for no version. The two differ at the next start: a stored
copy that leaves the key out gains the shipped requirements, and a list you
narrowed yourself, down to an empty one, is left alone.

### What a place needs before it goes out

Every release kind has a checklist (v0.97): what a release through it cannot
go out without. Each item is kept on what it asks for, so taking a field out
of the profile takes its requirement with it:

| Item | Where it is said | Met when |
| --- | --- | --- |
| A version of a role | the door's `requires` | the work has a version of that role |
| A score | the kind names `axes` | a score speaks for the work - a kind nobody judges asks for none |
| A cover | the door's `requires_cover` | a cover is chosen for the work (a candidate is not one) |
| A field written | the field's `required` | the field holds words: blanks, a list of commas or the field's own `suffix` alone are not words |
| A plugin's word | the door's `checked_by` | the plugin has looked at the work and none of its lines is `bad` (v1.40) |

The calendar's chips, the queue, the catalogue, the dashboard and the
release's own block read one list in that order, so the first gap one screen
shows is the first every screen shows - see
[ready marks](/kilna/guides/planning-a-release/#ready-marks). The checklist
is ticked in **Settings → Profile**, under each kind's release kinds; the
score is not a box there, since it follows the kind's axes.

Studio asks a clip and an audio upload for a cover, a title and a
description, a streaming release for a cover and a title, and a short for a
title - YouTube takes a frame of a short when nobody gives it a picture. A
workspace made before v0.97 gains these at the next start, for the doors and
fields it still shares by key; a requirement you took off is written `false`
and stays off.

### Kind glyphs

kilna does not know what kinds of release your craft ships, so the profile also
says what each one looks like. `icon` names a glyph from this list:

`audio-lines` · `book` · `book-open` · `disc` · `file-text` · `film` · `flask` ·
`globe` · `image` · `mail` · `mic` · `music` · `newspaper` · `radio` · `rss` ·
`send` · `share-2` · `smartphone` · `users` · `video`

A kind with no `icon`, or one naming a glyph outside the list, is drawn with a
neutral calendar mark. Nothing breaks and nothing warns: the label is still
there in the chip's tooltip and in the filter above the grid. A workspace
written before the field gains the shipped glyphs at the next start, for the
kinds it still shares by key; a kind you added yourself keeps whatever you gave
it.

### What a release goes out as

A release kind may name the fields a release of it ships with — the title it
goes out under, the text beneath it, the words it is found by:

```json
{
  "key": "youtube",
  "label": "YouTube",
  "requires": ["plot"],
  "icon": "film",
  "fields": [
    { "key": "title", "label": "Title", "type": "line", "template": "{title}", "limit": 205 },
    { "key": "description", "label": "Description", "type": "text", "template": "{role:plot}" },
    { "key": "tags", "label": "Tags", "type": "tags", "hint": "Comma separated." },
    { "key": "pinned", "label": "Pinned comment", "type": "text" }
  ]
}
```

| Key | What it is |
| --- | --- |
| `key` | What the value is stored under, in the release's `meta`. Renaming the label never loses what was written; renaming the key does. |
| `label` | The word above the box. |
| `type` | `line` (a title), `text` (paragraphs), `tags` (a list, kept as text with commas between) or, since v0.251, `playlists` - the [playlists](/kilna/guides/playlists/) of the space the release is in, ticked rather than typed. A door has one field of them at most, and neither `template` nor `limit` means anything on it. Absent is `line`. |
| `template` | What the field is filled with when generated, in the placeholder language [below](#template-placeholders). Absent means the field is only ever typed by hand. |
| `hint` | A line under the box saying what goes in it. |
| `limit` | How many characters the destination accepts. Counted beside the box, never enforced — kilna is not the authority on what a platform takes this month. |
| `required` | `true`: a release cannot go out with this field empty - one of the door's [checklist](#what-a-place-needs-before-it-goes-out) items. `false` is kept as written, so a field you made optional stays optional when a shipped requirement is carried forward. Absent is optional. |
| `suffix` | A tail the value always ends with, whoever writes the rest - `" (audio)"` on an audio's YouTube title, say. Studio ships none since v0.128: a tail is a channel's own convention. The release keeps it at every write - typed, generated, proposed, replayed - and takes it off when the release moves to a place that keeps none. An empty value stays empty; within `limit`, the tail is what stays. |
| `premiere` | The tail instead of `suffix`, one string or a map per language, when the release opens its song - the first of what was made from it to go out, or booked for the earliest day. `{year}` reads the year it goes out - `" (Song premiere {year})"`, in Russian `" (Премьера песни {year})"`, for instance; the word is taken in the language of the title it ends - a title in Cyrillic letters takes the Russian one. Kept as `suffix` is, and settled again whenever the release or one of its siblings is booked, moved, made, marked out or taken back; a release that went out keeps the tail it went out under. Added in v0.100.1. |

A kind with no `fields` says nothing about itself, and its releases show no
boxes. That is the state of every profile written before the field existed; a
workspace made before it gains the shipped lists for the release kinds it
still shares by key, and a kind you have already given fields of your own is
left alone.

A field's template is checked against **one** work kind — the kind that owns
the release kind — which makes the check sharper than an action's:
`{role:plot}` in a song's audio release is refused at save even though the
video kind has a plot. `{scene}` is refused outright: it is one row of a
storyboard, filled from the row an action was started on, and a release is
about the whole work. Use `{scenes}` for the board.

## `version_roles`

The independent bodies a work carries, same `{ key, label }` shape plus how
each one reads (`body`, see below). Music defines `lyrics` and `style`; Novel
defines `text`, `outline` and `notes`. A work can hold one current version per
role, plus every prior revision of each.

## `statuses`

The states a work moves through, in order. Music: `draft`, `scored`,
`scheduled`, `released`, `shelved`.

```jsonc
{
  "key": "published",
  "label": "Published",
  "derive": "released"
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored on the work. |
| `label` | string | Display name; free to rename. |
| `derive` | string, optional | What this status means to the automation. Defaults to `manual`. |
| `colour` | string, optional | The badge's emphasis on the card and down the catalogue — `plain`, `accent`, `good`, `warn`, `bad` or `info`, the same roles a mark takes. Absent draws the badge in outline; the word is always there. Studio ships *Scored* accent, *Scheduled* warn, *Released* good, *Shelved* plain, and a status without a colour gains the shipped one at the next start. |

`derive` is how the automation knows which of *your* words means "it went
out", without the app dictating the words. One status per meaning:

| `derive` | Set when |
| --- | --- |
| `released` | A release of this work has gone out. |
| `scheduled` | A release holds a slot in the calendar. |
| `scored` | The work has been judged at least once. |
| `draft` | Nothing has happened to it yet. |
| `manual` | Never set automatically — a decision only a person makes, like `shelved`. |

See [Statuses](/kilna/guides/statuses/) for how this plays out.

## `axes`

What a work is judged on when scored:

```jsonc
{
  "key": "hook",
  "label": "Hook",
  "weight": 2.0,
  "scale": 10.0,
  "description": "Does the chorus stay with you after one listen?"
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored in every score snapshot's `axes` object. Never renamed once scores exist against it — see [Scoring](/kilna/concepts/scoring/). |
| `label` | string | Display name. Free to rename; old scores stay readable under it. |
| `weight` | number | Relative importance when axes combine into a total. Zero or above. |
| `scale` | number | Highest value the axis accepts; values are normalized against it before weighting. Above zero. |
| `description` | string, optional | Guidance shown next to the axis when scoring. |
| `kind` | `"scale"` \| `"flag"` \| `"choice"`, optional | What kind of answer the axis takes. Defaults to `scale`. |
| `options` | array, optional | The answers a `choice` axis offers. Required for a choice, refused on any other kind. |
| `rubric` | array, optional | What the landmark marks on this axis mean. Absent means the axis says nothing about its marks. |

### Rubrics

An axis's `description` asks the question; a rubric answers what the marks mean:

```jsonc
{
  "key": "hook",
  "label": "Hook",
  "weight": 2.0,
  "scale": 10.0,
  "description": "Does the chorus stay with you after one listen?",
  "rubric": [
    { "at": 2, "label": "you could not hum it back straight after" },
    { "at": 5, "label": "the chorus lands, but you have heard it land before" },
    { "at": 8, "label": "you catch yourself singing it hours later" }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `at` | number | A mark on this axis's own scale, from 0 to `scale`. Not on the 0–100 total. |
| `label` | string | What that mark means, in your craft's words. |

Name only the landmarks — three or so on a scale of ten. A mark with nothing of
its own reads the nearest named mark **below** it, so scoring a 6 against the
rubric above shows the sentence written for 5. Below the lowest landmark
nothing is shown.

The point is that "is this a seven" stops being a feeling and becomes a
question with an answer: the craft says what a seven is once, and every scoring
after that is measured against the same sentence. Two landmarks naming the same
mark, or a mark outside `0`–`scale`, is refused when the profile is saved.

### Axis kinds

A **scale** takes a number up to `scale` — the axis every profile had until
v0.50. A **flag** takes yes or no: "has a chorus", "explicit". Yes is worth the
whole scale and no is worth nothing, so a flag with weight 1 and scale 10
counts exactly like a scale axis scored 10 or 0. A **choice** takes one option
from a short list, each worth a value on the scale:

```jsonc
{
  "key": "length",
  "label": "Length",
  "weight": 1.0,
  "scale": 10.0,
  "kind": "choice",
  "options": [
    { "key": "short", "label": "Too short", "value": 4.0 },
    { "key": "right", "label": "About right", "value": 10.0 },
    { "key": "long", "label": "Runs long", "value": 6.0 }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored in the score snapshot. Never renamed once scores hold it. |
| `label` | string | What the option is called when scoring. |
| `value` | number | What the answer is worth, from 0 to the axis's `scale`. |

All three kinds land in the same 0–100 total, and a snapshot never records
which kind an axis was: a number reads on any kind, a boolean on a flag, an
option key on a choice. So an axis can become a flag or a choice after scores
exist against it, and the old numbers still count. An option key the profile
no longer offers is skipped like a missing axis rather than counted as zero.

The scoring interface for flags and choices arrives with the versions that
build on the model package; the profile document accepts them now.

## `tiers`

Score bands, evaluated highest-`min`-first:

```jsonc
{ "key": "clip", "label": "Strong", "min": 78.0 }
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored on a score snapshot as its computed tier. Never rename one: the snapshots under it would be orphaned, which is why Studio's song tiers were reworded in v0.74.2 and kept their keys. |
| `label` | string | Display name. |
| `min` | number | Minimum total (0–100) required to reach this tier. |

A song's tiers in Studio run `hold` (0), `audio` (55), `picture` (68),
`clip` (78) — a total of 80 lands in `clip`, the highest threshold it clears.
A video's run `shelve`, `rework`, `post`, `lead`: a kind's tiers are its own.

## `work_meta_fields`

Craft-specific fields stored in a work's `meta` JSON rather than as database
columns — columns per craft would produce a table that's mostly `NULL` for
any given work:

```jsonc
{ "key": "bpm", "label": "BPM", "type": "number" }
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Key inside `work.meta`. |
| `label` | string | Display name for the field's input. |
| `type` | `"text"` \| `"multiline"` \| `"number"` \| `"date"` \| `"month"` \| `"boolean"` \| `"choice"` \| `"list"` \| `"arc"` \| `"rules"` | Validated in application code — SQLite doesn't type-check inside the JSON. `month` (v0.179) is `YYYY-MM`. `arc` (v0.146) is a list of `{section, emotion, intensity}`, intensity 1 to 10: an emotional arc, drawn as rows and a curve. `rules` (v1.40) is the name of an entry of the style dictionary that says how a text is built: the form of a poem, the format of a letter. |
| `kinds` | string[], optional | The work kinds that have the field. Absent or empty is every kind. |
| `options` | kind entries, for `choice` | The answers a choice offers, `{ "key", "label" }`, stored by key. Required for a choice and refused on any other type. |
| `of` | string, for `rules` | The type of the dictionary the field names an entry of: a key of [`style_types`](#style_types) whose `form` is `rules`. Required for `rules` and refused on any other type. |
| `default` | value, optional | What a new work of a kind that has the field starts with: an option's key for a choice. |
| `own` | boolean, optional | A fact of the work's own media, never taken from the work it is made from: Studio's `duration` - a short is not as long as the clip it is cut from. Absent is `false`. |
| `register` | string, optional | The part of the [register](/kilna/guides/the-register/#titles-pictures-and-sound) that reads the field (v0.151): `title`, `visual_motif` or `sound_combo`. The music channel marks `cover_idea` and `angle` as pictures and `sound_design` as sound; Studio marks `instruments` as sound. Only on `text`, `multiline` and `list`; any other scope is refused. Since v0.179 it is set in the profile's fields editor. Absent: the register does not read it. |
| `compared` | boolean, optional | Releases are compared by what the field says: the dashboard's [What worked](/kilna/guides/planning-a-release/#what-worked) names its values whose releases were watched more than usual. For a `text` (several values between commas), a `choice`, a `list` or `rules`. `false` is kept as written, so a comparison you took off a shipped field stays off. Added in v0.180. |
| `protected` | boolean, optional | The author's key (v0.146): what the field holds goes with every action on the work, which keeps it as it is unless the author asks. Studio's `anchors` is protected, for songs and experiments. |
| `numbered_from` | string, optional | The first code of a field works are numbered by, as an example of them all - see [Numbered fields](#numbered-fields). Only on `text`, and not beside a `default`. |

On a work's **Overview** each type is edited in its own way: a `text` or a
`number` in place, as a word you click into, and a `month` the same way,
taking `2026-11` or `11.2026` and nothing that is no month; a `multiline` as a
paragraph; a
`date` with a calendar that can also clear it; a `boolean` as a switch beside
its name; and a `choice` as a list of its answers, with *Not set* first to
take the answer back. A `rules` field offers the entries of its type, each with
a line of what it comes to, and takes any other words too. None of them is
required.

What a `rules` entry asks for goes to the assistant with every action on the
work, and stands under the fields as it is sent (ADR 0215). The value is the
entry's name, matched to it in any language it ships in; an entry renamed in the
dictionary is renamed in the works that name it. A word the dictionary does not
have goes as the word alone.

Studio's `variant` is a choice for `audio` alone - the original, the
instrumental, a slowed or a sped-up version, a remix - starting at the
original:

```jsonc
{
  "key": "variant", "label": { "en": "Variant", "ru": "Вариант" }, "type": "choice",
  "kinds": ["audio"], "default": "original",
  "options": [
    { "key": "original", "label": { "en": "Original", "ru": "Оригинал" } },
    { "key": "instrumental", "label": { "en": "Instrumental", "ru": "Инструментал" } }
  ]
}
```

A work made from another takes the source's fields its own kind has - except
the ones marked `own` - and the defaults of the rest.

`multiline` is for a field that runs to paragraphs — a premise, a note on where
a piece came from. It gets a text area spanning the panel rather than a
single-line box, and it is left out of the card header: the header is the line
you glance at, and a paragraph printed there pushes the work off screen.

`list` (v0.112) is several short texts, each an entry of its own, stored as a
JSON array of strings in the order they were given - the anchors of a Studio
experiment, the guests of an episode. It is written on the Overview an entry
to a line, beside the paragraphs, and left out of the card header like them.
A text a work held before its field became a list is read as its lines, so
retyping a `multiline` field as a `list` rewrites nothing.

### Numbered fields

A `text` field with `numbered_from` is a code kilna gives each new work of a
kind that has it - a catalogue number, the name of the work's folder on disk:

```jsonc
{ "key": "code", "label": "Code", "type": "text", "kinds": ["song"], "numbered_from": "CAT-001" }
```

The example says the letters before the number (`CAT-`), how many digits it
is written with (three) and where counting starts (1). A new song is given
the next code after the greatest of that shape the workspace holds -
`CAT-008` after `CAT-007`, past a gap rather than into it, and `CAT-1000`
once three digits run out. The works in the trash count too, so a work put
back never finds its code handed to another.

- A code is given when the work is made and stays: deleting the work before
  it does not move it. It is the work's to change by hand, like any field.
- A work made with a code - carried by an import, proposed by an agent -
  keeps it, and counting goes on past it.
- The works made before the field was numbered have none. The field offers
  **Next code** on the overview, and the catalogue's bar **Fill "Code"** for
  the ticked works: those without one are given codes in the order they were
  made, in one step the undo takes back.
- Two devices that make a work offline may give the same code; kilna does not
  yet notice.

A folder template can then name the work's folder by it -
`"folder": "songs/{code}"` - and a clip made from the song can look into it
with `{origin.code}` ([A work's folder on disk](#a-works-folder-on-disk)).

## `note_kinds`

The kinds a note can take, each a `key` and a `label`. A scene points at
notes of these kinds, which is what lets a board answer "every scene with
her in it" (see [Scenes](/kilna/guides/scenes/#who-is-in-it-where-it-happens)).

An optional key added in 0.65 — a document without it is the same
document, and a note still takes any kind you write. A profile naming no
kinds of note lets a scene point at any note at all; once it names some, a
scene may only point at those. A workspace made before them gains the
craft's kinds on the next launch, and one you renamed or added stays
yours, the way every vocabulary does.

Two flags, both optional, say what is different about a kind (v0.85,
[ADR 0045](https://github.com/lacodda/kilna/blob/main/docs/adr/0045-material-is-spent-not-moved.md)):

| Field | Type | Meaning |
| --- | --- | --- |
| `material` | boolean, optional | Notes of the kind are what works are made from, and are spent by them - a phrase. Such a note says where it stands: fresh, used, parked or dropped. *Attach to a work* keeps it for the work without spending it, and *Make it a work* leaves the note attached to the new work, marking a phrase used. |
| `line` | boolean, optional | A note of the kind is one line. The Notes screen keeps the kind as rows with shelves, a row each, on its own chip (there is no *All* chip). |

Every shipped profile names `phrase` (material, one line), `note` and
`source`, the library. `idea` is no longer shipped, and an upgrade
takes it out of an older stored copy - its notes were already turned into
notes tagged `idea`. A kind with sections — a card of the canon — can be neither; saving
says so.

### The library

One kind may be the **library** (v0.100,
[ADR 0066](https://github.com/lacodda/kilna/blob/main/docs/adr/0066-a-work-of-culture-is-one-entry-of-the-library.md)):
the works of culture the [boards](#boards) of a conception link to, each kept
once for the whole workspace. An entry's title is the note's title, its
author the note's attribution, its other titles - the original, a
translation - its aliases; it is in one of the kind's `media` and says when
it was made.

```jsonc
{
  "key": "source",
  "label": { "en": "Library", "ru": "Библиотека" },
  "icon": "library",
  "library": true,
  "media": [
    { "key": "literature", "label": { "en": "Literature", "ru": "Литература" } },
    { "key": "film", "label": { "en": "Film", "ru": "Кино" } },
    { "key": "music", "label": { "en": "Music", "ru": "Музыка" }, "quoted": false }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `library` | boolean, optional | The kind is the library. One kind of a profile at most, and neither a card of the canon, material nor a line. |
| `document` | boolean, optional | A note of this kind is a long document, read with its headings as an outline. Every shipped profile has a `document` kind since v0.145. |
| `media` | list, optional | What an entry can be in, each a `key` and a `label`, in the order the board's **By kind** reads them. Only on the library. `quoted: false` marks a medium whose works are never quoted to a writer - a song's lyrics: the card names the song and says why, and its quotes never reach the order. |

Shipped, the media are literature, film, painting, music (not quoted),
scripture, myth, history and place. A workspace made before v0.100 gains the
library; Blog's `source`, a plain kind until then, becomes it and keeps its
word.

### Cards of the canon

A kind that names `sections` is a kind of **card**: its notes leave the
Notes screen for the [Canon](/kilna/guides/the-canon/), and what a card
knows is written as facts filed under those sections. A kind without
sections is a plain note. Studio ships a channel, characters, locations,
objects, groups, events, themes and lore as cards, and `note` as a plain
note; Novel ships characters, locations, objects, groups, events, themes
and lore; Podcast ships guests and segments; Blog ships only plain kinds.

```jsonc
{
  "key": "character",
  "label": "Character",
  "icon": "user",
  "describe_from": ["looks"],
  "sections": [
    { "key": "identity", "label": "Identity", "lenses": ["cover", "public"] },
    { "key": "looks", "label": "Looks", "hint": "What a picture needs.", "lenses": ["cover"] },
    { "key": "bio", "label": "Biography" },
    { "key": "circle", "label": "Around", "shape": "relations" },
    { "key": "where", "label": "Where it appears", "shape": "appearances" }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `icon` | string, optional | The glyph the kind is drawn with in the card list: `radio`, `user`, `map-pin`, `box`, `users`, `calendar`, `sparkle`, `book`, `list`, `note`, `lightbulb`, `quote`, `library`, since v0.141 `globe`, `newspaper`, `mic`, `hash`, `briefcase`, and since v0.147 `target` and `clipboard-list`. Anything else draws a plain note. |
| `pictureless` | boolean, optional | A card of this kind is never drawn (v0.147): not offered as a cover's hero, and no description for a picture is written of it. Studio's `competitor`. |
| `character` | boolean, optional | A card of this kind is somebody (v1.20): it is on the [Characters](/kilna/guides/characters/) screen and has a part, a kind and groups there. Studio's and a novel's `character`, a blog's `persona` and a podcast's `guest`. A craft with no such kind has no Characters screen. |
| `sections` | list, optional | What a card of this kind knows, in the order the card reads. Empty or absent: a plain note. |
| `root` | boolean, optional | One card of this kind per workspace — the passport, the root of the world. Studio's `channel` (worded *Project / Brand* since v0.141), a novel's `world`, a blog's `publication` and a podcast's `show` are roots. A new space is made with its passport, named after it. A second card of a root kind is refused, and a profile with two root kinds is refused when it is saved. |
| `off` | boolean, optional | Turned off in the profile editor: the kind is not offered for a new card, and no passport is made of it with a space. Cards of it already made stay. Added in v0.141. |
| `describe_from` | list of strings, optional | The sections the card's description for a picture generator is written from — a person's looks, not their biography. When a settled public fact in one of them changes, the description says it is stale. Absent: the description is written by hand and never goes stale. Each key must be a section of the kind. |

A section:

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Identifies the section. A fact is filed under it, so renaming a key leaves its facts under a section the card no longer names; they still read, at the end of the card, under *Other*. |
| `label` | string | The section's name on the card. |
| `hint` | string, optional | A line under the name: what goes here, and what reads it. |
| `shape` | string, optional | What an entry of the section is (below). Statements when absent. |
| `lenses` | list, optional | The outward tasks that read this section: `cover` (a picture — a cover, a frame) and `public` (what is said in public — a release's text, a reply). The work itself reads every section, so `work` need not be named. A section naming none is read by the work alone. |
| `kinds` | list of strings, optional | For a section of relations: the kinds of card it gathers — Studio's character keeps the events she was part of apart from the people around her. Empty gathers every relation no other section of the card claims. |
| `advanced` | boolean, optional | A section an automation reads rather than a person - the templates a release's text is written from. The passport folds such sections under one group. Studio marks its channel's `template`, `moves`, `assemblies`, `pinned_forms`, `captions` and `details`. Added in v0.141. |
| `off` | boolean, optional | Turned off in the profile editor: the section is not offered when one is added to a card. One that holds facts still shows them. Added in v0.141. |
| `slots` | list, optional | For a section of named values: the names it offers when an entry is written (v0.147) - a place's angles `wide`, `medium`, `detail`. Offered, not required. |
| `binds` | string, optional | For a bank: the work field whose value names one of its items - the music channel's `tradition`. When a release of a work goes out, the items its field names are marked used by it on that day, in the same undo as the mark. Since v0.179 the field offers the bank's items where it is written. Absent: items are marked by hand. Added in v0.151. |
| `draw` | number, optional | How many of the section's entries a prompt is handed, drawn at random each time one is written: a pool a text is built from reaches every text as a different handful, because a model handed the whole pool reaches for the same few every time. The prompt heads the section *Moves (8 of 144, drawn at random for this text)*; the card always shows every entry and says how many a prompt reads. Only a section of statements (`facts`, `slots`, `bans`) is drawn from, and `0` is refused. Studio's channel draws 8 of its `moves`, 3 of its `assemblies` and 4 of its `pinned_forms`. Absent hands over every entry. Added in v0.100.2. |

The shapes:

| Shape | An entry is |
| --- | --- |
| `facts` | A statement. The default. |
| `slots` | A named value: a caption's slot and its words, a template's parts. |
| `details` | A signature detail: its name, a template in English for a generator (`[[card:id]]` brings in a card's description), the pictures it belongs in — `cover`, `frame`, `scene` — and whether it is on by default. The [cover constructor](/kilna/guides/the-cover/) shows each as a switch. |
| `palette` | A colour with its name. |
| `marks` | A variant of a mark: its code, what it means, a description for a generator, and its files. |
| `branding` | A kit of the channel's dressing (v0.147): `kind` (`avatar`, `banner` or `watermark`), its name as the words, `prompt` and `negative` in English, `about`, `archived` for the look before a rebranding, and `active`, the id of the picture in use among the kit's own. Never read into a text written beside a work. |
| `quotas` | A rule the works are checked against (v0.151): its name as the words, and `field`, `metric` (`char_len`, `word_count`, `count_per_value`, `unique_count`, `match_count`, `share`, `forbidden_terms`), `op` (`between`, `min`, `max`, `eq`; `not_contains` for forbidden words), `value`, `pattern` (a regular expression, for `match_count` and `share`), `filter` (`{field, equals, not?}`), `scope` (`item`, `collection_period`, `global`), `severity` (`warn`, `error`) and `active`. The numbers are the space's own. See [The canon](/kilna/guides/the-canon/#quotas-and-banks). |
| `bank` | An item of a pool used in turn (v0.151): its name as the words, and `group`, `attributes`, `cooldown_months`, `last_used_at`, `used_in` (`{work_id, title, date}`), `locked` and `note`. A prompt is handed the items free today. |
| `styles` | A house style: a brick of the [style dictionary](/kilna/guides/styles/). |
| `bans` | A statement of what must not appear. Read through the `cover` lens into the negative of a picture (a cover, a frame, a scene), through the `public` lens by what is said in public. Studio keeps the two apart: `bans` for texts, `picture_bans` for pictures, on the channel and on a character. |
| `playlists` | The [playlists](/kilna/guides/playlists/) of the space, read from their own screen (v0.251); an entry is a rule for all of them. |
| `relations` | Holds no facts: the card's relations to other cards, drawn on the card. |
| `appearances` | Holds no facts: where the card appears, counted from the works it is the hero of, the scenes that point at it, the texts that name it, the covers that picture it and the works its facts cite. |

A fact is read by a lens when **one rule** says so: the work reads every
fact that is not retired; a cover and a public text read only a fact that is
settled (`canon`), `public`, on a card that is public itself, in a section
naming that lens. The Canon screen dims what a lens does not see, the MCP
tool answers through it, and every prompt reads through it.

Saving a profile checks the canon it names: kinds and sections are unique
by key, a section's shape and lenses are known words, `describe_from` names
sections of the kind, a section of relations names kinds of card the
profile has, and only one kind is the root. A workspace made before 0.84
gains the craft's sections, root and glyphs on the next launch; a kind whose
sections you already changed keeps yours.

## `relation_kinds`

The kinds a relation between two cards can take, each a `key` and a
`label` — Studio's `family`, `partner`, `friend`, `neighbour`, `colleague`,
`pet`, `member`, `place`, `owner`, `event` and `other`. A relation is drawn
once per pair, with a kind from this list, a word for each side
("neighbour" one way, "neighbour and first listener" the other) and a layer
of its own. A kind the profile does not have is refused, and a profile with
two relation kinds under one key is refused when it is saved. A profile
naming none has not decided, and any word goes — the leniency a kind of
note has.

`variant_of` (v0.147, Studio and Novel) is read, not only drawn: a card
related to another by it, from the variant to the base, is read with the
base's facts after its own, and its description for a generator is written
from both. A space made before gains the kind at the next start, as it
gains every kind of relation shipped since.

`duration` is a **number of seconds**, and the Scenes tab divides it between
the scenes of a board (see [Scenes](/kilna/guides/scenes/#timing-the-board)).
It shipped as `text` holding `3:45` until 0.65; the migration retyped it and
converted what was already written. A workspace that had retyped the field
itself keeps its own version, the way every renamed field does — the board
still reads `3:45` there, but the Overview box will not hold you to a number.

Music defines the reference numbers (`bpm`, `key`, `duration`, `language`) plus
what a song is about: `tagline`, `direction`, `mood`, `tempo`, `vocal`,
`perspective`, `instruments` and a `multiline` `premise`. Podcast additionally
uses `date` (`recorded_on`) and `boolean` (`explicit`), so every type is in
active use across the built-ins.

A field added to a built-in profile after your workspace was created arrives on
the next launch, appended after your own. Fields are matched by `key`: one you
renamed or retyped keeps your version, and one you deleted comes back.

## `version_roles`

The independent bodies a work carries:

```jsonc
{ "key": "review", "label": "Review", "comments_on": "lyrics", "body": "markdown" }
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored on each version. |
| `label` | string | What the lane is called. |
| `comments_on` | string, optional | The role this one discusses. |
| `body` | `plain` or `markdown`, optional | How a body in this role is read. Defaults to `plain`. |
| `counts_as_version` | boolean, optional | Whether a body in this role is a time the work was written. Defaults to "yes, unless it comments on something". |
| `sung` | boolean, optional | Whether a body in this role is sung: its words are checked for where the stress falls and how you sing them, the stress gesture works in it, its lines are counted in syllables, and a public text made from it has the marks taken off. Studio's `lyrics` is. Absent is `false`. See [Singing a text](/kilna/guides/singing-a-text/). |
| `skeleton` | label, optional | The text a version written from nothing in this role starts from — a lyric's parts, a chapter's plan. A string, or a map per language like any label. Studio's `lyrics` ships `[Intro]`, `[Verse 1]`, `[Pre-Chorus]`, `[Chorus]` … in English whatever the window says, because those are the markers a generator reads. Absent, a new version starts empty. See [Writing a version](/kilna/guides/writing-a-version/#writing-a-version-from-nothing-or-from-a-copy). |
| `beside` | list of keys, optional | The roles read beside this one, side by side in the Versions tab (v1.38): Studio's `lyrics` names `style`, a novel's `text` names `outline` and `notes`. Naming it in one of the two is enough, the pair works from either. A role that `comments_on` this one is offered without being named. A key no role defines is ignored; an empty list means none. |

`body` says how the text is *shown*, never how it is stored: a `plain` role is
a monospace column exactly as typed — lyrics, a style prompt — and a `markdown`
role draws its headings, quotes and tables — a review, a chapter. The craft
says which, because the application cannot tell a lyric sheet from an essay by
looking at it. A value outside the two reads as plain, and the profile editor
says so. A workspace written before the field gains the shipped reading for
the roles it still shares by key; a choice you made yourself stays.

Most roles stand alone: lyrics and style advance separately, and the Versions
tab shows one lane at a time. A role that names `comments_on` is different —
it is written *about* another role, so it opens **beside** what it discusses
rather than in its own lane, matched revision for revision. A review of
revision 2 says nothing about revision 5, so it is not shown there.

Music ships `review` (a read against the axes) and `critique` (line-by-line),
both commenting on `lyrics`. A profile that names no commentary role keeps the
Versions tab exactly as it was.

`counts_as_version` answers a different question: how many times the *work*
has been written, which is the number the catalogue's Versions column shows.
Commentary is excluded by definition — a critique is not a draft of the song —
but so is anything else the craft says is written *about* the work rather than
being it. Music sets `counts_as_version: false` on `style`: a style prompt
stands on its own and comments on nothing, so the count read a song written
twice as having six versions. The role keeps its own lane, its own revisions
and its own history; it simply is not counted as the song.

It also says which versions can be the work's **current** text (v0.99). A
version of a role that does not count - a style prompt, a [brief](#conception),
a review - is written beside the current text and never in its place: making
one current is refused, a new version of one is not made current whatever the
form or an agent asked, and a workspace whose current version was one of
those points at its newest draft once it is opened. A workspace whose copy of
a shipped role never said `counts_as_version` gains the shipped word.

Such a role has a **main** version instead (v0.100.3): of six style prompts,
the one the song is made with. *Make this the main version* in a row's menu,
or the button above the open text, marks it; one version per role is main at
most, and making another main takes the mark off the first. Wherever the role
is read - `{role:style}`, a publication's source, an agent asking for the
work's style - the main version stands for it, and with none marked the
newest does, as before. A draft is not made main: it is made current.

## `marks`

Flags a work can be given by hand, beside the status the app derives:

```jsonc
{ "key": "working", "label": "Working on it", "colour": "warn", "icon": "wrench" }
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored on the work; renaming the label never touches a work. |
| `label` | string | What the chip says. |
| `colour` | `"plain"` \| `"accent"` \| `"good"` \| `"warn"` \| `"bad"` \| `"info"` | A palette role rather than a colour, so it reads in both themes. Defaults to `plain`. |
| `icon` | string | A glyph beside the word, from this list: `tag`, `wrench`, `clock`, `circle-help`, `flame`, `star`, `bookmark`, `eye`, `check`, `heart`, `lightbulb`, `thumbs-up`, `gauge`, `flag`, `pin`, and since v0.139 `sparkles`, `scissors`, `zap`, `shield-alert`, `refresh-cw`, `rocket`, `award`, `gem`, `music`, `mic`, `video`, `message-circle`, `archive`, `layers`, and since v0.147 `paintbrush`. A name outside it draws `tag`; the word is always there. Every shipped profile but the blank one ships the same marks - since v0.139 working, unsure, favourite, priority, next-up, needs-polish, experiment, redo, waiting, flagship, for-shorts, and since v0.147 redraw-cover, the cover to redraw - and a space made before gains the ones it lacks at the next start; a mark its owner deleted stays deleted, and one they reworded keeps their words. |

A mark is not a status: the status says where a work stands in the process and
is worked out from what happened, while a mark says something the data cannot
know — that you are fighting with this one, or that it is the good one. It
derives nothing and blocks nothing.

It is not a tag either. Tags are free text — the author's own words for what a
work *is*, completed from what the workspace already holds — and they stay with
the work. A mark comes from this short list and comes off again. Keeping them
apart means clearing the flags does not clear the vocabulary.

Marks are optional: a profile written before they existed loads with none, and
the built-in ones arrive in an existing workspace on the next launch.

## `stages`

The five stops on the way from an idea to a finished work - what the dial
beside the star stands at:

```jsonc
{ "key": "almost", "label": { "en": "almost ready / polishing", "ru": "почти готово / доводка и полировка" },
  "percent": 75, "colour": "accent", "hex": "#B084F7" }
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Names the stop. The work stores the percentage, not this, so renaming a stop never touches a work. |
| `label` | string or a word per language | What a dial says when it is pointed at - *75% — almost ready / polishing* - and what `stage:` accepts in the catalogue's box. |
| `percent` | `0`, `25`, `50`, `75` or `100` | Which of the five stops this is. No two stages stand at one. |
| `colour` | `"plain"` \| `"accent"` \| `"good"` \| `"warn"` \| `"bad"` \| `"info"` | A palette role, for a stop that names no `hex`. Defaults to `plain`. |
| `hex` | `#RRGGBB` | The stop's exact colour. Five stops are told apart by colour alone - no word stands beside a dial - and the palette has fewer roles than the scale has stops. |

**One scale for every craft.** A work stands at 0, 25, 50, 75 or 100, in
every profile, and the stops are these:

| At | Key | Colour | Says | Drawn as |
| --- | --- | --- | --- | --- |
| 0 | `idea` | `#6E737D` | idea / untouched | an empty grey ring, nothing in it |
| 25 | `start` | `#5CA3FA` | started / first drafts | a quarter arc over a dim track |
| 50 | `half` | `#E8B341` | halfway / working draft | a half arc |
| 75 | `almost` | `#B084F7` | almost ready / polishing | a three-quarter arc |
| 100 | `final` | `#5EC486` | final / ready to ship | the whole ring, closed |

A profile words the stops - a stop renamed in **Settings → Profile** keeps its
place and its colour - and that is all it does to them: a stop is neither
added, nor removed, nor moved. A profile that names none, or only some, gets
the line's words for the rest.

Until v0.119 the scale was the profile's own, seven stops by default (0, 17,
33, 50, 67, 83, 100), and nobody could say what told two neighbours apart.
Every work was moved to the nearest of the five when the workspace was opened
by v0.119: 17 and 33 to 25, 67 and 83 to 75. A stored profile on the older
scale took the five whole, its old stops' words with them - they named places
that are gone.

A stage is not a status. A status says where the work stands in the *process*
and is derived from facts - it was scored, a release was booked, it shipped. A
stage says how finished the *work itself* is, which no fact can answer: a song
can have a complete lyric and still be three verses of placeholder, and only
its author knows that. The two are independent, and a work is routinely
`Scored` and at 75 at once.

It is not a mark either: a mark is raised or not, and the question here is one
of degree.

**A work always stands somewhere.** A new work starts at 0. Until v0.119 it
started at nothing - "nobody has said", an empty ring, where a judgement of
zero drew a dot - and the two meant the same to anyone looking for what to
pick up next. There is no taking a stage back to nothing: the way back to the
start is the first stop.

*final* is the last stop, not *released*: a work can be finished for a month
before it goes out. It is set by hand like every other stop - the stage stays
a judgement, and whether a release actually shipped is what the status
already derives.

## `vibe`

The three lines a work's feel is said along (since v0.124) - and the words
on each. A work's mark is built from one word of each line: the mood's
colour, the character's shape, the complexity's strokes.

```jsonc
"vibe": {
  "moods":        [{ "key": "melancholy", "label": { "en": "Melancholy", "ru": "Меланхоличная" }, "color": "#608EBA" }, ...],
  "characters":   [{ "key": "edgy", "label": { "en": "Raw", "ru": "Надрывная" }, "glyph": "edgy" }, ...],
  "complexities": [{ "key": "complex", "label": { "en": "Complex", "ru": "Сложная" }, "strokes": 3 }, ...],
  "labels":       { "complexity": { "en": "How deep it goes", "ru": "Глубина разбора" } }
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `moods[]` | `key`, `label`, `hint`?, `color` | A mood, and the colour its mark is drawn in: `#RRGGBB` as it reads on the dark theme - the window deepens it on a light one. |
| `characters[]` | `key`, `label`, `hint`?, `glyph` | A character, and the shape its mark takes: `calm` (a level wave), `playful` (a diamond), `steady` (a circle), `edgy` (a broken line) or `drive` (a chevron). |
| `complexities[]` | `key`, `label`, `hint`?, `strokes` | How complex, and how many strokes the mark is drawn with: 1, 2 or 3. |
| `labels` | optional | What a line is called, where the craft has its own word for it: a blog calls the third *How deep it goes*, a novel *Layers of the plot*. |
| `neutral` | optional | The word a line stands at while it is unsaid and another is said - its middle word unless named. |

The words, colours, shapes and strokes are edited in **Settings → Profile →
Vibe** (since v0.129); the sections of each kind of card in **Settings →
Profile → Canon**, and a mark's glyph beside its colour in the craft's part.

Every shipped profile carries the same five moods, five characters and three
complexities; a stored profile that names none takes them on the next start,
and one that has them keeps its words. The five colours are told apart from
each other and from the five colours of the [stage dial](#stages), which
stands beside a mark in every row - the joyful one is a coral, since a lime
sat right against the green of a finished stage.

A work keeps its vibe as the keys it was said with, any of the three left
out. A key the profile does not have is refused when it is set, and a work
that holds one after the profile changed reads it as unsaid. A space's older
free-text `mood` field is a field like any other and is not this.

## `dashboard`

The panels of [the dashboard](/kilna/guides/the-dashboard/#set-it-up), written
by its **Set up** (v1.19). Two lists, each in its reading order:

```json
{
  "lead": [
    { "id": "week" },
    { "id": "kind:song", "view": "cover" },
    { "id": "kind:video", "size": "m" }
  ],
  "side": [{ "id": "running" }, { "id": "rhythm" }]
}
```

| Field | Type | What it is |
| --- | --- | --- |
| `id` | string | On the left `week`, or `kind:` and the key of a kind of work. On the right `recent`, `running`, `findings`, `notes`, `since`, `comments`, `numbers`, `rhythm`, `works`, `quotas` or `worked` |
| `view` | string, optional | How the works are drawn: `tile`, `table`, `chips` or `cover`. Absent is `tile` |
| `size` | string, optional | On the left, `m` is half the width; anything else is the whole of it |

A list that is absent is the one kilna ships; an empty one is a column with
nothing on it. A panel this build does not know is kept and not drawn. Absent
altogether is the usual dashboard.

## `cover_ideas`

How many ideas for its cover a publication is given when it is made -
**Make a clip**, **Make an audio**, **Make a short** start them beside the
release meta. A number from 0 to 5; 0 asks for none; absent is 3. Set in
**Settings → Profile**. Added in v0.89: a document without it is the same
document.

## `cover_references`

How many reference pictures the owner's image generator takes with one
prompt: a number from 0 to 16. A cover counts the pictures it hands over -
the heroes', the mark's, the styles' - against it, shows *5 of 4 the
generator takes*, and says under the prompt when they do not fit. Absent, no
limit is said and nothing is counted against one: kilna does not know the
generator. Set in **Settings → Profile**. Added in v0.254: a document
without it is the same document.

## `guard`

How the [guard of repeats](/kilna/guides/the-guard-of-repeats/) reads its two
words:

```jsonc
{ "window_days": 90, "rare_rank": 20000, "rare_in_works": 2 }
```

| Field | Default | Meaning |
| --- | --- | --- |
| `window_days` | 90 | How close another song's day is too close: a rare word it shares is red inside, orange outside. |
| `rare_rank` | 20000 | From which rank of the language's stems a Russian word is rare, by the language pack's frequency list. A stem the list does not hold is rarer than all of them. A word in another script is rare only when you keep it as a phrase. |
| `rare_in_works` | 2 | In how many of your works a word may stand and still be rare; past it the word is your own, and spent only if the register says so. |

Absent means all three defaults. Set in **Settings → Profile**. Added in
v0.90: a document without it is the same document.

## `gather_words`

Whether the [register of repeats](/kilna/guides/the-register/) gathers by itself
the words your works lean on. Absent or `true`, it does; `false`, it holds only
what you enter. Set by the switch over **Register → Gathered**. Added in v1.38: a
document without it is the same document.

## `persona`

Who the assistant is in this space, and how it speaks (v1.38): *You edit songs
in Russian. Say what does not work before what does, and never praise a rhyme.*
Every run kilna starts is briefed with it, ahead of the method of its action,
and so is a question typed in the panel. An action's preview shows it above the
method. An agent of yours that reads kilna over MCP is not told: it has its own.

Absent, the assistant is Claude Code as it comes. A document without it is the
same document. **Settings → Skills** writes it, as **Who answers** (v1.39).

## `shorts`

What the space's shorts look like (v0.168): the
[short style](/kilna/guides/the-short-style/), built of blocks, and its
variants. Optional - a profile without it builds its shorts in kilna's own
style - and every block and every key of a block is optional too: a document
names what it sets.

```json
"shorts": {
  "accent": "#F2C14E",
  "second": "#4ED1F2",
  "header": { "on": true, "title_upper": true, "call": "the whole song is on the channel", "font": "Arial" },
  "sign": { "on": true, "art": "<svg ...>", "blink": "", "size": 310, "pulse": 0.24, "sway": 5 },
  "ground": {
    "color": "#121114", "pattern": "blots", "seed": 1, "motion": true,
    "blots": [{ "x": 60, "y": 340, "size": 1250, "color": "accent", "shape": "splat" }]
  },
  "stamp": { "on": true, "shape": "stamp", "text": "Harbour Radio", "sub": "music", "art": "",
             "color": "#D7262E", "angle": -6, "x": 610, "wear": 0.6 },
  "wave": { "on": true, "kind": "solid", "strip": true },
  "karaoke": { "on": true, "font": "Arial", "size": 60 },
  "effects": { "zoom": 0.1, "grain": 7, "vignette": true, "glitch": true },
  "tail": { "on": true, "seconds": 1.2 },
  "variants": [
    { "key": "day", "label": "Day", "accent": "#FFD23F", "stamp_angle": 5, "wave": "bars" }
  ]
}
```

| Key | What it is |
| --- | --- |
| `accent`, `second` | The two colours everything is drawn in, `#RRGGBB`. |
| `header` | The song's title and the `call` under it; `font` as a stylesheet names one. |
| `sign` | The channel's sign: `art` and `blink` are the text of an SVG or a `data:` address; `size` is its side at rest in pixels of the 1080 frame, `pulse` how much the loudest moment grows it (0.24 is a quarter), `sway` degrees either way. |
| `ground` | `pattern` is `plain`, `blots`, `dots`, `grid` or `stripes`; `seed` is the number the pattern is drawn from; each of `blots` has its heart at `x`, `y`, a `size`, a `color` (`accent` or `second`) and a `shape` (`splat`, `drip`, `spray`, `smear`); `motion` lets the blots drift. |
| `stamp` | `shape` is `stamp` or `plate`; `text` and `sub` are lettered, or `art` is drawn in their place; `angle` in degrees, `x` where its middle stands across the frame, `wear` from 0 to 1. |
| `wave` | `kind` is `solid`, `lines` or `bars`; `strip` is the line that fills as the short plays. |
| `karaoke` | The words lit as they are sung: `font` as the system names it, `size` in pixels of the 1920 frame. |
| `effects` | `zoom` - how far the picture pushes in, 0.1 is a tenth; `grain` from 0 to 40; `vignette`; `glitch` - a tear where the sound hits. |
| `tail` | The short's cover at the end, for `seconds`. |
| `variants` | Each with a `key`, a `label`, and what it replaces of the style: `accent`, `second`, `sign_art`, `sign_blink`, `ground` (`pattern`, `seed`, `blots`), `stamp_angle`, `stamp_x`, `wave`. Keys do not repeat. |

A short wears the variant kept on it (`short_variant` among its fields) or
else the one the round gives the day it goes out.

## `files`

How the space keeps its works' files (v0.191), edited in **Settings →
Files**. Optional - a profile without it keeps files in kilna's own way, the
values below - and every key is optional too.

```json
"files": {
  "view": "tiles",
  "hidden": ["*.alignment.json", "*.part", "*.crdownload", "*.tmp"],
  "bring": "copy",
  "subfolders": { "cover": "images", "candidate": "candidates", "video": "raw", "audio": "raw", "raw": "raw" },
  "naming": { "by_template": true, "template": "{title} - {role} {n}", "strip_tails": true },
  "duplicates": { "scope": "work", "action": "skip" }
}
```

| Key | What it is |
| --- | --- |
| `view` | The view the Files tab opens in until the person chooses one on this machine: `large`, `tiles`, `list` or `table`. |
| `hidden` | Names and masks (`*`, `?`) the Files tab and the duplicates reading never list. `desktop.ini`, `Thumbs.db` and names starting with a dot are never listed whatever this says. |
| `bring` | `copy` or `move`: what happens to a file brought in from elsewhere on the disk. A file another record of the space names is copied even when this says `move`. |
| `subfolders` | The folder inside the work's folder a file lands in: `cover`, `candidate` (a cover's candidates), `video`, `audio`, and `raw` for everything else. Steps are separated by `/`; empty is the work's folder; a step `..` is passed over. |
| `naming.by_template` | Name a new file by `template`; `false` keeps the name it arrived under. |
| `naming.template` | `{title}`, `{kind}`, `{role}`, `{n}`, `{date}`, `{original}`, or their Russian names `{название}`, `{вид}`, `{роль}`, `{номер}`, `{дата}`, `{исходное}`. `{n}` is the first free number, two digits; without it a name that meets another gets ` (2)`. An unknown name in braces is left as written. |
| `naming.language` | The language `{role}` is said in, `en` or `ru`. Absent is the window's language; a process with no window - the MCP server - says it in English. |
| `naming.strip_tails` | Take generators' ids, hashes, time ranges and `4x` marks off the name a file arrived under. |
| `duplicates.scope` | Where a file brought in is looked for: `work` (the work's own files) or `space` (every work's files and the whole media folder). |
| `duplicates.action` | What happens to a file found there: `skip` (left out, and said), `ask` (the window asks), or `link` (a hard link to the file another work has - so only with `space`; a file the work has itself is left out). |

## `rhythm`

The pace releases go out at:

```jsonc
{
  "every_days": 3,
  "hours": [
    { "time": "12:00" },
    { "kind": "song", "time": "10:00" },
    { "kind": "song", "days": ["sat"], "time": "08:00" },
    { "kind": "short", "time": "11:00" }
  ],
  "monthly": [
    { "tier": "clip", "count": 4 },
    { "kind": "short", "count": 8 }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `every_days` | number | Days the [auto-layout](/kilna/guides/planning-a-release/#the-rhythm-and-the-auto-layout) keeps between releases. `1` is daily. |
| `hours` | list, optional | The usual hours (v0.182): rules a planned release that names no hour of its own goes out by. Each has a `time` (`HH:MM`), and optionally a work `kind` and `days` of the week (`mon` to `sun`); no kind is every kind, no days is every day. |
| `monthly` | list, optional | What a month should hold (v0.111): each entry counts releases of one `tier`, or of works of one `kind`, and asks for `count` of them a month. |
| `weekly` | list, optional | What a week should hold, Monday to Sunday (v1.36), written as `monthly` is. A month and a week may each hold a goal for the same thing. |
| `plan_lead_days` | number, optional | How many days before a [planned slot's](/kilna/guides/planning-a-release/#planned-slots) day it starts to remind; at least one, a week when absent. Added in v0.138; set in the window since v0.169. |
| `plan_match_window_days` | number, optional | How near a planned slot's day something made from its work must be booked to close it, in days either side; a week when absent. |
| `weekdays` | list, optional | The days of the week a release goes out on (v0.150): `mon` to `sun`, each once. When any are named, the auto-layout keeps to the month's grid of those days, one release a day, and `every_days` is not read. |
| `monthly_target` | number, optional | How many releases a month of the grid is meant to hold - thirteen; at least one. |
| `overflow` | string, optional | A month with more grid days than the target: `keep_all` (every day, the default) or `skip_weakest` - the surplus left out, each time the day closest to the slot before it. |
| `shortage` | string, optional | A month with fewer: `keep_grid` (the default) or `add_floating_peak` - a floating slot for each one short, in the middle of the widest gap, where the month's peak can go. |
| `timezone` | string, optional | The channel's time zone by its IANA name - `America/Asuncion`, `Europe/Berlin`: the hour a release goes out is that zone's, summer time and all. A name the zone database does not know is refused. |

A goal names a tier **or** a kind, never both: a tier some kind of
work has, or a kind the profile has, and a `count` of at least one. A month
has one goal for each thing counted, and so has a week. A release counts by the tier it carries -
its song's, for a clip, a short and an audio release - and by the kind of its
work; the dashboard says which goal a month or a week falls short of. The auto-layout
does not read the goals: it keeps the pace, and the goals say what the pace
should be made of.

The usual hour of a release is the `time` of the rule that fits it best: one
with its kind and its day, else one with its kind and no days, else one with
its day and no kind, else the one with neither. A rule names a kind the profile
has, each day once, and no two rules may both fit one release best - the same
kind, or both none, both naming days or neither, and a day in common; such a
pair is refused. The hour is on the rhythm's `timezone`.

Calendar slots stay whole days, and the usual hours live here as facts about
the craft. The original reason was that a date was contested per day and a
time would have split the contest; the contest went in v0.44 and the shape
stayed, because the calendar is read a month at a time and a column of clock
times is not what makes a month legible. Since v0.50 a release can also carry
its own time of day and time zone, for the platforms that ask for one. A
release that names none is not given a copy of the usual hour: it is read off
the rules every time, so a rule changed moves every release that follows it.

Format 4 (v0.182) replaced the single `default_time` with `hours`. A document
in format 3 or older is still read: its `default_time` becomes the rule for
every kind and every day, and the stored copy is written back in format 4.

## `catalogue_columns`

Which columns the [catalogue](/kilna/guides/the-catalogue/#choosing-the-columns)
shows, by column id, in order:

```jsonc
"catalogue_columns": ["title", "marks", "status", "total", "release", "updated"]
```

A novel and a record are read down different columns, which is why the list
belongs to the profile rather than to the machine. kilna writes it when you
pick columns in the catalogue; you can also edit it here. An id this build
does not know is dropped on read rather than refused, and the title is always
shown. Absent means the catalogue's own default — and a workspace from before
the field opens on what the machine remembered, writing that list here once,
so the move costs nobody their layout.

## `catalogue_columns_by_kind`

The columns the catalogue shows while it is narrowed to one kind of work, by
kind key:

```jsonc
"catalogue_columns_by_kind": {
  "video": ["title", "marks", "versions", "updated"]
}
```

A video is read down other columns than a song. kilna writes an entry when you
choose columns with the catalogue narrowed to that kind; a kind without an
entry reads down `catalogue_columns`. Optional — a document without the key is
the same document, and a build that does not know an id drops it on read.

`rhythm` may be absent, which is how a profile written before the field
existed loads: the auto-layout then refuses with an explanation instead of
inventing a pace. A workspace whose stored copy has no rhythm gains the
shipped one at the next start; a pace you set yourself is left alone.

## `shot_types`, `layers`, `scene_blocks` and `cover`

Three optional lists and a flag on a **work kind**. The lists are for a kind whose
works are made in scenes — Studio's `video` and `short`. A kind that names
neither has no storyboard, and its cards draw no [Scenes](/kilna/guides/scenes/)
tab. A document without them is the same document: format 2 is not changed.

```jsonc
{
  "key": "video", "label": "Video",
  "shot_types": [
    { "key": "wide", "label": "Wide" },
    { "key": "close", "label": "Close-up" },
    { "key": "detail", "label": "Detail" }
  ],
  "layers": [
    { "key": "story", "label": "Story" },
    { "key": "performance", "label": "Performance" }
  ],
  "scene_blocks": [
    { "key": "still", "label": "Still frame", "hint": "The frame as a picture: subject, light, lens, mood.", "picture": true },
    { "key": "motion", "label": "Animation", "hint": "What moves, and how the camera moves, from that frame." },
    { "key": "negative", "label": "Negative", "hint": "What must not appear." }
  ],
  "cover": true
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `shot_types[].key` | string | Stored on the scene as its kind of shot. A scene can only take a key this list names — the board is narrowed by it, and a kind of shot typed freely would never be found. |
| `shot_types[].label` | string | What the strip and the picker show. Renamable. |
| `layers[].key` | string, optional list | Stored on the scene as its layer (v0.112): which strand of the piece it belongs to — the story, the performance, the texture. A second dictionary beside the kinds of shot, which say how a scene is framed. A scene can only take a key this list names. A kind that names no layers draws no Layer column or filter on its board. |
| `layers[].label` | string | What the filter and the picker show. Renamable. |
| `scene_blocks[].key` | string | The key a scene stores that block's text under, and the key a template (v0.62) will read. A block under a key this list does not name is refused on write. |
| `scene_blocks[].label` | string | The caption over the box and on its copy button. |
| `scene_blocks[].hint` | string, optional | A line under the box saying what goes in it. |
| `scene_blocks[].picture` | boolean, optional | The block that says what the picture shows. A scene with a built frame has its still written around it, in the clip's style (see [the cover](/kilna/guides/the-cover/#a-scene-of-a-clip)). One per kind; a kind that marks none has no built frames. |
| `scene_seconds` | object, optional | How long a scene lasts, `{ "min": 2, "max": 8 }` in seconds. The assistant is told to keep to it, and [what the board still owes](/kilna/guides/scenes/#what-the-board-still-owes) names the scenes that do not; none is refused. Absent is any length. Added in v1.40. |
| `cover` | boolean, optional | Its works go out under a cover built in the constructor. |

Studio also gives both kinds a `context` [version role](#version_roles)
for what every scene shares — the hero, the palette, the lens. A workspace
that already has the video kinds gains the two lists at the next start,
where its stored copy names none; a list you narrowed is left alone, and so,
since v1.40, is a storyboard you switched off.

A cover's parts are the application's, not the craft's (v0.88, ADR 0049):
the constructor writes a picture, a negative and - when the title goes apart -
a typography block from what is chosen, so a kind says only whether its works
have one. Studio's `video`, `audio` and `short` do; a song goes out as what is
made from it, and has none. **Format 2** named the parts of a cover's prompt
here as `cover_blocks`; a document that still does is read as `"cover": true`
and written back in format 3. A workspace that has the kinds gains the flag,
and the still's `picture` mark, at the next start.

The frame of a kind with `"frame": true` is **not** a list of blocks: its
parts are the application's - the still, what moves in the loop, the loop's
length, a still camera, a seamless join, the negative - because the loop's
prompt is written from its settings (ADR 0046). See
[Files and covers](/kilna/guides/files-and-covers/#the-frame).

## `style_types`

An optional list on the **profile**, not on a work kind: the types a
[style](/kilna/guides/styles/) can be. A style is a part a picture prompt is
built from, and the same character stands in the videos and in the shorts —
so the dictionary belongs to the workspace, not to one kind of work. A
profile that names none has no style dictionary, and the rail draws no
**Styles** entry. Added in v0.75 — a document without it is the same
document.

```jsonc
{
  "style_types": [
    {
      "key": "image-style",
      "label": { "en": "Image style", "ru": "Стиль изображения" },
      "hint": {
        "en": "Describe the render technique and the look: medium, film stock and grain, palette, light, processing. Not what is in the picture — only how it looks.",
        "ru": "Опиши технику рендера и вид: медиум, плёнка и зерно, палитра, свет, обработка. Не что на картинке — только как это выглядит."
      },
      "icon": "palette"
    },
    {
      "key": "character",
      "label": { "en": "Character", "ru": "Персонаж" },
      "hint": { "en": "Describe the person as such: age, build, face, hair, distinguishing marks. No clothing, no surroundings.", "ru": "Опиши человека как такового: возраст, телосложение, лицо, волосы, приметы. Без одежды и окружения." },
      "icon": "user"
    }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Stored on the style as its type. A style can only take a key this list names — the dictionary is grouped and narrowed by it. A style written under a key later dropped from the document still reads, and shows the key. |
| `label` | string or map | What the chips, the groups and the picker show. Renamable, and bilingual like every other word of the craft. |
| `hint` | string or map, optional | **What to describe for a style of this type.** Reaches the assistant when it describes one, and never reaches a generator. |
| `icon` | string, optional | A glyph from the closed set: `palette`, `user`, `shirt`, `tree`, `type`, `camera`, `move`, `layers`, `grid`, `tag`, `square`, `droplet`, since v0.256 `brush`, and for sound `disc`, `mic`, `drum`, `guitar`, `waves`, `cloud`, `waveform`, `gauge`, `trending`, `sliders`, since v1.31 `clock` and `blocks`. A name outside it draws the generic shape. |
| `form` | string, optional | What a style of this type is made of beside its description, and so how its card and editor are drawn: `picture` (the default - reference pictures, and a palette while there are none), `lettering` (a live sample of the typeface), `treatment` (how a title's letters are worked over whichever lettering - a material, an outline, drips, depth - shown by a sample of CSS on a ground, as a lettering is; a cover takes one beside its lettering; since v0.256), `dressing` (a description with `{slots}`), `colour` (a ground: one colour, or a gradient of up to four), `accent` (a colour the cover leans on, one or a gradient - offered as the cover's accent, never as its ground), `phrase` (a phrase written into a text word for word - a style prompt's `noise guitar bursts` - with what it means beside it and nothing else; a type of phrase must stand in a composition, see `compose`), `motion` (a movement of an animated frame, in words), `framing` (a frame of the cover constructor saved to be picked again beside the eight layouts - since v0.173; never a part of a prompt by its words), `rules` (how a text is built - the form of a poem, the format of a letter - named by a work's field of the type `rules` and sent with every action on it; since v1.40, never offered to a picture). The application knows the forms, never the types. |
| `families` | list, optional | `{ "key", "label" }` pairs a style of this type is filed under - *Tattoo*, *Classic* for an image style. The dictionary narrows by them. A family may name in `was` the keys of the families it took over (v0.205): a stored copy that still has one of them gains it in their place, and the styles filed under them move to it. |
| `retired` | string or map, optional | Set when styles of this type are no longer made: what does their work now, in a sentence the dictionary shows above them. They still read; a new one, or moving one into the type, is refused. |
| `canon_kind` | string, optional | A kind of card of the canon that stands in for this type: a hero with a card is described from its facts and needs no style. The dictionary says so above the type. Must name a kind with sections. |

The `hint` is what makes one dictionary richer than several flat ones.
Given the same photograph, `image-style` asks for the render technique and
`character` asks for the person, because the type says which question is
being answered. A type with no hint tells the assistant only its label.

The order of the list is the order the dictionary reads in — the groups on
the screen, and the chips above them — rather than the alphabet.

A workspace that already exists gains the shipped types at the next start;
one you renamed or added stays yours, matched by key, and a hint, a glyph, a
form, a retirement or a stand-in is filled in only where your stored copy
names none. Types and families arrive by key, each after the one it follows
in the shipped list: a family you relabelled keeps your word, and one you
added stays where you put it. A family the line replaced (see `was`) gives
way to its successor where it stood, off only where all it took over was.

## `style_set`

Not part of the document: a top-level list of a **shipped** profile file,
beside `config` - the starter set of the style dictionary (ADR 0048). It is
seeded into the workspace's dictionary at every start; the bricks are then
yours. A profile you made yourself has none.

```jsonc
{
  "key": "music",
  "config": { /* the document */ },
  "style_set": [
    {
      "key": "woodcut",
      "type": "image-style",
      "label": { "en": "Woodcut", "ru": "Ксилография" },
      "family": "classic",
      "description": "STYLE: medieval woodcut and linocut relief print ... [ The one accent colour is {accent}.]",
      "when": "Raw, earthy or old-sounding songs; cream and kraft grounds.",
      "colours": ["#121114", "#E8DCC4", "#B8563A"]
    }
  ]
}
```

| Field | Meaning |
| --- | --- |
| `key` | Unique in the set. With the profile's key it makes the style's id in every workspace, so a style you deleted is known and stays deleted. |
| `type` | A key of `style_types`, not a retired one. |
| `label` | The name per language. The English one is the style's name. |
| `family` | A key of its type's `families`, where the type files any. |
| `description` | What goes into a prompt, in English. A dressing's slots are written inside `[brackets]`. |
| `when` | When to take it, in English - read by whoever picks styles for a picture (`{style_library}`). |
| `colours` | `#RRGGBB`: a background's or an accent's one, or the stops of its gradient in order (up to four); an image style's palette; the ground of a lettering sample. |
| `sample` | CSS declarations for the live sample of a lettering style. |
| `explanation` | What it is and what it gives, per language - what a person reads, never part of a prompt. Every phrase of sound carries one in English and Russian, and its name is its phrase. So does every entry of `rules`: a line of what it comes to, shown where one is chosen. |
| `facets` | What it is found by (v1.0): `axis:value` tags of the axes `era`, `genre`, `technique` and `script`, in the vocabulary's order. Every shipped style has at least one; an image style and a lettering name a technique, and a lettering its `script:cyrillic` or `script:latin`. |

A style nobody touched since it was seeded takes a newer wording at the next
start; one you changed keeps yours and offers **Restore as in the set**.

Studio ships twelve types for pictures - `image-style`, `typography`,
`dressing`, `background`, `accent`, `character`, `look`, `environment`,
`angle`, `pose`, `layering` and `composition` - and twelve types of sound,
all of the form `phrase`: `genre`, `vocal`, `groove`, `instrument`, `bass`,
`mood`, `texture`, `tempo`, `dynamics`, `knob`, and since v1.31 `era` and
`form`. A space made before gains the two, and their blocks of the
composition, at the next start.

Since v1.40 Poetry ships `form`, eleven fixed forms and metres, and Newsletter
`format`, six formats of a letter - both of the form `rules`, both named by a
field of the work.

## `lab`

An optional object on a **work kind** (v0.95, ADR 0061): its works are
**experiments**, each with a board of trials - texts tried out, heard or read,
and kept or dropped. See [The lab](/kilna/guides/the-lab/).

```jsonc
{
  "key": "experiment",
  "label": { "en": "Experiment", "ru": "Эксперимент" },
  "version_roles": [
    { "key": "brief", "label": "Brief", "body": "markdown" },
    { "key": "findings", "label": "Findings", "body": "markdown", "counts_as_version": false }
  ],
  "statuses": [
    { "key": "draft", "label": "Draft", "derive": "draft" },
    { "key": "running", "label": "Running", "derive": "manual" },
    { "key": "finished", "label": "Finished", "derive": "manual" }
  ],
  "open_on": "trials",
  "lab": { "harvest": "style", "anchors": "anchors" }
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `harvest` | string, optional | The version role a kept trial goes into, in a work of any other kind that has it - Studio's `style`, which a song has. It also says how a trial is read and written: the [composition](#compose) that writes that role reads a trial's text against the dictionary and writes one from it. Absent: a kept trial goes only into the dictionary. Refused on save when no other kind has the role. |
| `anchors` | string, optional | The key of the experiment's [field](#work_meta_fields) that holds what every trial keeps - a `list` field the kind carries, each entry a phrase; a `text` or `multiline` field is read one phrase to a line, as every experiment's was before v0.112. A trial keeps an anchor when each of its words stands in its text, in any order, a plural or a longer form counting (the little words and anything in brackets do not); one that lost an anchor is marked on the board. |
| `judged` | string, optional | How a trial is judged (v1.40). `"heard"`, the default: its text is run in a generator outside kilna, and what came back is listened to - a trial has takes, and who to listen to. `"read"`: the text is the thing itself, a passage or an opening, and is asked for whole; there are no takes. |

A lab is a kind like any other: it names its own version roles and statuses.
It is never scored, booked or released, so of the derived meanings only
`draft` belongs to it. Studio ships one whose trials are heard; Novel and Blog,
since v1.40, one whose trials are read. A workspace made before gains the
experiment kind, its fields and its action at the next start; an
`experiment` kind of your own gains the lab where it has none.

## `conception`

An optional object on a **work kind** (v0.99, ADR 0065): its works are
prepared before they are written, on the card's **Conception** tab - a brief
in the author's words, the idea it is refined into, boards of candidates -
and what comes out is the order a writer works from. See
[The conception](/kilna/guides/the-conception/).

```jsonc
{
  "key": "song",
  "label": { "en": "Song", "ru": "Песня" },
  "conception": {
    "brief": "brief",
    "idea": "premise",
    "with": ["style"],
    "boards": ["scenarios"]
  }
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `brief` | string | The version role the brief is written in. It must not count as a version (`counts_as_version: false`) nor comment on another role: a brief is written about the work, never as it, and it is never the work's current text. Its revisions are written on the Conception tab, and its lane is not drawn on the Versions tab. |
| `idea` | string, optional | The key of the [field](#work_meta_fields) the brief is refined into - a text or multiline field the kind carries. Studio's is `premise`. Absent: **Refine** rewrites only the brief. |
| `with` | list of strings, optional | Other version roles whose newest text goes into the order beside the brief: what the writer must keep to, as a song's style prompt sets the sound its lyrics are sung over. |
| `boards` | list of strings, optional | The [boards](#boards) the tab lays out, in order, by key. |

Studio prepares the song (brief, premise, style, scenarios) and the
experiment (its brief); Novel, Podcast and Blog prepare every kind they ship,
each with a skeleton of its own. A kind without a conception has the tab too,
holding only the notes and phrases attached to the work - what its Notes tab
held until v0.99. A workspace made before v0.99 gains the shipped conceptions
where a kind's brief role does not count as a version; one you said counts
leaves the kind without one.

## `boards`

An optional list on the **profile** (v0.99, ADR 0065): the boards a
[conception](#conception) lays out. One mechanism for all of them - cards of
the kinds a board holds, each with its fields, standing in order and under a
topic, the person's own or the assistant's, starred, turned down or not
judged yet - so a board of scenarios and a board of sources are the same
thing in different words.

```jsonc
{
  "key": "scenarios",
  "label": { "en": "Scenarios", "ru": "Сценарии" },
  "description": { "en": "Ways the song could go…", "ru": "Как может пойти песня…" },
  "rule": "one",
  "cards": [
    {
      "key": "scenario",
      "label": { "en": "Scenario", "ru": "Сценарий" },
      "fields": [
        { "key": "line", "label": "In one line", "hint": "A watchmaker mends the clocks nobody came back for" },
        { "key": "image", "label": "The image through it", "multiline": true },
        { "key": "ending", "label": "How it closes", "multiline": true }
      ]
    }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Identifies the board; a card stores it. |
| `label`, `description` | labels | What the board is called, and what it is for. |
| `rule` | `one` or `all` | How the order reads the board. `one` (the default): the cards are rivals and the text is written by one - one starred is the one, several starred are what to choose from or combine, none starred leaves every card not turned down to the writer. `all`: every card not turned down goes in, the starred first. A turned-down card never does. |
| `cards` | list | The kinds of card the board holds, at least one, each with a `key`, a `label` and its `fields` - at least one, each with a `key`, a `label`, an optional `hint` shown while it is empty, `multiline` for a paragraph and an optional `shape`. The first field is the card's headline. A kind with `library: true` links each card to an entry of the [library](#the-library) and is called by it; the profile must name a library. |

A field's `shape` says what its text is, where it is more than words (v0.100):

| `shape` | Meaning |
| --- | --- |
| `text` | Words. The default. |
| `quote` | Somebody else's words, word for word. In the order only when the card's proof holds a link, and never from a medium that is not `quoted`; from memory, the writer is told to take its sense. |
| `proof` | Where the card's quotes were checked: a link, `http://` or `https://`. One to a kind, and only beside a quote; anything but a link is refused. |
| `chips` | Short things to keep - images, names, places, terms - one to a line or parted by semicolons; each can become a phrase of the work. |

Studio, Novel, Podcast and Blog ship two boards: **Research** (`rule: all`;
kinds `work` and `text`, which link to the library, and `concept`) and
**Scenarios**. A workspace made before v0.100 gains the research before the
scenarios on every conception that has them.

A card is held to its board: a kind the board does not hold, a field its kind
does not name, a card that says nothing are refused - a card of the library
says what its entry is, and may say nothing more yet. A board's cards are not
searched - they are candidates.

## `compose`

An optional list on the **profile**: the texts a version role is written out
of the dictionary (v0.94). Studio's one is a song's style prompt, picked from
the twelve types of sound - see
[The dictionary of sound](/kilna/guides/the-sound/). A composition says two
things at once: how the text is **written** - the picks in the order they
were picked, then the work's fields - and how it is **read**: a version of
`role` is checked against the phrases of its types, each known one marked
with what it means and each unknown tag offered to the dictionary.

```jsonc
{
  "compose": [
    {
      "key": "sound",
      "label": { "en": "Sound", "ru": "Звук" },
      "role": "style",
      "kinds": ["song"],
      "parts": [
        { "type": "genre", "min": 1, "max": 3, "rule": { "en": "Two or three tags: the foundation, changed rarely.", "ru": "…" } },
        { "type": "groove", "min": 1, "max": 1, "rule": { "en": "One groove: the strongest lever against songs that sound the same.", "ru": "…" } }
      ],
      "fields": [
        { "field": "bpm", "template": "{value} bpm" },
        { "field": "key", "template": "{value}" }
      ],
      "limit": 1000
    }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Identifies the composition; the dictionary's half and MCP name it. |
| `label` | string or map | The half of the dictionary its types stand in - *Sound*. |
| `role` | string | The version role the text is a version of. Every kind in `kinds` must have it. |
| `kinds` | list of strings | The work kinds it writes for. One role of one kind is written by one composition. |
| `parts` | list | The blocks a text is picked from, in the order they are offered: `type` (a style type of the form `phrase`), `min` and `max` (how many a text takes - outside them is said, never refused), `rule` (the block's rule in a sentence, shown where it is picked). |
| `fields` | list, optional | The work's fields the text closes with: `field` (a key of `work_meta_fields` every kind carries) and `template` with `{value}` where the value goes. A number field's tag (`100 bpm`) is never called unknown, whatever the number; any other field's is the work's own value. |
| `separator` | string, optional | What stands between two phrases. Absent: a comma and a space. |
| `limit` | number, optional | How many characters the generator reads. A longer text is written all the same, and said to be longer. |

Every type of the form `phrase` that is not retired must stand in a
composition: a phrase is written into a text, and a type no composition reads
would be a shelf nothing is built from. A workspace that already exists gains
a shipped composition at the next start once it has its types; one you
reshaped stays yours.

## `prompts`

Assistant actions scoped to this profile — see
[Writing a plugin](/kilna/guides/writing-a-plugin/) for the separate plugin
protocol; prompts are a simpler, built-in mechanism for the assistant panel
specifically.

```jsonc
{
  "key": "critique",
  "label": "Critique the lyrics",
  "description": "Weak lines, tired images, anything that does not sing.",
  "icon": "spell-check",
  "template": "Here are the lyrics of a song called \"{title}\".\n\n{role:lyrics}\n\nBe specific and be hard on it: which lines are weak, which images are worn out, what would you cut? Do not rewrite it — say what is wrong."
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | Identifies the prompt. Also what kilna recognises a running action by, so an action started from a card cannot be started twice at once. |
| `label` | string | Button text, in the AI panel and on a work's Overview tab. |
| `description` | string, optional | What the action does, in a sentence. Shown when the button is hovered, so the button itself can stay short. |
| `icon` | string, optional | The glyph on the button, from the list below. A name kilna does not know draws the generic spark. |
| `template` | string | The message sent to Claude, with placeholders filled per work. Keep it short: the method carries the how. Required for a button; a playbook may leave it empty. |
| `method` | string, optional | How the action is done — the role the assistant takes, what it checks and in what order, the shape of the answer, what it must never say. Markdown; appended to the model's system prompt on every turn of the chat the action opened. See [ADR 0021](https://github.com/lacodda/kilna/blob/main/docs/adr/0021-an-action-carries-its-method.md). |
| `produces` | string, optional | What the action asks for beyond prose: `"score"`; `"version:<role>"` — the whole answer offered as a version in that role; `"scenes"` — a storyboard to replace the board, or `"scenes:add"` and `"scenes:revise"`; `"comment"` — a comment read off a screenshot; `"reply"` — the whole answer offered as the reply to a comment; `"canon"` — cards, facts and relations for the [canon](/kilna/guides/the-canon/); `"card-prompt"` — the whole answer offered as a card's description for a picture generator, only in an action with `"scope": "canon"`; `"card-note"` — the whole answer offered as a card's summary, its note at the top of the card, only in an action with `"scope": "canon"` (v0.142); `"release"` — what a release goes out under, field by field, only in an action with `"scope": "release"`; `"cover-ideas"` — ideas for a publication's cover, each a concept, only in an action with `"scope": "cover"`; `"words"` — phrases to keep and words for the record; `"properties"` — what the work is filed under: its title, tags, marks, tier, vibe and collection, each kept or left by itself, only in an action about a work (v1.38); `"bricks"` — bricks for the dictionary, each a phrase with its type and what it means, only in an action with `"scope": "phrases"`; `"trials"` — trials for an experiment's board, only in an action with `"scope": "lab"`; `"cards:<board>"` — cards for that board of the work's [conception](#conception), only in an action with `"scope": "board"`; `"conception"` — the idea and the brief refined, proposed as a package for the work, only on kinds prepared on a conception. Anything else loads as prose and is refused when the profile is saved. |
| `kinds` | list of strings, optional | The work kinds the action is offered on. Absent or empty is every kind that has what the action works with (since v1.40): the texts it reads (`{role:lyrics}`) or writes a version of, and the forms - a storyboard, a cover, a conception, a board of trials. A kind named here has to have those texts, or the profile is refused; a form it lacks only keeps the action from being offered there. |
| `scope` | string, optional | `"scene"` for an action started from a row of the storyboard: it reads the row as `{scene}`, is offered on each scene rather than above the board, and must produce `scenes:revise`. `"style"` for one about a brick of the [style dictionary](/kilna/guides/styles/): it is offered on the dictionary and on neither bar of a card, and aimed at a work it is refused by name. `"comment"` for one about a [comment](/kilna/guides/comments/): it must produce `comment` (read a pasted screenshot) or `reply` (draft the answer), and is offered on the comments only. `"canon"` for one about a card of the [canon](/kilna/guides/the-canon/): it is given the card whole ahead of its template — the facts as the work reads them and the card's free note, or for `card-prompt` the settled public facts it is described from and its reference pictures, for `card-note` every fact the work reads and the summary it rewrites — reads no placeholders, is offered on the card and nowhere else, and must produce `canon`, `card-prompt` or `card-note`. `"selection"` for one about lines selected in a work's text: it reads them as `{selection}`, is offered on a selection and nowhere else, and started without one it is refused. `"release"` for one about one release: it reads `{release}` and `{releases}`, is offered on the release (and started by **Make…** on the one it plans), must produce `release`, and may only name kinds that go out somewhere. `"cover"` for one about a publication's [board of ideas](/kilna/guides/the-cover/#the-board-of-ideas): it reads `{ideas}` and `{choices}`, is offered on the board (and started by **Make…**), must produce `cover-ideas`, and may only name kinds with a cover. `"phrases"` for one about phrases a text says that the dictionary does not know (v0.94): it reads them as `{phrases}` - each with how often it is written - and the composition's types with their hints and families as `{types}`, is offered where the phrases are found (a style's strip, **From your texts**), and must produce `bricks`. `"lab"` for one about an [experiment's board](/kilna/guides/the-lab/) (v0.95): it reads `{trials}` - what is asked and what stands on the board - and may read `{choices}`, is offered on the board, must produce `trials`, and may only name kinds that are a lab. `"board"` for one about a board of a [conception](#conception) (v0.99): it reads `{cards}` - the board's kinds of card, what is asked and what stands on it, and, on a board that links to the library, what the library already gave other works - is offered on the board, must produce `cards:<board>`, and may only name kinds that lay that board out. `"compare"` for one about two versions of one role (v1.38): it must read both `{version:a}` and `{version:b}`, and answers in prose or as a `version:<role>`. Absent is the work. |
| `show_in_ui` | boolean, optional | Whether the window offers it as a button (v0.126). `false` makes it a playbook: a method the assistant and agents read, never a button; its `template` may then be empty, and its `method` must not be. Written only when `false`. |
| `when` | string or `{ en, ru }`, optional | When to reach for it, and how it differs from the ones beside it: what an agent choosing among skills reads first. |
| `category` | string, optional | The group it is shown in among the skills: `writing`, `critique`, `scoring`, `video`, `cover`, `styles`, `canon`, `release`, `workflow`. Any other word is refused. |
| `web` | boolean, optional | The action reads the web (v0.100): its run has the two tools that search and open pages, allowed without asking, and nothing else - no file or shell tool, none of the person's MCP servers - so an answer written from a stranger's page cannot act on it. A follow-up in its chat reads the web too. Studio's **Research** checks its quotes this way. |
| `model` | string, optional | The model the action's runs start with (v1.38): an alias (`opus`, `haiku`) or a full name, as **Settings → Assistant** takes one. It stands over the one set there, in every turn of the chat the action opened. Absent, the action starts with that one. |

**Keep the label to a word or two.** The button carries a glyph and that label;
what the action does belongs in `description`, which is the tooltip. A row of
five actions spelled out in full — *Critique the lyrics*, *Suggest a revision*,
*Draft a style prompt* — is five sentences where the eye wants five marks, and
buttons like that are neither read nor remembered.

The names `icon` accepts: `sparkles`, `wand`, `pen`, `spell-check`, `scroll`,
`tags`, `gauge`, `music`, `film`, `clapperboard`, `image`, `list`, `lightbulb`,
`palette`, `eye`, `reply`, `book`, `quote`, `orbit`, `flask`, `globe`,
`compare`, `shelves`.

The same prompt is offered in three places: in the panel it fills the composer
for you to read and send, typing `/` reaches the same list from the keyboard,
and on **Overview** — and on **Scenes**, for a kind with a storyboard — a click
starts it at once in a chat of its own, with an eye beside the button that
shows exactly what the click sends. See
[The assistant](/kilna/guides/the-assistant/).

### `produces`

An action with `"produces": "score"` asks the assistant to end its reply with a
json block holding a value for every axis of the work's kind. kilna appends
that instruction itself — the axes with their labels, descriptions, rubric
marks and weights, and the tiers with what the total means — so the template
only has to say what to judge and how honestly. A template that names axes of
its own contradicts the instruction; the shipped `score` templates no longer
do, and a stored copy still reading exactly as it shipped before v0.61 follows.

An action with `"produces": "version:<role>"` offers its whole answer as a
version in that role — Studio's `critique` produces `version:critique`. The
instruction kilna appends tells the model to write only the text, with no
preamble, since the answer is kept word for word.

The answer comes back with the numbers laid out and a button that applies them
as an ordinary score. **kilna never lets the assistant write to the workspace**:
a proposal is read before it becomes a fact, always. A value past an axis's
scale is clamped rather than refused, an axis the profile does not have is shown
and not applied, and an answer that ignored the instruction and replied in prose
is simply an answer.

An action with `"produces": "scenes"` asks for a storyboard: kilna appends the
shape of the json block with the kind's kinds of shot and prompt blocks spelled
out, and the answer comes back as the same proposal an agent's `propose_scenes`
makes — the board as a table, every block under it, and one button. `scenes`
is the whole board, replacing what is there by number; `scenes:add` puts the
scenes after the last; `scenes:revise` changes only the scenes it numbers, and
only in the fields it gives — the shape a scene action needs. A block in the
wrong words — a kind of shot the profile does not have, a revision that
numbers another scene — is not silently nothing: the chat says why there is
no button. See [Scenes](/kilna/guides/scenes/#actions-on-the-board).

An action with `"scope": "comment"` and `"produces": "comment"` reads a pasted
screenshot. kilna attaches the picture, says which channel it was pasted under
and what day it is, and asks for a json block with the author, the text word for
word, the day it was written and the title it was written under. The channel is
never taken from the answer: the picture cannot say which channel it is. One with
`"produces": "reply"` drafts the answer to a comment: kilna gives the comment,
the work it is under with the opening of its text, and the replies already
posted on the same channel as the voice to write in; the whole answer is the
reply. Both come back as proposals kept on the comments screen, with every field
open to correction first. Every shipped profile carries `read-comment` and
`reply-to-comment`; see [Comments](/kilna/guides/comments/).

An action with `"produces": "canon"` asks for a package for the canon: kilna
appends every kind of card with its sections by key, the kinds of relation,
the layers and the states, and the shape of the json block — new cards,
facts on cards old or new, changes to facts already there, relations. The
answer comes back as a proposal with every item under a box to keep it or
leave it out, and with the facts each one would contradict shown beside it
before anything is written. A fact the assistant proposes is a draft until
you settle it. Started on a work, the version it read is every fact's
source; started on a card, the card is where its facts go. Studio ships
`gather-canon` (on a song: gather its facts), `to-canon` (on a selection:
the selected lines as facts) and, on a card, `gather-card` (facts out of
the card's own free note) and `describe-card` (`"produces": "card-prompt"`:
a description in English for a picture generator, written from the settled
public facts of the kind's `describe_from` sections — the answer is kept as
the card's description). See [The canon](/kilna/guides/the-canon/).

An action with `"produces": "words"` answers with a package of words for
the record: meanings and the works they are in, phrases to keep, ways of
singing, terms for the register - the same shape an agent's
`propose_words` gives, kept whole or word by word. kilna appends the shape
of the json block. Studio ships two, both about a song: `meanings` reads it
against the songs that went out, and `neighbours` against the works whose
words stand closest to it. Each names the images and scenes the song shares
with them, by the register's entry where there is one, with the line that says
it in each work. See
[The guard of repeats](/kilna/guides/the-guard-of-repeats/#meanings).

An action with `"scope": "release"` and `"produces": "release"` writes what a
release goes out under. kilna appends every field of the release's kind with
its word, its shape, its hint and its limit, and asks for a json block of
fields by key - the same shape an agent's `propose_release` gives. Started by
you, its answer **fills the fields still empty** at once; the ones you had
already started wait beside what you wrote as a proposal, taken a field at a
time or all together. Studio ships `release-meta` for the clip, the audio and
the short: it reads the release, what the work was made from, the channel and
the canon a public text may see, and the releases that went out or are
booked lately, so a new one is not built the way the last ones were: the
channel's template is a set of moves to choose from, not an order to fill.
When the channel's card holds pools of moves, assemblies and forms of a pinned
comment (sections with [`draw`](#cards-of-the-canon)), the method builds from
the handful drawn for this text and says which it took. The audio's YouTube
door also asks for two titles for later - `alt_title_1` and `alt_title_2`, the
name and a hook after a dash, with the plain tail, when there is one, and
never a premiere's - to rename the track to once the premiere is old news. A YouTube
title is counted to 100 characters, the platform's own limit.

An action with `"scope": "cover"` and `"produces": "cover-ideas"` proposes
ideas for a publication's cover. kilna appends the block to answer with - a
json list of concepts: `idea` and `scene`, the angle and the headline, the
hero by card id, a layout and its settings, the bricks by id, the accent, the
mark's variant, the captions - and reads it against the workspace: a name it
cannot find is left out of its idea and said. Asked for from the board, the
ideas **land on the board** as the answer comes; nothing about the cover
changes until one is taken into the constructor. Studio ships `cover-ideas`
for the clip, the audio and the short, with a method that holds the plot of a
cover: one moment through one hero, ideas that differ by angle, the mark's
status by the song's meaning, the house styles more often, the channel's bans
never.

An action with `"scope": "lab"` and `"produces": "trials"` proposes trials
for an experiment's board (v0.95, ADR 0061). The board asks it for one of
three things, and the request says which: a sweep of the field (trials as far
apart as the direction allows), variations around a trial (each moving one
thing of it), or the fix of a trial that was heard. `{trials}` reads what is
asked, the anchors, the board - kept trials as examples, dropped ones as
anti-examples, the rest as what not to repeat - and the experiment's own
texts, its brief and findings; `{choices}` the phrases of the composition its
trials are read against, with their ids. kilna appends the block to answer
with and reads it against the workspace: a brick it cannot find is left out
of its trial and said, and a variation or a fix is the child of the trial it
was asked about, whatever the answer says. The trials **land on the board** as
the answer comes. Studio ships `propose-trials` for the experiment, with a
method that holds the craft: one thing moved at a time, every anchor in every
trial, the most important phrase first, no band names in the text.

An action with `"scope": "board"` and `"produces": "cards:<board>"` proposes
cards for a board of a work's conception (v0.99, ADR 0065). The board asks it
for some cards of its own, the person's own card worked out as one more, where
to dig, and whether to go further the way of what is starred; `{cards}` reads
all of that and the board - starred cards as the direction, turned-down ones
as what is not wanted, the rest as what not to repeat, the topics it groups
them under. kilna appends the block to answer with: cards in the fields of the
board's kinds, each with an optional topic, and two to four **directions** to
dig next, shown on the board as words to click. A kind or a field the board
does not have is left out and said. The cards **land on the board** as the
answer comes. Every shipped profile carries `scenarios`, and `research`
(v0.100), which reads the web: a card that names a work of culture gives it
under `entry` - its `title`, `author`, `year`, `medium` and `original` title -
and lands linked to the library's entry of that name, written into the
library when there is none; a proof that is not a link, and every quote of a
medium that is not quoted, are left out and said.

An action with `"produces": "conception"` refines a work's conception: kilna
appends a block holding the idea and the brief set straight, and the answer
comes back as a package for the work - the idea for its field, and a revision
of the brief written from the newest one - that the person applies or not.
Every shipped profile carries `refine`, and `write`, an ordinary action that
reads `{order}` and writes the text, to be talked over and inserted as a
version from the chat.

Every shipped profile carries a `score` action. Anything else declaring
`produces` gets the same treatment; an unrecognised value is ignored when the
profile loads, so a profile written for a future kilna still opens — and named
when the profile is saved, so a typo does not become an action that never
proposes.

### Template placeholders

- `{title}`, `{kind}`, `{status}` — the work's own fields.
- `{body}` — the current version's body, whatever role that happens to be; or,
  for an action started from the versions tab, the revision open there.
- `{role:lyrics}`, `{role:style}`, … — the version that stands for a specific
  version role: the current version when it is of that role, the
  main one of a role that is no draft, and otherwise the latest
  revision. This is what lets a
  prompt like Novel's "Check against the outline" pull in both `{role:text}`
  and `{role:outline}` at once. An action started on a revision reads that
  revision for its own role. A role the work has no version in yet is a
  refusal — *“Harbour lights” has no Plot yet: write it first* — not an
  empty gap.
- `{scenes}` — the storyboard as a table: number, section, seconds, kind of
  shot, description. The blocks stay out. An empty board says so.
- `{scene}` — the scene a scene action was started on, whole: its fields and
  every block it holds. Only in an action with `"scope": "scene"`.
- `{styles}` — the [styles](/kilna/guides/styles/) picked for this run, each
  under the label of its type and followed by its description, in the order
  they were picked. It is how a prompt is built out of parts rather than
  glued: the assistant is told which sentence is the place and which is the
  person. A style with nothing written yet goes in by name, marked as not
  described. The author's steer never does — it is an instruction about
  writing the description, not part of one. A template that reads `{styles}`
  in a profile naming no style types is refused on save. A description's
  `{slots}` are filled from the captions of the channel's card; a phrase in
  `[brackets]` whose caption is empty drops out whole, and a slot outside
  brackets takes its clause.
  A phrase of sound goes in as written, in quotes, with what it means - the
  generator reads the phrase, the writer needs the meaning (v0.94).
- `{style_library}` — every **ready** style of the dictionary under the label
  of its type, each with its family and *when to take it*, retired types left
  out. For an action that picks styles rather than writes with them - the
  cover's idea generator. Refused on save in a profile naming no style types.
- `{canon}` — the canon as a work reads it: every card by name and id, then
  in full — through the work's lens — the cards the work is about: its own
  heroes, the cards on its board and the cards its text names.
- `{canon:cover}` and `{canon:public}` — the same, as a picture and as a
  public text may read it: only public cards are named, only settled public
  facts of the sections given to that lens are read, and the channel's root
  card is read whole as well — its voice, marks and bans are about every
  work. A release field's template may read the canon only as
  `{canon:public}`: a release goes out in public, and `{canon}` would carry
  the internal layer into its description. That is refused when the profile
  is saved, as `{selection}` in a release field is.
- `{cover_prompt}` — the work's cover prompt as it is copied out (v0.135):
  the picture, what to keep out and the second prompt, each under its name.
  What a check of the prompt reads; Studio's *Check the cover prompt* is
  offered in the Cover tab's dock.
- `{selection}` — the lines selected in the text, word for word. Only in an
  action with `"scope": "selection"`, which must read it.
- `{syllables}` — the lines of the text read that are longer or shorter by two
  syllables and more than the line they are sung like (v1.38): the same line of
  the first part of that name - `[Verse 2]` beside `[Verse 1]` - or, in a part
  with no pair, the lines around it where those agree. Counted by kilna, exactly
  in Russian and closely in English. Studio's `critique` and `polish` read it.
- `{margin}` — what is noted in the margin of the text read and is still open
  (v1.38), each note under the lines it is about.
- `{version:a}` and `{version:b}` — two versions of one role, whole (v1.38):
  the one the action is about, and the one it is held against - named, or else
  the one it follows. Each opens with its number, its name where it has one and
  *(the current one)* where it is, so the answer can say which version a line
  is from. Only in an action with `"scope": "compare"`, which must read both;
  a text with one version is refused rather than compared with nothing. The
  shipped `compare` of every profile that has a `critique` reads them.
- `{trials}` — only in an action with `"scope": "lab"` (v0.95): what the board
  asks for, the experiment's anchors, its trials by verdict and its own texts.
- `{choices}` — in an action with `"scope": "cover"`, everything an idea is
  built from; in one with `"scope": "lab"`, the phrases a trial is written
  from, block by block, with their ids, what each means and when to take it,
  and the fields that close a trial.
- `{phrases}` and `{types}` — only in an action with `"scope": "phrases"`
  (v0.94): the phrases to explain, one a line with how often the texts write
  each, and the types of the composition they can be filed under, each with
  its label, hint and families. At most forty phrases go into one task.
- `{register}` — the [register of repeats](/kilna/guides/the-register/):
  wording grouped by strictness, then the spent images, scenes and devices,
  each with how many works carry it now and its note, and what the text the
  action reads already takes from it word for word.
- `{neighbours}` — the few works whose words stand closest to the text the
  action reads — shared words weighed by how rare each is across the works —
  each with its title, kind, the words it shares and its current text. Where
  to look for the same thing said twice, not yet a judgement of meaning.
- `{fields}` — the work's own filled overview fields, one per line under
  their words; a choice reads as its option's word.
- `{source}` — what the work was made from, whole: its title and kind, its
  fields, and the text of each role that is the work itself (the lyrics, not
  the critique of them). A work made from nothing says so rather than
  refusing, which is the difference from `{donor}`.
- `{release}` and `{releases}` — only in an action with `"scope": "release"`:
  the release it is about (where it goes out, when, and every field with what
  is written there), and what went out or is booked lately - the eight
  releases closest to now with their fields, by the day each goes out on,
  newest first, each saying whether it went out or is booked.
- `{ideas}` and `{choices}` — only in an action with `"scope": "cover"`: what
  the board asks for (how many ideas, the person's own to work out, more in
  the direction of the shortlist) with what already stands on it - the
  shortlist, the turned-down ideas as what is not wanted, the rest - the cover
  as it stands, the neighbouring publications' covers and, for a short, the
  song it comes from; and everything an idea is built from, each with the id
  to name it by - the layouts and settings of the frame, the bricks of the
  style dictionary by place with when to use them and the channel's house
  styles marked, the palette, the variants of the mark with what each means,
  the heroes of the canon, and what the channel bans in a picture.
- `{origin}` — the title of what the work is all made from: the song, for
  its clip, its audio and a short cut from the clip; the work's own title
  when it is made from nothing. What a release's title reads: a
  publication's own name (*Tide (audio)*) is kilna's word for it, not the
  audience's.
- `{released}` — the works that went out, newest first, each with its day and
  its words, the work the action is about left out: what the `meanings`
  action reads a work against. The words are its sung text, or, for a kind that
  sings nothing, the text it is written in (v1.40). Past 200 000 characters the
  older works are given by their opening alone.
- `{lines}` — the fresh [phrases](/kilna/guides/notes/#phrases) kept for the
  work (attached to it), each with whose words it is and how it is sung;
  `{lines:space}` — the fresh phrases of one shelf, by its name. A shelf nobody
  has is said so in the prompt, and a work with none kept for it reads
  *(no lines are kept for this work)*.
- `{conception}` — the work's idea and its brief, each when written. A kind
  prepared on no [conception](#conception) refuses the action, and so does a
  conception with nothing written yet (v0.99).
- `{prepared}` — the same, and while nothing of it is written a line that
  says so instead of a refusal (v0.100): research starts before the idea, and
  an action that gathers material is not refused for a brief it has not got.
- `{starred}` — what is starred on the work's boards, board by board;
  `{starred:scenarios}` — one board's. Nothing starred reads
  *(nothing is starred yet)*. A card of the library reads as its entry, and
  a quote only as checked.
- `{notes}` — the notes attached to the work, each whole: not the phrases,
  which `{lines}` reads, nor the cards of the canon, which `{canon}` reads.
- `{score}` — how the text the action reads was judged (v0.106): the total
  and tier, the day and who gave it, each axis of the kind under its word
  with its mark against the scale (*Hook: 8 of 10*, a flag as *yes* or *no*,
  a choice as its option's word), then the note. An action started on a
  version reads that version's newest score; otherwise the work's - the score
  of its current version, or its strongest, as the catalogue reads it. A
  score given to another revision than the text read says so, and an axis the
  kind no longer has is kept under its key. Unscored reads *(the work is not
  scored yet)*.
- `{previous_version}` — the text the version read follows, whole, as
  `{body}` is: the version it was written from while that is there in its
  role, otherwise the revision before - the version the Versions tab compares
  it with. The first version of its role reads *(nothing came before revision
  1 of the Lyrics)*.
- `{collection}` — the collection the work stands in: its title and kind, how
  many works it holds and is meant to, when it is due, its description, and
  its works in order with this one marked *- this work*. A work in no
  collection reads *(the work is in no collection)*.
- `{collection:lyrics}` — the other works of that collection, each with its
  text in the role, whole and in the collection's order (v1.38): what a song
  is written against when the record already has nine. A work of a kind
  without the role is left out, and one with nothing in it reads *(not
  written yet)*. One prompt carries forty thousand letters of them: past
  that, the works standing nearest to this one are read and the rest are
  only named.

The shipped actions read these three since v0.112: every profile's `critique`
reads `{previous_version}` and `{score}` - what the change lost and gained,
and whether what the last score marked down still stands - and Studio's
`album-place` reads `{collection}` to say where a song belongs among the
album's tracks. A stored critique still worded as it shipped follows the new
wording at start; one you reworded is yours.
- `{week}` — the week so far, from the Monday of your day: works made,
  versions written, scores given and releases out, each work with how many
  times, then the notes and trials - what History's
  [**Save the week as Markdown…**](/kilna/guides/the-history/#a-week-as-markdown)
  counts, from the operations log. Only an action about a work, a selection
  or a scene reads it, since only those are started with your day in hand;
  any other action, or a release field, reading `{week}` is refused when the
  profile is saved.
- `{order}` — the whole order a writer works from, in markdown: the title and
  what is to be written, the idea, the brief, the texts of `with`, the fields,
  each board as its rule reads it, the notes and phrases attached, the
  channel's card as the public reads it and the cards the work is about, and
  the register. The same text **Copy the order** copies and an agent reads
  with `brief`. Refused as `{conception}` is.
- `{cards}` — only in an action with `"scope": "board"`: the board, what is
  asked and what stands on it.
- `{donor}` — the first work this one was [made from](/kilna/guides/made-from/),
  as *“Harbour lights” (song)*; `{donor:lyrics}`, `{donor:style}`, … — the
  latest revision of that role on the donor. A work made from nothing refuses
  the action and says to link the source first.

Saving a profile checks every template against the vocabulary it reads: a
placeholder nothing fills, a `{role:x}` not every kind of the action has,
`{scenes}` on a kind without a storyboard, a scene action that never reads
`{scene}` — each is named and the save is refused, the way a duplicate axis
key is. This is the check the predecessor lacked: a template edited to lose
the placeholder carrying the text sent critiques of nothing for a month. At
render time an unrecognized placeholder is still left visible rather than
silently blanked, for a stored profile that predates the check.

`prompts` defaults to an empty list when absent, so a profile written before
the AI panel existed still loads without modification.
