---
title: MCP server
description: kilna --mcp serves your workspace to an agent over the Model Context Protocol — reading is open, writing is a proposal you apply with one click, a whole work at a time if you like, and what happened outside kilna the agent records.
---

`kilna --mcp` is the same build without a window: the workspace served to an
agent — Claude Code, or anything else that speaks the
[Model Context Protocol](https://modelcontextprotocol.io) — over standard
input and output. No port, no key, no network: the client starts the process
and talks to it through a pipe, and the process stops when the client hangs
up.

## Registering it

The **Settings** screen shows the exact command for the build you are
running, with a copy button. For Claude Code it is:

```
claude mcp add -s user kilna -- "C:\path\to\kilna.exe" --mcp
```

Quote the path; application directories have spaces in them. `-s user` makes
it every session on the machine rather than the one project you ran the
command in, which is Claude Code's default scope. After that a
Claude Code session anywhere on the machine can read your works and propose
to them — no need to have kilna open, though it is fine if it is.

**An answer is as long as its question.** Since v0.238 the readings whose whole
is long - `workspace`, `calendar`, `cover` and the list of `register` - are
told short, and say what was left out; `summary: false` gives any of them
whole. A list comes a page at a time. An argument a tool does not take is
refused with those it takes, rather than read past.

Every tool answers from the [space](/kilna/guides/spaces/) kilna last opened -
looked up at every call, so the server follows the window - or from the one its
`space` argument names, as `workspace` lists them. A space another machine
holds open is served for reading only: a proposal or a record there is refused
before anything is tried, with the machine that holds it named.

**The methods live in kilna.** `workspace` with a `kind` gives its axes whole -
their rubrics, options and descriptions - and `guides`, the index of the
profile's skills without their methods; `guide` opens one. An agent is told
so in the server's instructions, and is meant to read them each time rather
than keep a copy: a method you rewrite in **Settings → Skills** is the one
the next agent reads.

**A trigger for your agent.** **Settings → Agents** writes a short file in
the agent's own place - Claude Code's `~/.claude/skills/kilna/SKILL.md`,
Codex CLI's `~/.codex/prompts/kilna.md`, Gemini CLI's
`~/.gemini/commands/kilna.toml`, or a Cursor rule saved into a project as
`.cursor/rules/kilna.mdc` - that sends the agent to this server whenever you
talk about your works. It holds no method, no axis and no rule of your world;
it is shown whole before it is written, and a file already there is replaced
only when you say so.

`--workspace <dir>` points the server at another application directory - a
test's, or a copy kept for a rehearsal. Without it, it opens the one the window
uses.

## What an agent can read

| Tool | What it answers |
| --- | --- |
| `workspace` | An outline (v0.238): the keys of everything below, which is what the other tools take. `kind` reads one kind of work whole, `part` one piece - `fields`, `marks`, `work_kinds`, `note_kinds`, `style_types`, `compose`, `boards`, `vibe`, `short_style`, `guides`, `stages`, `rhythm` - and `summary: false` all of it. What is there: the space it answers from - `space`: its name, its kind, the other spaces `space` may name, and the machine that holds it when another does - and its profile's vocabulary: the overview fields (each with the kinds it belongs to, for a choice its options, and for a field kilna numbers itself `numbered_from` - leave it out of a proposed work, and the work is given the next code), and per kind of work its version roles and how each reads, axes with weights and scales, tiers, statuses, kinds of release (each with the fields a release of it goes out under and the shape of its cover), whether it goes out at all (`goes_out` — a song does not: its clip, audio and shorts do), for a kind with a storyboard its kinds of shot, its layers and the prompt blocks a scene carries, whether its works go out under a cover built in the constructor (`cover`), whether they play under a frame, whether they are experiments (`lab`: the role a kept trial goes into, and the field the anchors are read from), and whether they are prepared on a conception (`conception`: the role of the brief, the field of the idea, the roles sent with the order, the boards); `boards`, each with its rule and its kinds of card with their fields - each field's `shape` (`quote`, `proof`, `chips`) and, for a kind that links to the library, `library`; how many works; `note_kinds`, each plain kind of note with its `key`, `label`, `line` (one line - a phrase) and `material` (spent by works) - and the library's with `library` and the `media` an entry is in, a medium not `quoted` never quoted - while the cards of the canon stay with `canon`; `short_style` (v0.168) - what the space's shorts look like, block by block and variant by variant, when its craft cuts shorts, with each picture as a mark of its length - the style types of the dictionary (`style_types`: key, label, `form`, families) and the compositions (`compose`) - a role written out of the dictionary, such as a song's style prompt, with its blocks, how many each takes and its rule, and the fields that close it. Read first — a work is judged in its own kind's keys, and every other tool speaks in them. |
| `catalogue` | Every work with its verdict: id, title, kind, status, total and tier, whether the score is stale, releases out and scheduled, when it was last touched, and `repeats` - the [guard's](/kilna/guides/the-guard-of-repeats/) mark: its level (orange or red), how many findings stand, and the loudest one's word, the song it is shared with and that song's day; a publication wears its song's; and, since v0.181, `starred` and `starred_at` - whether and when the work was starred in the catalogue. Filter by a substring of the title, a kind, a status, or the star (`starred: true` for the starred works alone, `false` for the rest). Since v0.238 `query` is the line of the window's search box: `harbour kind:audio status:draft tag:"by the sea"`, with the fields `kind`, `status`, `tier`, `tag`, `stage`, `collection`, `mood`, `character`, `complexity`, `starred` and `cover` (when it last changed: a year, a month or a day), each by its key or by the word the screen shows. A value the craft does not have is refused with those it has; what went out when is `calendar`'s. The answer is a page - `works` with `total`, `limit` (100 unless given, 500 at most), `offset` and `has_more`; `summary: true` gives id, title, kind, status, the star and when it was last touched alone. Since v1.37 a row names the `collection` the work is in. |
| `work` | One card: fields and meta, tags, the catalogue's star (`starred_at`, null when it has none, since v0.181), every version by role (id, revision, label, length, which is current, and `parent` — the id of the version it was written from, when that is known), the latest score with its axes, the releases, how many notes and scenes, the cover (`prompt` - the picture, the negative and, when the title goes apart, the typography, written from the cover's concept for its first shape - with the `format`, the lettered `title` and the `concept` itself), the frame (for a kind that plays under one: the still - built from the cover or written whole, `built_from_cover` says which - the loop as written from its settings, the negative), what it was made from (`sources`, each saying whether the source has moved on since) and what was made from it (`derived`); for a work that never goes out itself — a song — its `publications`: everything made from it, with where each stands, and the release its status stands on; for an experiment, `trials` - how many are on its board, kept, dropped and not judged; for a short, `short` (v0.168) - its `cuts` (each with its id as `cut`, its `number` in the splice and its `label` since v0.250, the work it is from, its seconds and whether that work has a file), the `variant` of the space's short style it wears and whether it was given `by_hand`, the style's `variants`, and `build`: the newest `file`, what is `missing` and where its `words` stand. No bodies. Since v0.250 `pictures` names the picture files the work has, the cover first - each its `name` (its place in the work's folder, or the name it arrived under), the `id` it is attached by when it is, and `cover` on the one that is - sixty of them at most, with `total_pictures`. Since v0.138 it says `work_plan` (`{id, scheduled_at, note}`) when the work is planned on a day. Since v0.171 the versions come a page at a time (`limit`, `offset`; `total_versions`, `has_more_versions`), and `summary: true` gives the card's head alone: what it is, where it stands, each role with how many versions it has and which is current, and counts of the rest. Since v1.37 `collection` is the one it is in, with its `place` there `of` how many; and `files: true` answers the work's files in place of its card - a page of them, attached or lying in its folder on this machine, each by the `name` `propose_work` takes a `cover` or a finished `file` by, with its `size` and when it was `modified` (both null for a file that is recorded and not there), whether it is a `picture` or the `cover`, and the id it is `attached` by - with the `folder` and whether it was found, and the file the work is `finished` as. |
| `collections` | The [collections](/kilna/guides/collections/) of the space (v1.37) - albums, singles, cycles - in their order: `id`, `kind`, `title`, `description`, the fields of its kind (`meta`), how many `works` it holds, its goal (`target_size`, `due_on`) and where it stands by the scores of what it holds: how many are `scored`, their `average`, the `weakest` and the `strongest`, as its card says it. What says nothing is left out. `collection` (an id or an exact title) reads one with its `works` in their order, each with its `place`, title, kind, status, stage, score, tier and how many releases are out and planned. A page like the other long readings (`limit`, 100 unless given, `offset`). A work is put into one with `propose_work`. |
| `text` | The body of a version: the current one of a role, or a revision by id - which alone names its work too (v0.188). Plain roles come back exactly as typed. |
| `texts` | The texts of many works in one call (v0.188): the `works` named, or every work of a `kind`, the oldest first (`newest: true` turns it round) - each with the version that stands for each of its roles, as `text` gives it, and `missing`, the roles it has no version of yet. `roles` keeps some roles; `revisions: true` gives every version of them, newest first. Paged by work (`limit`, 50 unless given, `offset`). See [Reading for a script](#reading-for-a-script). |
| `scores` | The score history of a work, newest first. |
| `calendar` | `releases`: the releases with a date, in calendar order; `closed`: the time off, spans of days nothing should go out on, with their names. Since v0.238 read over days - `from` and `to`, either alone, or a `month` (`YYYY-MM`) - a page at a time (`total`, `limit`, 100 unless given, `offset`, `has_more`), with everything beside `releases` on the first page alone. A release is told short: its id, kind and status, its work's id, title and kind, `scheduled_at`, `hour`, `released_at`, `url`, `slot_pinned_at` when its date is kept, `total` and `tier`, and `missing` - what a planned one still lacks to go out: `text: lyrics`, `score`, `cover`, `field: title`. What is absent is empty. `summary: false` gives each whole, with the texts it goes out under in `meta`. Since v0.138 also `work_plans`: the open planned slots, each `{id, work_id, title, kind, stage, scheduled_at, note, derivative_count}`. Since v0.151 `cross_spaces` - `true` for every other space, or a list of their names - adds `cross_spaces`: on the days this space puts something out or plans it, what the neighbours do, each `{space_name, date, title, cover_idea, genre, mood}` and nothing more, read from their databases for reading only. With it comes `cross_spaces_queue` (v0.179): what each neighbour means to put out and has given no day, each `{space_name, title, cover_idea, genre, mood, month}` - `month` is the `YYYY-MM` of the collection it waits in, or null - strongest first and at most fifty a space. It is given even when this space has no day of its own. Since v0.200 `what_worked`: the dashboard's **What worked** - `releases` with numbers, `read_at`, and `groups`, each a compared field's `label` (none for the register's meanings) with its `values`, best first, each `{name, times, works}`: how many times the usual of its door its releases were watched, and how many works that rests on. `groups` is empty while there is too little to compare. Since v1.23 `expected` and `free_days`. `expected` is what nobody has booked yet and the space's habit puts on a day, each `{date, kind, work_id, title, days_after}`: when at least half of the last twelve first releases of a kind - and no fewer than three - were followed by a short the day after, the next one, booked or only planned, is expected to be too. `free_days` are the days a release could be given, by the rhythm, with nothing booked, planned, expected or closed on them: of the days asked for, none before tomorrow, else of the next thirty. A space with no rhythm has no `free_days`. |
| `outgoing` | What goes out over a span of days (v0.188): each release planned for one of them, in the order they go out, with its file, cover, folder, fields, meta, door and link patterns (`links` for its place, `door_links` for its own door, the usual form first), and its moment - `date`, `time`, `time_zone`, `offset`, and `at` in UTC - and, since v0.224, `publisher`: the plugin its door goes out through, when a plugin puts it out rather than a person; `skipped` says which are out already or lack their file. A span is `from`..`to` or a `month`, 31 days from today without either; `out: true` reads what is out as steps too, `undated: true` adds what has no day yet, and `every: true` is every release of the space, each read whether or not its file is here; `door` and `works` narrow it, and since v1.23 `title` does: what is called so, in any case, and what is made from it - a song's name gives its clip and its shorts. See [Reading for a script](#reading-for-a-script). |
| `propose_batch_prompts` | A month's drafts in one pass (v0.153): `works`, each `{work, title?, fields?, versions?: [{role, body}], bank?: [item names]}`, `collection` or `month` naming the month the checklist reads, and `register` - terms the month spends, each `{word, scope?, note?}`, kept when it is applied. One proposal into the chat named after the agent; the person sees the checklist - what the space's quotas find over the month as it would stand, the bank's items it takes while they rest or are locked, the register's spent terms its texts say in the place each is looked for - and applies all of it at once - every work renamed and filled, its texts kept, the bank's items it takes marked used on its planned day - one undo. A field the profile does not have and a bank item it does not keep are named and left out; an unknown work or role refuses the proposal. |
| `propose_media` | Files made beside kilna, each for a work and as what (v0.156): `items`, each `{work (id or exact title), path (whole), role, rename_to_work? (true unless false), reason?, confidence? (0 to 1)}` - since v0.157 a `reason` (why the file is that work's, as a picture matched by what it shows) and a `confidence` are shown beside each file, and the person ticks which to take, `role` one of `candidate_audio`, `final_audio`, `candidate_cover`, `final_cover`, `video`, `asset`. One proposal into the chat named after the agent; nothing moves until the person applies it. Applied, each file is moved into its work's folder (made when it is not there yet) under a name of the work's - the title for a track or a video, `cover` for a cover, `candidates/` for a take or a picture to choose from - and given its role: `final_audio` and `video` become the work's finished file where the kind's rule takes such a file, `final_cover` its cover, `candidate_cover` a picture beside the cover, `candidate_audio` and `asset` lie in its folder. A path that is not a file, or a file of the wrong kind for its role, refuses the proposal. |
| `quotas` | The space's [rules](/kilna/guides/the-canon/#quotas-and-banks) checked (v0.151): `work` for one work, `collection` (id or exact title) for a collection's works together, `month` (`YYYY-MM`) for the works going out or planned that month and, since v0.179, the ones with no day yet in a collection of that month, nothing for the whole space. Returns `rules` (how many were asked), `works` (how many were measured) and `findings`, each `{rule_id, label, field, metric, severity, scope, work_id, title, measured, value, expected}` - `work_id` is null for a finding about the works together. |
| `notes` | Notes, all of them or one work's. Arguments: `work`, `query` (title, body or whose words), `kind`, `state` (fresh, used, parked or dropped, for a material kind), `shelf` (only the phrases on one shelf, by id or name) and `tags` (only the notes carrying every tag named, v0.188). A phrase comes with `attribution`, `shelves` (names), `sung_in` (how many works say it now) and `sung` (how it is sung, when the record says so). With no arguments it returns `{ shelves: [{id, name, phrases}], notes: [...] }`. A page of `notes` with `total`, `limit` (50 unless given), `offset` and `has_more`; `summary: true` leaves the bodies out - id, title or first words, kind, state, tags, the body's length, when it was last touched; `note` reads one note whole, by id or exact title. |
| `register` | The register of repeats: every word of the record with its forms, kind, strictness (null for a word that is not spent), how it is sung, topic, note and how many works carry it now; or, with `text` or `work`, that text checked — the terms it takes word for word and how often, and the words it leans on within itself — and, with `work`, `guard`: the songs out or booked its song shares a spent term or a rare word with, how loudly, and the words kept on purpose. The record is a page of `terms` with `total`, `limit` (100 unless given), `offset` and `has_more`, each by id, word, kind, strictness and uses, and whole with `summary: false` (v0.238); `term` reads one word whole, by id or the word itself, with the `works` that carry it. Since v0.151 a term says `scope` - where it is looked for: `lyrics`, `title`, `visual_motif`, `sound_combo` or `all` - and `max_per_month` and `cooldown_days`; a guard finding found outside the lyric says its `scope`. |
| `styles` | The [style dictionary](/kilna/guides/styles/): with `type`, `composition` (its types in its order) or `query` (a word of the name, the phrase or the explanation, in any language), the bricks - id, type, name, family, `phrase` (what the generator reads word for word), `explanation` per language, `when`, whether it is a `house` brick of the channel, where it came from and its status. Without any of them, each type with its form and how many bricks it has, and the compositions. See [The dictionary of sound](/kilna/guides/the-sound/). Since v0.171 the bricks come a page at a time (`bricks`, with `total`, `limit`, `offset`, `has_more`); `summary: true` leaves the phrases and explanations out, and `brick` reads one whole by its id. Since v1.0 each brick has its `facets`, `facets` narrows by them - any value named on an axis, every axis named - and the answer with no arguments lists the vocabulary. |
| `channel_dna` | What the channel sounds like (v1.31): the phrases of its works' main styles, each with its block and how many works say it, the most widely said first, how many works they were gathered from, and what the person took `out` of it. Read before writing a style, to keep to the channel's own sound. An agent reads it and does not change it. See [The channel's sound](/kilna/guides/the-sound/#the-channels-sound). |
| `scenes` | The storyboard of a work, in order: each scene's number, section, seconds, kind of shot, layer, description and prompt blocks. The shared context is the `context` role — read it with `text`. Since v0.171 the scenes come a page at a time (`scenes`, with `total`, `limit`, `offset`, `has_more`); `summary: true` leaves the prompt blocks out, and `scene` reads one whole by its number or id. |
| `canon` | The [canon](/kilna/guides/the-canon/): without arguments, every card — id, kind, name, aliases, layer, the work it lives at, how many facts, drafts and live zones — and the kinds of card with their sections. With `card` (an id, or an exact name or alias), that card whole: its facts by section, each with its layer, status, source, time in the world and the tasks that may read it; its relations; where it appears; its description for a picture generator and whether it is stale. `lens` — `cover`, `work` or `public` — narrows the card to what that task may read, by the same rule the window dims by; a card a lens cannot see answers that it does not exist. `query` searches the facts; `timeline` lists the facts dated in the world, earliest first. Since v0.144 the list also says whether the space has its passport (`has_root_card`, `root_card_id`) and `section_schemas` - for each shape of section (`facts`, `slots`, `details`, `palette`, `marks`, `styles`, `bans`, `branding`, and since v0.151 `quotas` and `bank`, since v0.251 `playlists` - a section whose `playlists` are the ones a release can be put in, each with its `title`, `kind`, `topic` and `rule`, and whose facts are the rules for them) what an entry's words are and the `data` keys it carries. A bank's items come to a prompt only while they are free - an item resting after a use, or locked, is left out. `card: "root"` (or `"project"`) is the passport. A long card is read in parts: `summary: true` answers its head, its summary and per section how many facts and drafts it holds, no facts; `section` and `status` narrow the facts; `limit` and `offset` page them, with `total_facts` and `has_more`. Since v0.171 the cards, the facts a `query` finds and the `timeline` come a page at a time too (`total`, `limit`, `offset`, `has_more`), and without `card`, `summary: true` gives the cards by name alone - id, kind, title, layer - without the kinds and schemas. Since v1.20 a card that is somebody - of a kind the list marks `character` - says its `role` (the line under the name), `part` (`main`, `supporting`, `episodic`), `being` (`human`, `animal`, `other`) and `groups`; the answer names the `groups` there are, and `group` narrows the cards to one of them. |
| `cover` | The board of ideas for a publication's cover - a clip, an audio release, a short: `cover`, the concept as it stands; `ideas`, each with where it came from (`own`, `refined`, `ai`, `sibling`), the person's verdict (`star`, `rejected` or none), its angle, headline and concept, and since v0.200 its `mark` - the variant, `none`, or null when it says nothing - and `proposal`, the proposal it came with, shared by the ideas of one; `siblings`, the covers of the other publications of the same song fitted to this one's shape; and `choices`, the text an idea is built from - the layouts and the five settings of the frame, the bricks of the style dictionary with their ids and when to use them, the channel's palette, the variants of its mark with what each means, the heroes of the canon, what a picture of the channel never shows. Since v0.255 `title_rules` says, by shape, how the places the cover goes out to set its title - the band, what a feed cuts off, the lines, the run, the smallest letters - when they say more than the frame's own place; kilna writes them into every prompt, so an idea leaves them out of its words. Since v0.238 the ideas and the siblings are told by `idea` and `scene`, and the long lists of the dictionary by how many each holds, in `lists`; `choices: ["style", "layers.lighting"]` reads the named lists whole, and `summary: false` everything at once. A work without a cover is refused. |
| `playlists` | The space's [playlists](/kilna/guides/playlists/) (v0.252). Without an argument, each one it keeps, in the owner's order: `id`, `title`, `kind` (`theme`, `season`, `everything`, `start`), `topic`, `rule` - what goes in it - the text it has on the platform, `hashtags`, `season`, `order`, its page, how many `releases` are in it and how many of those are `closed`; with `unsorted`, how many releases no playlist by theme holds, and `set_aside`, how many playlists are out of use. `playlist` (an id or a name) reads one with its releases in order, `unsorted: true` the releases still to sort, the latest first - since v1.24 with `missing` and `twice`, the topics that ask one playlist of each release and hold it in none, or in several - `aside: true` the playlists out of use. The rules for all of them are on the channel's card: see `canon`. Since v0.253 `channel: true` says how they stand on the channel, as of the last time a person read it there: for each plugin when that was, how many are the `same`, and each playlist that differs, with its name and text on both sides, the releases only here and only there, and how many stand in another place. kilna asks nothing of the platform for it, and no tool changes the channel. |
| `timing` | When each line of a song is sung (v1.36), asked of the song or of what was made of it: `lines`, each with its number, `text`, `starts_at` and `ends_at` on that work's own clock; `file`, the [word alignment](/kilna/guides/the-short-style/#the-words) they are from; `recording`; and `offset`, taken off already - null when the alignment does not say how much later than its track the video opens, and the seconds may be that much out. |
| `trials` | The board of an [experiment](/kilna/guides/the-lab/): `anchors` - what every trial keeps; `harvest_role` and `harvest_kinds` - where a kept trial goes; `series` in the order each began; and `trials`, each with its id, series, `parent` (the trial it varies), `angle`, `body`, the `bricks` it was picked from, `reference`, `outcome`, `verdict` (`keep`, `drop` or null), `run_first`, `source` (the song's style it reworks), the anchors it has lost, how many takes it has, and `harvest` - the versions and bricks it went into. Plus `choices`: the phrases of the dictionary a trial is written from, block by block, with their ids, what each means and when to take it. A work that is no experiment is refused. The trials are a page (`total`, `limit` - 50 unless given - `offset`, `has_more`); `summary: true` leaves the texts and the dictionary's `choices` out; `trial` reads one trial whole by its id. |
| `brief` | The order a writer works from, for a work prepared on a [conception](/kilna/guides/the-conception/): `order`, the whole order in markdown - the same text **Copy the order** copies: the idea, the brief, the texts it keeps to (a song's style prompt), the fields, each board as its rule reads it, the notes and phrases attached with how each is sung, the channel's voice and the canon the work is about, the register - or null while nothing of the conception is written; `boards`, each card with its id, kind, topic, where it came from (`own`, `refined`, `ai`), the verdict (`star`, `rejected` or none), the `entry` of the library it links to and its fields, the directions the last run offered, and `elsewhere` - the other works each entry already worked in. In `order` a quote stands word for word only with the link it was checked at; `brief_role` and `idea_field`. Write from `order` and answer with `propose_version` or `propose_work`. A kind prepared on no conception is refused. |
| `search` | Works, versions, notes, facts and replies by text; every hit names its work or its card. |
| `proposals` | What became of the agent's own proposals in the space (v0.184), newest first: each with `message`, `kind`, the `work` it is on, when it was `made`, its `status` - `waiting`, `kept`, `kept_in_part`, `turned_down` or, taken back by the agent itself, `withdrawn` with its `reason` - and when it was `answered`. Kept in part, it says what was `kept` by the keys its card names the items with (`note:0`, `card:2`, counted from 0); a batch lists its `items` instead, each with its place from 1, its tool, kind and work and, once answered, whether it was `kept`. `status` narrows the list, `work` keeps the proposals on a work - a batch is on every work an item of it is on - and it is a page like the other long readings (`limit`, 50 unless given, `offset`). Read it before proposing again: what the person turned down is not proposed a second time, and what waits is not proposed twice. |
| `starred_answers` | The answers of kilna's own assistant the person starred (v1.37), the latest star first: `answer`, whole, the `chat` it was given in, the `work` it is about, when it was said and when starred. `work` narrows to one work, `summary: true` gives the beginning of each. A page (`limit`, 20 unless given, `offset`). |
| `withdraw_proposal` | Takes back one of the agent's own proposals while it waits (v1.22): `proposal`, the `message` that `proposals` gives, and an optional `reason`. It is written at once - the person is not asked - and the card stays in its chat marked as withdrawn, with the reason. A proposal already answered, or another agent's, is refused. |
| `guide` | The skills of the profile (v0.127): without `skill`, the catalogue - key, name, description, `when`, group, kinds, scope, what it answers with, whether it is a button - narrowed by `kind` and `scope`; with `skill`, the whole method, the message its button sends, which `propose_*` tool its answer goes through (`answer_with`), and `workspace_context` - each kind's axes with their rubrics, tiers, roles, statuses and doors, the boards and the style types, read live. With `work` as well (v0.168), `work_context`: the work, and, for a short, its stretches, the variant it wears and its build - what the **Shape the short** skill works from. Since v1.23 `message` is then the one written for the work, every placeholder filled the way its button fills it - what only its release, its cover's ideas, its trials or a board of its conception can say included; without `work` it is the template, and `message_reads` lists what it reads. Since v0.181 the message is written with what a button would add to it: `version` (the id of the version it is about), `scene` (a scene's id, or its number on the board from 1), `selection` (the words picked out of the text), `styles` (the style it is written against) and `today` (`YYYY-MM-DD`, for a skill about the week). |
| `profile` | The space's profile, a piece at a time (v0.187): without `path`, an outline - each part of the [document](/kilna/reference/profile-document/) with the keys of its entries, or its fields; with `path`, the piece there, as `propose_profile` takes it. A path is its steps joined by `/`: a field by its name, an entry of a list by its `key` - `prompts/critique/method`, `marks/for-shorts`, `rhythm/hours` - or, in a list without keys, by its place from 0. A path that names nothing is refused with what is there instead. |

A work is named by id, or by its title - whatever its case and punctuation
since v0.238; one no work has is refused with the works nearest to it. A title two works share is
refused with the ids to choose from, rather than guessed.

**What a work feels like** (since v0.124): `workspace` lists the profile's
`vibe` - its moods, characters and complexities with their keys; `work`
answers its own `vibe` and its `shown_vibe` - its own, or the one of what it
was made from, with `from` naming that work; `catalogue` answers each row's
`vibe` and its `stage`, and narrows by `mood`, `character` and `complexity`.

## What an agent can propose

Nothing an agent does writes a work, a version, a score, a note or a
scene. It **proposes**, and the proposal lands as a message in a chat named after the
client — *Claude Code*, say — on the work, or on nothing for a work that
does not exist yet. Where kilna writes the message out itself - a package, a
board, trials, cover ideas, cards, facts for the canon - it is stored in
English, and a window reads it in its own language: the headings and the
profile's words are said again from the proposal, and what the agent wrote
stays as written. The same buttons that apply the assistant's own
proposals apply these:

| Tool | Where it lands |
| --- | --- |
| `propose_work` | A whole work — title, kind, overview fields, versions by role, a score, notes, for a kind with a storyboard its scenes, for an experiment its `trials` (in the shape `propose_trials` takes), cards for the boards of its conception (`boards`: each a `board` and its `cards` in the shape `propose_cards` takes - a new song with its research), and the releases it ships as with the text each goes out under — or, with `work`, a package of those for an existing one. A version of a package for an existing work may name `from`, as `propose_version` does. A note of the package may name its `kind` - a phrase or a note, as `workspace` lists `note_kinds` - and a phrase whose words it is, `attribution`. The message shows everything the package would write; **Create the work** or **Apply the package** writes all of it in one click. On a new work the version in the first role becomes current; on an existing one the package's versions wait beside the current, and its scenes go after the last on the board. A `releases` entry names its kind of release, optionally the day it goes out - and since v0.250 the hour, `scheduled_time` and `time_zone` - and `fields` — what it goes out as, by the field keys that kind names. A work goes out once: since v1.22 an entry for a work that has its release already is written into that one, its day shown as it is and as it would be; one of another kind, or a day for a release that is out, is refused. A kind of release the work does not ship refuses the whole package; a field key that kind does not have is named and left out. `bank` (v0.179) names the items of the passport's [bank](/kilna/guides/the-canon/#quotas-and-banks) the work takes: each is marked used by it when the package is applied, on the day the work goes out; a name no bank has is named and left out. The person sees what the package would break of the space's quotas before applying it. With `work` it also changes the work's own properties - title, marks, tags, stage, vibe, star, status, tier, collection, day in the plan, current version - each kept one by one: see [Changing a work](#changing-a-work). Without it, `from` makes the work from another, with the stretches it is cut from and the ideas for its cover: see [Making a work from another](#making-a-work-from-another). |
| `propose_scenes` | A storyboard for a video or a short: scenes with their number, section, seconds, kind of shot, layer, description and prompt blocks, in the kind's own words. The message shows the board as a table with every block under it. `change` says what happens to the board that is there: `add` (the default) — **Add to the board** numbers the scenes after the last; `replace` — **Replace the board** rewrites a scene with the same number in place — it keeps its id — sends the rest of the old board to the trash, and creates the numbers nobody held; `revise` — **Revise the scenes** changes only the numbered scenes, only in the fields given (a field left out is kept, `blocks` are set together), and sends nothing to the trash. Since v0.134 a scene can name its `bricks` and `motion_bricks`, and since v0.174 how its shot is staged: `subject` (`person`, `object`, `none`; left out, as its cast says), `disc` (a boolean; left out, the clip's cover's) and `ground` (`palette`, `flat`). A kind with no storyboard, an unknown kind of shot, layer or block key, a scene that ends before it starts, a revision without numbers, a staging word kilna does not know refuse the whole package. |
| `propose_version` | The text of a new version in a role, with a note on what changed. **Insert as version** keeps it, verbatim, under that role and not current; **Choose role…** opens the dialog to change the role, name it or make it current on the way in. `from` names the version of the same role the text rewrites, by the id `work` lists: the version it becomes remembers it as the one it was written from, and the history draws it so. A version of another work or role is refused. Without `from`, a proposal in a chat started on a version, in that version's role, is written from it. For a role a composition writes - a song's style - give `bricks` instead of `body`: the phrases by id or exact name, in the order they are written; kilna writes the text from them as its own constructor does, the work's fields closing it, and says a block picked outside its bounds or a text past its limit. Both at once is refused. Since v1.31 a text for such a role that names an artist for certain is refused, with the name: the generator fails it. |
| `propose_score` | Marks along the kind's axes, checked the way the assistant's own are: unknown axes are named, marks are clamped to the scale. **Apply** writes the snapshot, judged by the agent — its name is the score's rater. |
| `propose_note` | A note, on a work or on nothing in particular. Optional `kind` (the profile's kind of note: a phrase or a note; the plain note when left out; a card kind is refused), `attribution` (whose words) and `shelf` (made when there is none). **Add as note** keeps it. Since v0.116: `tags`, a `layer` (public, internal, inWorks); `note` - the id or exact title of a note that is there - proposes a **change** to it rather than a second note (give only what changes; the person reads was against becomes); `notes: [...]` proposes several at once, kept whole or note by note. Since v0.145 `origin_work` (a work's id or exact title) says the work a new note or phrase arose at: it stays fresh and remembers it, apart from the work it is spent in. Since v0.171 a change may also move the note - `to_work` names the work it goes to, `off_work: true` takes it off its work - and make it another `kind`; the person reads from what to what. A card of the canon is neither moved nor made another kind this way. |
| `propose_release` | What one release goes out under — its title, description, tags, the comment pinned under it — by the field keys its kind of release names. A publication goes out once, so `work` names the release. A field key the kind does not have is named and left out; a lyric quoted with the singer's marks is cleaned. The fields wait in the chat on the work and in the **Release** block of its overview, each beside what is written there now; the person takes them one by one or all at once. Nothing is written until they do — unlike the window's own **Release meta** action, which fills the empty fields as its answer lands, an agent outside the window only proposes. A song has no release: propose for its clip, audio or short. Since v0.250 a field said empty - `""`, `[]` or `null` - is **cleared**, and the card says so; a field said as it stands is no change, and a call that changes nothing is refused as nothing to change. Its [playlists](/kilna/guides/playlists/) (since v0.251) are a list of their names or one line of them, read as a person reads a name - without its emoji, in any case; a name the space has no playlist by is left out and named with the ones it has. `scheduled_at`, `scheduled_time` and `time_zone` propose when it goes out - its day, its hour and whose clock the hour is on - as one thing to take beside the fields; `null` takes one off (no day is back in the queue, no hour is the usual hour of its kind), and one left out stays. The slot of a release that is out cannot be moved: set its day right with `record_release`. |
| `propose_playlists` | Playlists and what stands in them, on one card (v0.252). `playlists` is a list, an entry a playlist: `playlist` (an id or a name) changes one there is, only in what the entry gives; a `title` no playlist has makes a new one. `title`, `kind`, `topic`, `rule`, `description`, `hashtags`, `season` (`{from, to}` as `MM-DD`), `order` (`oldest`, `newest`, `hand`), `url`, `aside`, and since v1.24 `one_of_topic`: a release stands in one playlist of its topic and no more, said of the whole topic. A release put in another playlist of such a topic is taken out of the first, and the card says so. `null` clears a text. `add` and `remove` are lists of releases, each by its id, or by its work's id or exact title; `by_hand` puts the playlist in order by hand with these first. What stands so already is dropped, and a call with nothing left to change is refused; what names nothing in the space is left out and named in `left_out`. The person keeps all of it, or unticks a playlist, what is said of it, or a single release; a new playlist is made when anything of it is kept, and one **Undo** takes it all back. For one release's playlists beside its text, name them in its field with `propose_release`. |
| `propose_discard` | That a work belongs in the trash (v0.250): `work` and `reason`, in a sentence the person can check - recorded as out though its platform never had it, entered twice. The card says why, warns when kilna has the work out, gives its link, names what was made from it - which stays - and opens the work. **Move to the trash** moves it there with its texts, its release and its chats, and one **Undo** or the [trash](/kilna/guides/the-trash/) brings all of it back. It waits in the chat named after the agent, not in one on the work: a chat on a work goes to the trash with it. A release that was closed or taken down did go out, and is no reason for the trash: say that with `availability` of `record_release`. |
| `propose_cover` | Ideas for a publication's cover, each a concept: `idea` (in the language of the work) and `scene` (in English) are required; `avoid` (what the scene keeps out beyond the channel's bans, in English - it goes into the negative with the scene), `angle`, `headline`, `heroes` (since v0.254 up to four cards, the first the one the frame places; each a card id, or `{card, column, row, scale}` for where one after the first stands - `scale` is `same`, `smaller` or `far` against the first, and a part left out is the open third's beside the first; an answer that names one `hero` is still read), `layout` with optional `column`, `row`, `size`, `crop`, `place` (`topLeft`, `top`, `topRight`, `left`, `centre`, `right`, `bottomLeft`, `bottom`, `bottomRight`, `vertical`, `diagonal`, `chaotic`, `poster`; the words of before v0.173 - `behind`, `overlap`, `corner` - still read as the place and depth they meant) and `depth` (`front`, `middle`, `back` - behind the subject, only where there is one), the bricks `style`, `typography`, since v0.256 `treatment` (how the title's letters are worked over the lettering - a brick of a treatment type; left out, the letters are plain), `dressing`, `background` (an id, or since v0.174 a colour `#RRGGBB` or a name of the palette), `accent` (a colour or a name of the palette), `mark` (a variant id, or since v0.200 `none` for a cover with no mark - left out, the publication keeps its mark), `captions` by slot, and since v0.200 `starred` (a boolean: the idea lands on the board starred, the person's own star). Since v0.174 an idea also names `subject` (`person`, `object`, `none`), `disc` (a boolean), `ground` (`palette`, `flat`), `layers` (an object: `composition`, `environment`, `look`, `pose`, `angle`, `layering`, `lighting`, `optics`, `grading`, each a brick id of the type of its own name) and `title_colour` (`contrast`, `harmonious`, or a colour or a palette name). Every name is looked up by id, then by name; one that is not in the workspace is left out of its idea and named in the answer, and the rest lands. The ideas wait in the chat on the work and above its board of ideas; **Put on the board** puts them there, or untick an idea to leave it out. The ideas one press puts on the board share the proposal they came with: `cover` gives it as `proposal`, and the board's **Last proposal** filter shows them alone. Nothing is written until the person does - the window's own **Cover ideas** action puts its ideas on the board as they come. |
| `propose_trials` | Trials for an [experiment's](/kilna/guides/the-lab/) board: each its `body` (required), `angle`, `series`, `bricks` (ids or exact phrases of the dictionary), `reference` (who to listen to - never in the body), and optionally `parent` - the id of a trial on the board, or the number, from 1, of an earlier trial in the same list, which then lands as its child - `source` (the id of a song's style version it reworks), `outcome` and `verdict` (`keep` or `drop`) for a trial already heard, and `run_first`. A brick, parent or version not in the workspace is left out and named in the answer; the rest lands. The trials wait in the chat on the work and above its board; **Put on the board** puts them there. Nothing is written until the person does - the window's own **Propose trials** puts its trials on the board as they come. |
| `propose_cards` | Cards for a board of a work's [conception](/kilna/guides/the-conception/), by its key (`board`: `research`, `scenarios`): each names its `kind` - which may be left out on a board of one kind - its `fields` by the keys of that kind, and optionally a `topic`. A kind marked `library` names its work of culture under `entry` - `title` (required), `author`, `year`, `medium`, `original` - and links to the library's entry of that name, written into the library when there is none; a `proof` that is not a link, and every quote of a medium that is not quoted, are left out and named. `starred: true` carries over a choice the person already made; `directions` - two to four places the next run could dig. A kind or field the board does not have is left out and named in the answer; the rest lands. The cards wait in the chat on the work and above the board; **Put on the board** puts them there. Nothing is written until the person does - the window's own **Propose scenarios** puts its cards on the board as they come. |
| `propose_words` | Words for the record, kept in one click: to keep as a phrase (`phrase: true`, and a `shelf` by name, made when there is none), how a word is sung (`sung`: `[{written, sung}]`), a term for the register (`strictness`), the works a meaning is in (`works`: ids, exact titles, or `{title, line}` with the line that says it there; the line is shown when the text has it, and never kept). A plain string is a phrase to keep. A word kept only as a phrase writes no term; a word with `sung`, `strictness`, forms or `works` also writes or updates the term, and one the record already keeps gains what is proposed and loses nothing. A phrase already kept in the same words is not kept twice; a work that cannot be found is named and left out. The message lists every word under a box; keep all of them or some. Since v0.116 a word the record already keeps is **changed** by what is proposed - `strictness` replaces the one it has (`null` unspends it), `forms` join (or replace, with `replace_forms: true`), `kind`, `topic` and `note` are written over - and the proposal says each change, was and becomes; a field the register would not take when it is kept is said, never dropped in silence. `action: "delete"` takes a word out of the record, into the trash; `action: "split"` with `into: [...]` makes a word that is several into them, each with what the one held and the works named for it. A new `word` written with a comma or a slash is warned about: one word is one thing a text can say. |
| `propose_short` | What the space's shorts look like, the variant one short wears, or both (v0.168). `style` is laid over the [short style](/kilna/guides/the-short-style/) there - read it in `workspace` under `short_style`: a block is changed by the keys it names (`accent`, `second`, `header`, `sign`, `ground`, `stamp`, `wave`, `karaoke`, `effects`, `tail`), `variants` are changed by `key` and added when new, `remove_variants` takes them out. A picture read as `<kept: N chars>` stays as it is when sent back or left out. `work` and `variant` propose the variant a short wears, by the variant's key; a work that is not cut from another, or a key the style has not got, is refused. The message draws the proposed style as one frame; **Take it** writes the style as one edit of the profile and the variant into the short's fields. The build is started by the person. |
| `propose_style` | Styles for the dictionary, kept in one click or one by one (v0.134): new bricks of any type (`type` and `name`) and rewrites of bricks it has (`id` from `styles`; a rewrite changes only the fields it names) - `description`, `family`, `when`, `explanation` per language, `colours`, since v0.256 `sample` (the CSS a lettering or a treatment of the title is drawn with in the window - the chat shows it before it is kept, on the ground of its one colour), a `contract` of `needs`, `provides` and `conflicts`, and since v1.0 its `facets`: one the vocabulary does not have is left off and said. Since v1.7 a description that leaves out parts of its type's `standard` (read it in `workspace`; lettering has one, since v1.8 an image style, and since v1.9 every layer of a picture, the background and the accent) is proposed all the same, and the answer names the parts it lacks. An item of an unknown type, an unknown id or a new one with no name is left out and said. Each kept item is the dictionary's own new style or edit, undone like any other. |
| `propose_profile` | Changes of the profile, a piece at a time (v0.187): `changes`, each a `path` as `profile` reads it and the `value` the piece becomes, or one `path` and its `value`. See [Changing the profile](#changing-the-profile). |
| `propose_canon` | Cards, facts and relations for the [canon](/kilna/guides/the-canon/). A fact is an `add` to a card (by id, name, or the `handle` of a card proposed in the same call), a `refine` of a fact's id, or a `retire` with its reason; one that contradicts the canon says which fact in `contradicts`. `work` is where the facts were read from: every fact with no other source cites it, with the line in `line`, and a card with `on_work: true` lives at it. The message lists every item under a box, with the facts it contradicts beside it; **Keep all** writes the package, or untick what you do not want and keep the rest. A fact kept from a proposal is a draft — the works read it, a cover and a public text do not — until you settle it; one proposed as `open` stays a live zone. An item the canon has no place for — a kind or a section it does not have, a card it cannot find — is named in the answer and left out. `pictures` attach files on this machine (`path`, absolute; JPEG, PNG, WebP, GIF or AVIF) to a `card`, or to one `fact` of it such as an outfit, with a `role` — portrait, reference, outfit, mood, still or mark, reference when absent; a file is copied into the workspace only when the picture is kept. `descriptions` write what a generator is told about an existing `card`, in English, from its appearance facts; kept, one replaces the card's description and is fingerprinted against its facts as they stand. Since v0.144: `card_updates` change a card of the canon - `title`, `aliases` (the whole list), `layer`, `note` (its summary), `on_work` - named by id, name, alias, or `root` for the passport, and shown beside the card's name as it stands; a second passport proposed in `cards` becomes an update of the one standing, and the facts naming its handle land on it. A fact can be `move`d to another `section` of its card or `delete`d (to the trash, an undo away), and a `refine` with a `section` files it there. A new fact a card nearly holds already - the same words, or four in five of its longer words in any order - comes back marked `similar_to` (the fact's id, words and section), in the answer and beside the item. A relation with `action: "delete"` takes the relation between the two cards away. Since v1.20 a card and a card update of somebody may say `role`, `part`, `being` and `groups` - the whole list, by name; a group nobody has made yet is made when the item is kept. |

`propose_work` also takes a `vibe` - `{"mood", "character", "complexity"}`,
any of them left out - in the profile's keys. On a new work a key the profile
does not have is refused with the ones it has. A score the assistant writes
may carry a vibe the same way.

### Changing a work

Since v0.185, `propose_work` with `work` also changes the work's own
properties - what you would otherwise change on its card by hand:

| Argument | What it changes |
|---|---|
| `title` | The work's title. |
| `marks` | Marks to raise, by the keys `workspace` lists under `marks`: a list, or `{"add": [...], "remove": [...]}`. The rest stay. |
| `tags` | Tags to add: a list, or `{"add": [...], "remove": [...]}`. The rest stay. |
| `stage` | How finished it is: a stage key, or 0, 25, 50, 75 or 100. |
| `vibe` | The lines said replace the work's own; the lines left out stay. |
| `star` | The catalogue's star, `true` or `false`. |
| `status` | A status the kind sets by hand, held there; `null` hands the status back to the facts. |
| `tier` | `{"tier", "reason"}` holds the work at a tier over its score; `null` lets the score decide. |
| `collection` | The collection it is in, by id or exact title; `null` takes it out. |
| `plan` | The day in the plan it is meant to go out on, `YYYY-MM-DD`, for a work with no day of its own; planning again moves the slot, `null` takes it off (v0.186). |
| `current` | `[{"role", "version"}]`, the version by id or revision: the work's current version for a draft role, the role's main one otherwise. |
| `cover` | The picture that is its cover, from the ones the work has: an attached file by id, or a file of its folder by its place there (`covers/final.png`), its whole path, or its name when only one is so called. The card shows both pictures; the cover it replaces stays a candidate (v0.250). |
| `file` | The work's finished file, from the files of its folder and named as `cover` is (v1.23): the video just rendered, the track sung again. The card shows the file it was and the one it would be. When the kind has a length, it is set to the file's, so what is cut from the work is held to the new one; the publications made from it and their build then say what is out of date. |
| `cuts` | The stretches it is cut from, as an object (v0.250): `{"revise": [{"cut", "starts_at"?, "ends_at"?, "lines"?, "label"?}]}` corrects stretches it has, each by its id or number from `work` and only in what is said; `{"replace": [...]}` puts these in place of the whole splice; `{"add": [...]}`, or a plain list, adds after the last. |
| `from` | The work it is made from instead of the one it was (v1.22) - a short cut from the new clip. Its stretches go along at the same seconds, and one past the new source's end refuses the call; `cuts`, as a list or as `replace`, says them anew. The link and the splice are one change, and one undo takes both back. |

Each change is read against the work as it is. The card shows it as it is and
as it would become - *Stage: halfway / working draft → almost ready /
polishing* - with a box beside it.
**Apply the package** keeps every change; untick some to keep the rest, and
the rest of the package is kept whole either way. Each change is written by
the same edit a hand makes on the card, and the whole package is one gesture:
one **Undo** takes it all back. Marks and tags are a change, not a list: they
are applied to the work as it stands when you keep the card, so a mark you
raised after the card arrived stays.

What already stands is dropped without a word: a mark already raised, the
stage it is at. When nothing is left, the call is refused as nothing to
change. A word the space does not have is left out, and the card and the answer
both say why. That covers a mark, stage, status, tier, collection, role,
version, picture or stretch it does not know. It also covers a status kilna sets itself from the
facts (*scored*, *released*) and a tier with no reason. The rest of the call
is still proposed. A day in the plan for a work that already has a day of its
own - a release with a day - is left out the same way.

Since v0.186 a new work is made with these too: they are read against the
work as it will stand the moment it is made, so the first stage or the kind's
starting status is no change. Refused on a new work are `current` - it has no
version yet to stand for a role - `cover`, `file`, and `cuts` as an object: it has no
pictures and no stretches yet.

A corrected stretch is held to the length of its source, as a hand's edit is:
one past its end refuses the call. A splice replaced keeps the stretches that
stand at the same places - moved, not made anew - and sends the rest to the
trash. A cover picked from the folder is recorded where it lies, never copied.

Over many works these go through `propose_batch` - "mark these twelve songs
for shorts" is one card. A work already as the item says is passed over, and
the answer names it under `passed_over`; when every work is, nothing is
proposed. See
[ADR 0105](https://github.com/lacodda/kilna/blob/main/docs/adr/0105-a-package-changes-a-works-properties.md).

### Making a work from another

Since v0.186, `propose_work` without `work` makes a new work from another -
a short from its clip, a clip or an audio from its song - as
the card's [*Make … from this*](/kilna/guides/made-from/#making-a-work-from-another)
makes it:

| Argument | What it does |
|---|---|
| `from` | The work it is made from, by id or exact title, or `{"work", "role"}` - `role` is `donor`, or `lab` for an experiment, and may be left out. The new work takes the fields its kind shares, its kind's numbered title unless `title` names one, the link, and the release its kind goes out through. |
| `cuts` | `[{"starts_at", "ends_at", "label"?, "source"?}]`: the stretches of the source it is cut from, in seconds on the source, spliced in that order after any it has. Since v1.36 `lines` says them by what is sung instead: the number of a line from `timing`, or the first and the last, as `[3, 6]`; an end said in seconds beside it is taken as said. |
| `idea`, `ideas` | An idea for its cover, or a list, in the shape `propose_cover` takes. |
| `plan` | Its day in the plan, as above. |

A `releases` entry of the kind the work goes out through fills the release
that making plans - its day and what it goes out as - rather than planning a
second: a work has one release. `cuts` also go on a work that is there: they
are of the one work it was made from, or, for a work made from several, of
the `source` each stretch names. A stretch past the end of a source whose
length is known is refused, as it is by hand.

Since v1.37 an experiment is made `from` the work it reworks, as **Make an
experiment from this** makes it: it is linked to that work by the lab, called by its
title unless `title` names another, and the work's newest text in the role the
lab keeps trials in becomes its first trial, in the series the package's own
`trials` open with. A kind of work no experiment reworks is refused.

The card names what the work is made from, lists the stretches and the ideas,
and the changes with their boxes. One click makes it all, and one **Undo**
takes it all back. When the card is kept, the source must still be in the
space and each stretch still of it.

A month of shorts of one clip is one `propose_batch` call: each item a
`propose_work` with `from`, kept in order, so each short is numbered after
the one kept before it. See
[ADR 0106](https://github.com/lacodda/kilna/blob/main/docs/adr/0106-a-package-makes-a-work-from-another.md).

An applied proposal stays marked in the chat — *Inserted*, *Scored*,
*Created*, with a link to the work a package made — and cannot be applied
twice. When a chat holds more than one unapplied proposal, **Apply all**
takes them in order, and stops at the first that cannot be applied, saying
which. Every application is written as the same operations you would
write by hand, so undo takes each back on its own.

Each proposal leaves a line in the [history](/kilna/guides/the-history/) —
*Claude Code proposed a version for "Harbour lights"*, *Claude Code
proposed a new work, "Winter road"* — and a line under the bell while it
waits for an answer, in whichever space it is, which opens the chat it went
into.

This is the rule the assistant panel has followed since v0.28, applied to an
assistant outside the window: it proposes, you apply. See
[ADR 0016](https://github.com/lacodda/kilna/blob/main/docs/adr/0016-an-agent-outside-the-window-proposes-too.md);
for packages and the mark,
[ADR 0018](https://github.com/lacodda/kilna/blob/main/docs/adr/0018-a-proposal-is-applied-by-the-application-and-marked.md);
for storyboards and what replacing one means,
[ADR 0022](https://github.com/lacodda/kilna/blob/main/docs/adr/0022-a-storyboard-is-proposed-whole-and-replaced-by-number.md).

### Changing the profile

The profile is the person's [document](/kilna/reference/profile-document/):
its kinds and statuses, marks, stages, fields, the vibe's words, the skills
with their methods, the rhythm's hours. `propose_profile` changes pieces of
it, each named by a path, without sending the rest:

```json
{
  "changes": [
    { "path": "prompts/critique/method", "value": "# Lyrics critic\n\nRead every line aloud first." },
    { "path": "rhythm/hours", "value": [{ "time": "10:00" }, { "days": ["sat"], "time": "08:00" }] },
    { "path": "marks/live-take", "value": { "label": { "en": "Live take" }, "colour": "info", "icon": "mic" } },
    { "path": "marks/redraw-cover", "value": null }
  ]
}
```

- **The value is the whole piece.** `profile` with the same path shows the
  piece as it is; send it back changed. `null` takes the piece out. An entry
  new to a list goes at its end, with the key its path names.
- **Every step above the piece must be there.** A path that names nothing is
  refused with what is there instead; a key that disagrees with its path is
  refused.
- **Checked as the editor checks.** If what the changes make is not a
  profile, breaks one of the profile's rules (two stages on one stop, two
  hours for the same days), or holds something the profile has no place for,
  the call is refused and says where.
- **Kept as one edit.** The card shows each piece as it is and as it would
  become, line by line. The person keeps it whole or change by change, as
  one edit of the profile that one undo takes back.
- **A piece changed meanwhile refuses the card.** If the piece has changed in
  the window since it was proposed, keeping the card would undo that change,
  so the card is refused and names the piece. Read it again and propose anew.

`proposals` lists a profile card's `changes` by path, each with whether it
was kept. The decision is
[ADR 0107](https://github.com/lacodda/kilna/blob/main/docs/adr/0107-an-agent-proposes-changes-to-the-profile.md).

## Many proposals at once

An agent that goes over many works in one pass - a note on each of twenty
songs, a score for each of a month's - gives its proposals to
`propose_batch` (since v0.184) rather than calling each tool on its own:
`items`, each `{tool, args}` - a `propose_*` tool and the arguments it takes,
as they would be given to it - and an optional `note`. Each item is read and
refused exactly as that call alone would be, and the whole lands as **one
card** in the chat named after the client, on no work, instead of a card in
a chat per work. When any item is refused nothing lands, and the answer
names every refused item by its place in the list, from 1 - a batch arrives
whole or not at all. At most 500 items; an item is never a read, a record or
another batch, and an item that names another `space` than the batch's is
refused.

The card counts the items by kind across the top, lists them by work - each
work once, its items under it, the items on no work together - and has a
box beside each item and each work. **Keep all** keeps every item;
unticking some keeps the rest, and the ones left out are turned down with
it. Whatever is kept is **one gesture**: one line in the
[history](/kilna/guides/the-history/), and one **Undo** - the toast's or
`Ctrl+Z` - takes back every item kept, on every work. Each item lands as
its own tool's proposal would have in the chat on its work: a version not
current, a score judged by the agent, a note on its work or on nothing.
`proposals` reads back what became of the batch, item by item. See
[ADR 0104](https://github.com/lacodda/kilna/blob/main/docs/adr/0104-many-proposals-land-as-one-card.md).

### Refused before it is proposed

Since v1.22 a proposal is read as keeping it would read it before it lands in
a chat. One the person could not keep is refused in the answer, with
everything that is wrong with it, and nothing waits: "Proposed" means it can be
kept as the space stands. It is read again when it is kept, since the space
may have moved. See
[ADR 0180](https://github.com/lacodda/kilna/blob/main/docs/adr/0180-a-proposal-that-could-not-be-kept-is-refused-at-once.md).

## Reading for a script

A script that uploads a month of releases, or reads every lyric of a space
to count its rhymes, reads kilna through this server, never through its
database. The database's shape is kilna's to change: a script that read
its tables broke with each release that moved a column, and repeated
kilna's own rules - the usual hour, the work's folder, its finished file -
until they drifted apart.

- **`outgoing`** reads a span of days as the steps the window's *Put out
  by hand* shows: each release with the file its place is handed, the
  cover, the folder, every field it goes out under and its `meta` - the
  playlists among it, a list of their names since v0.251 - the door's label and the `links` an address of it
  looks like, and its moment: `date`, `time`, `time_zone`, `offset`, and
  `at`, the instant in UTC. What is out already, or lacks its file, comes in
  `skipped` with why. `month: "2027-07"` reads a month; `from` and `to` any
  span; `door` and `works` narrow it. `every: true` reads every release of
  the space - out or not, with a day or without - for a script that links a
  channel's videos to their releases or checks their texts against it.
- **`texts`** reads the texts of many works in one call - every song's
  lyrics, say - a page of works at a time.
- **`text`** with only `version` reads a text by the id a script kept.

What a script hands back goes through the same tools an agent uses:
`record_release` and `record_analytics` for what happened outside kilna,
`propose_*` for what the person keeps. The decision is
[ADR 0108](https://github.com/lacodda/kilna/blob/main/docs/adr/0108-a-script-reads-kilna-through-its-server.md).

## What an agent can record

Some of what a space holds is not made by anyone: the link a platform gave
back for a video put up there, the day it went out, the numbers the platform
counted. An agent that put the videos up, or read the numbers, **records**
it (since v0.183). A record is not a proposal - there is nothing to judge,
and kilna checks the fact itself - so it is written at once, as the
person's own mark or import would be, and the window shows it as it lands.

| Tool | What it records |
| --- | --- |
| `record_release` | Releases as they went out on their platforms: `releases`, each `{release or work, url, out_on?, door?}` - `release` by id, or `work` (an id or exact title) for the work it is the release of - or `file`, the path of a JSON file holding the same list, as a script that put the videos up wrote it, so no link is retyped. The link is held to the patterns of the release's place, with or without `https://`, and kept with it; a link of another place the work goes out at moves the release there, and a link of no such place - or a place's address with nothing after it - is refused. With `out_on` (`YYYY-MM-DD`) the release is marked out on that day, the mark a person makes: its line in the history, the bank's items its work takes used on the day, a song's premiere tail moved to what opens it now, the work and what it was made from restated. Without it only the link is kept - the video is booked there and not out yet - and the window marks it out when its moment comes. A release already out takes a new link and, since v0.250, the day it truly went out: an `out_on` other than the one kept sets it right, and its day on the calendar, the tails its premiere gives and the bank items used on that day move with it (`redated`). For that, or for a release whose link is kept already, `url` can be left out; a release with neither a link nor the mark needs one. A different place for it is refused. Since v0.249 `availability` says who can still see one that is out - `open`, `unlisted`, `private` or `deleted` - with `since` (a day, today unless given) and `reason`; `url` can then be left out. It is told the same way, so an agent that closed a video on its platform keeps that here; kilna changes nothing there. Each release is checked on its own: the answer lists what was recorded (`out`, `linked`, `redated`, `availability` or `unchanged`) and what was `refused`, by its place in the list and with the reason, and the rest lands. |
| `record_analytics` | A platform's numbers: `file`, the path of the CSV YouTube Studio exports in its advanced mode, read exactly as **Import numbers** reads it - each row matched to a release by the video's id in the release's link, else by its exact title, and its numbers kept on that release beside the earlier readings. The answer says how many were kept, how many rows were matched by id and by title, and lists the rows nothing was found for. |

A call is one gesture: one line in the [history](/kilna/guides/the-history/)
names the client - *Claude Code recorded 3 releases as they stand on their
platforms* - and one **Undo** in kilna takes the whole call back, a link
recorded with a mark included. A call where everything already stood so
changes nothing and leaves no line. See
[ADR 0103](https://github.com/lacodda/kilna/blob/main/docs/adr/0103-an-agent-records-what-happened-outside-kilna.md).

## A session, end to end

```
> Use kilna: what is the weakest scored song, and what would you change?

  workspace  → seven axes, tiers HOLD / PIC / CLIP …
  catalogue  → 207 works; "Harbour lights" scored 54, tier HOLD
  text       → the current lyrics
  scores     → 54: hook 5, lyrics 6 …

  The chorus repeats its first line; here is a version with a turn in it.

  propose_version → "Proposed a `lyrics` version for “Harbour lights”.
                     It is in the chat on the work, waiting to be inserted — or not."
```

In kilna: the bell shows one new line, the work's chat *Claude Code* holds
the text with **Insert as version** under it. Insert, or don't.

A new song, whole:

```
> Use kilna: make a song from this idea — lyrics, a style prompt, the premise
  on the card, and your score.

  workspace     → kinds song / video / audio / short; fields bpm, key, …, premise
  propose_work  → "Proposed a new work — “Winter road”, 2 versions (lyrics, style),
                   fields premise, a score on 7 axes. It waits in the chat named
                   after you; one click creates it with everything in it."
```

In kilna: the assistant's button in the title bar opens the chat *Claude Code*
with the whole package rendered — the lyrics in a monospace block, the
style prompt, the premise, the marks — and **Create the work** under it.
One click, and the song is on the catalogue with its lyrics current, its
premise on the overview, its score in the history judged by *Claude Code*.

## What the answers look like

The two sessions above are told in short. These are the answers themselves,
word for word, taken from this build on the [demo stand](/kilna/guides/spaces/)
each time the site is built - so they are what the version you are reading
about says, not what an earlier one did.

`catalogue` - the works, here the first two songs:

<!-- transcript: mcp catalogue {"kind":"song","limit":2} -->
```json
{
  "has_more": true,
  "limit": 2,
  "offset": 0,
  "total": 5,
  "works": [
    {
      "id": "db21bd54-274b-4ee0-82e7-bc40b22ba5e9",
      "kind": "song",
      "released": 0,
      "repeats": null,
      "scheduled": 2,
      "scored_at": "2026-11-24T22:06:16.688Z",
      "stage": 100,
      "stale": true,
      "status": "scheduled",
      "tier": "picture",
      "tier_pinned": false,
      "title": "Paper Lanterns",
      "total": 70.0,
      "updated_at": "2026-11-24T22:06:17.284Z",
      "vibe": null
    },
    {
      "id": "b6c1d38d-f83c-4d18-bc87-73039a6452c1",
      "kind": "song",
      "released": 0,
      "repeats": null,
      "scheduled": 0,
      "scored_at": null,
      "stage": 0,
      "stale": false,
      "status": "draft",
      "tier": null,
      "tier_pinned": false,
      "title": "A song about the lift",
      "total": null,
      "updated_at": "2026-11-24T22:06:17.024Z",
      "vibe": null
    }
  ]
}
```

`work` - one of them, whole:

<!-- transcript: mcp work {"work":"Paper Lanterns"} lines=48 -->
```json
{
  "cover": null,
  "created_at": "2026-11-24T22:06:16.581Z",
  "derived": [
    {
      "kind": "audio",
      "role": "donor",
      "status": "scheduled",
      "title": "Paper Lanterns (audio)",
      "work": "a0ea1c73-cf87-4542-b23f-97a35c4f9462"
    },
    {
      "kind": "video",
      "role": "donor",
      "status": "scheduled",
      "title": "Paper Lanterns (video)",
      "work": "3d0f5f94-89a1-4af3-8021-67ed21494a75"
    }
  ],
  "frame": null,
  "id": "db21bd54-274b-4ee0-82e7-bc40b22ba5e9",
  "kind": "song",
  "latest_score": {
    "axes": {
      "emotion": 7.0,
      "hook": 7.0,
      "lyrics": 7.0,
      "originality": 7.0,
      "production": 7.0,
      "visual": 7.0
    },
    "id": "bd4cd981-0ace-4808-865b-5ffa68829470",
    "note": "A demo score: every axis a little above the middle.",
    "rater": null,
    "revision": 2,
    "scored_at": "2026-11-24T22:06:16.688Z",
    "tier": "picture",
    "total": 70.0,
    "version_id": "c661dc5d-1947-4d68-8cdd-645a8d4411ab",
    "work_id": "db21bd54-274b-4ee0-82e7-bc40b22ba5e9"
  },
  "marks": [],
  "meta": {},
  "notes": 0,
  "publications": {
    "basis": {
      "day": "2026-11-27",
      "kind": "video",
… 88 more lines
```

`scores` - how it was judged, snapshot by snapshot:

<!-- transcript: mcp scores {"work":"Paper Lanterns"} lines=36 -->
```json
[
  {
    "id": "bd4cd981-0ace-4808-865b-5ffa68829470",
    "work_id": "db21bd54-274b-4ee0-82e7-bc40b22ba5e9",
    "version_id": "c661dc5d-1947-4d68-8cdd-645a8d4411ab",
    "axes": {
      "emotion": 7.0,
      "hook": 7.0,
      "lyrics": 7.0,
      "originality": 7.0,
      "production": 7.0,
      "visual": 7.0
    },
    "total": 70.0,
    "tier": "picture",
    "note": "A demo score: every axis a little above the middle.",
    "rater": null,
    "scored_at": "2026-11-24T22:06:16.688Z",
    "revision": 2
  }
]
```

And a proposal: nothing is written, and the answer says where it waits.

<!-- transcript: mcp propose_note {"title":"A line for the bridge","body":"The harbour keeps its lights on for no one in particular."} -->
```text
Proposed a note; it waits in the chat named after you.
```

## A video from a song, end to end

The storyboard of a video is rows the agent can propose like anything
else. The whole road, from the song to a board ready for the generators:

```
> Use kilna: make a video for "Winter road" — plot, context, and a storyboard
  with prompts for every scene.

  workspace       → kind video: roles plot / context / style, shot types wide,
                    medium, close, detail, insert, title; blocks still, motion, negative
  work            → "Winter road", song, lyrics current
  text            → the lyrics

  propose_work    → "Proposed a new work — “Winter road — the clip”, 2 versions
                     (plot, context), 6 scenes. It waits in the chat named after you;
                     one click creates it with everything in it."
```

In kilna: **Create the work** — and the video is on the catalogue with its
plot and its context current, and six scenes on the **Scenes** tab, each
with its seconds, its kind of shot and a still-frame prompt to copy. Then
link it to the song on the **Links** tab as *made from*, or ask the agent
to do it in the same breath.

The same package can plan how it ships. An agent that has just written the
board is the one that knows what the description should say, so making it
propose that separately would be a second round trip for one half of one
thought:

```
> Use kilna: …and plan it as a YouTube release on the 2nd, with a title,
  a description and tags.

  propose_work    → "Proposed a new work — “Winter road — the clip”, 2 versions
                     (plot, context), 6 scenes, 1 release (youtube)."
```

Applying it plans the release with its boxes already filled — see [what a
release goes out as](/kilna/guides/planning-a-release/#what-a-release-goes-out-as).

The board is not final on the first pass. A second round works on the
existing work:

```
> Use kilna: the chorus scenes of "Winter road — the clip" are too static —
  redo the board with more close-ups, and time it to the lyrics.

  scenes          → the six scenes as they stand
  text (context)  → the hero, the palette, the lens
  text (plot)     → the plot

  propose_scenes  → "Proposed a storyboard of 8 scenes to replace the 6 on the
                     board of “Winter road — the clip”. It waits in the chat on
                     the work; one click replaces the board."
```

In kilna: the chat on the video shows the new board as a table, every
prompt block under it, and **Replace the board** with a line saying what
that does. One click: scenes 1–6 are rewritten in place, 7 and 8 are
created. Had the new board been shorter, the scenes beyond it would be in
the trash, and undo walks the whole thing back a scene at a time. To grow
the board instead of redoing it, the agent leaves `change` out and the
scenes go after the last; to rewrite the prompts of scenes 3 and 4 and
nothing else, it sends those two with their numbers and `change: revise`.

The plot and the context are versions, so they take the usual road:
`propose_version` in the `plot` or `context` role, **Insert as version**
on the Versions tab. There is no separate tool for them — a video's plot
is a body with revisions like a lyric.

## Protocol

JSON-RPC 2.0, one message per line, protocol version `2024-11-05`. The
server answers `initialize`, `ping`, `tools/list`, `tools/call`,
`prompts/list` and `prompts/get`; a
notification gets no answer, an unknown method gets a `-32601` error, and a
tool that fails answers *inside* the result with `isError` so the agent
reads the reason. Nothing but protocol goes to stdout; diagnostics go to
stderr.

**Prompts** (v0.127): every skill of the profile is a prompt by its key - a
slash command in the clients that offer them - with one optional argument,
`work`. Got with a work, it is the skill's method followed by its message
filled from that work, as a button would send it; without one, or for a
skill that is a method only, the method and how to apply it - which work to
read and which `propose_*` tool to answer through.

Since v0.181 a prompt lists the arguments its message reads, each optional,
in this order: `work`; `version` for a skill about one version; `against` for
one about two (v1.38), the version it is held against; `scene` (an
id, or the scene's number on the board from 1) for a skill about a scene;
`selection` for one about words picked out of the text; `styles`; `today`
for a skill about the week; and last `space`, the space to read from. A
scene the work does not have is refused with `-32602` rather than written
about as a hole. `prompts/list` names the space it was listed from in
`_meta` - `kilna/space`, and the others in `kilna/spaces` - so a client that
shows the list can say whose skills they are.

In Claude Code a skill is `/mcp__kilna__critique`, and what follows it goes to
the arguments in that order. Claude Code splits it on spaces and drops the
words no argument is left for, so a title of several words arrives in pieces.
Since v1.37 kilna puts them back together: the longest run of words that is a
title in the space is the work, and what follows it is the next argument. When
the words may be the beginning of a longer title, kilna says so instead of
guessing. In quotes a title arrives whole, and `""` leaves an argument out:

```text
/mcp__kilna__critique Harbour lights
/mcp__kilna__prompts "Harbour lights (clip)" "" 3
```
