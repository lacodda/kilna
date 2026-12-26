# 0215 - A field names the form a text is written in

Date: 2026-12-26
Status: Accepted

## Context

Poetry had a field *Form*, a line of text. A person wrote "villanelle" in it, and
that word was all an assistant ever got of the nineteen lines, the two that come
back and the two rhymes. It wrote from what it remembered, and each run remembered
something else. A newsletter's format - a digest, one thought - was not written
down anywhere.

kilna has a place where the words of a craft are kept, described, corrected,
shared in packs and found again: the style dictionary. It held what a picture is
built from and what a sound is written in, and nothing about how a text is built.

## Decision

**The dictionary holds rules.** A type of the new form `rules` keeps entries that
are words alone: how a text is built and what makes it work. They stand in a
branch of their own, *Text*, and no picture is ever offered one.

**A field names an entry.** A field of the type `rules` says in `of` which type it
chooses from. Poetry ships eleven forms and metres for its *Form*, Newsletter six
formats for a new *Format*.

**The name is stored, not an id.** A field's value is read in many places - the
header, the catalogue, an export, an agent's answer, a comparison of releases -
and a name says the same in all of them, with no lookup to forget. It is matched
to the entry by its name or by the word it ships with in any language, the case
and the punctuation aside, so what poems said before v1.40 found their entries by
itself. An entry renamed is renamed in the works that name it.

- A word the dictionary does not have is kept as typed. A form of one's own need
  not be an entry, and the card says plainly that the assistant gets the word alone.

**The rules go with every action on the work**, as the author's anchors do, and
once: into the order a writer works from, or after the action's own words where
the action does not read the order. A placeholder would have had to be added to
each template, and an action somebody wrote themselves would never have had it.

**The card shows what the assistant is told.** Under the fields stand the entry's
line for a person and the rules as they are sent.

## Consequences

- One text to correct when the assistant gets a form wrong, in every space's own
  dictionary; the shipped wording stays a button away.
- The rules are English, as everything sent to a model is; the line beside the
  name is in the window's language.
- A request about a villanelle is some seventy words longer.
- A craft of one's own can have the same with two entries in its document: a type
  of the form `rules`, and a field that names it.
