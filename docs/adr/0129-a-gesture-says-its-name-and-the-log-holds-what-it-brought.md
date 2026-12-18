# 0129 - A gesture says its name, and the log holds what it brought

Date: 2026-12-18
Status: Accepted. Amends ADR 0082 (how a gesture's undo is said) and ADR
0081 (a brought work is replayed).

## Context

Three things were left over from v0.113 and v0.114.

An undo of a gesture was worded by its newest operation and a count:
keeping an assistant's package read "Taken back: adding a scene, and 3 more
with it". The person asked for one thing - keep the package - and was told
about its last part.

`work.bring` and `work.clone` were the two creations a replay could not
make again (ADR 0081). A clone minted fresh ids for its scenes and links, so
a second run made different rows. A brought work's rows were named by its
parcel, which only the file it came from held.

A page's front matter put every value in double quotes and escaped only the
quotes. `bpm: "96"` read as a text, a backslash in a title read as an
escape, and a field of several lines broke the block, so Obsidian showed the
page with no properties at all.

## Decision

1. **A gesture can say what it is.** `db::unit::named(conn, name, work)`
   opens a unit as `atomically` does and names the gesture, when it is the
   outermost unit. The name is the key of a sentence under `undo.gesture` -
   `keepProposal`, "keeping the assistant's proposal". When one operation of
   the gesture already says the whole of it and only carries a smaller step
   along - moving files, which also moves the finished file - the name is
   that operation's kind, and the sentence is the kind's. A value only known
   on the way is added with `describe`. The name is kept in a table of its
   own, `gesture`, beside the log: it is written before the outermost unit
   commits, and only when the gesture recorded an operation. The log stays
   what a replay reads. Undo says a named gesture by its name, with no
   count (`Undoable.whole`), and an unnamed one as before. A gate holds that
   every name the code gives has its sentence, and that no sentence is left
   over.

2. **A clone draws its rows' ids from the new work's.** Each scene, link and
   picture of the copy takes a uuid v5 of the new work's id and the row it
   copies, and the work's moment. The operation says so with `ids: drawn`,
   and a replay clones again under the same ids.

3. **A brought work carries its parcel in its operation, as it landed.**
   That includes the defaults and the code a text from outside was given here.
   A replay lands that parcel with no files, as it leaves out every attached
   file. Landing no longer writes history itself: the gesture says the work's
   restated status. A clone or a bring logged before v0.230 has neither, and
   a replay reports it as a kind it cannot replay instead of guessing.

4. **Front matter is YAML as a parser reads it (format 9).** A number, a yes
   or no and a list are written as themselves. A text is bare when nothing
   could read it otherwise, and in double quotes with every escape when
   something could. A text of several lines is a literal block under its key.
   A card's aliases are a list. The reader of a page from outside reads the
   same forms back, and folded blocks too.

## Consequences

- The undo sentences of 25 gestures are new, in both locales. An operation
  kind that names a gesture must be one undo takes back.
- A brought work's operation is as large as its parcel without the files:
  its texts in full. The log keeps everything already. A thousand-work
  import is a thousand such operations.
- Pages are `format: 9`. Their parcel is unchanged, so a page of format 8
  still comes back.
