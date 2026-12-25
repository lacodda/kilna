# 0193 - A form no ending explains is looked up

Date: 2026-12-25
Status: Accepted

Extends 0044 and 0053.

## Context

Every count of words in kilna - the repeats of a text, the register, the guard
of repeats, the neighbours of a song - groups them by one key, a light stem made
by taking an ending off. Russian does more than add endings: "шёл" is a form of
"идти", "сна" of "сон", "окон" of "окно". In half a billion words of ordinary
text, more than one in twelve had a key the rest of its word did not have. And
the stems that were too short met strangers: "стать" with "статья", "лёд" with
"леди".

## Decision

1. The language pack gets a list of word forms, `lemmas.fst`, from Koziev's
   forms with their lemmas (CC0). It is asked first, the ending after it.
2. It holds only what the light stemmer gets wrong: a form whose light stem is
   not the commonest one of its word. What the list does not know is placed as
   before, and meets the same forms it did.
3. A word whose commonest stem is a stranger's as well - one of the two a noun -
   gets a key of its own, with every form written down.
4. A form of two words belongs to the likelier: how common each word is by the
   forms nobody disputes, a short adjective counted for a twentieth. The line
   around it is not read.
5. Pronouns and the other words kilna passes over are left alone.
6. English has its irregular words written in the code. Other languages have
   neither, and the guide says so.
7. The frequency list is counted again under the new keys. Nothing stored holds
   a key, so nothing is migrated.

## Considered

- *Every form with its lemma*: 2.7 million forms, most of them saying what the
  ending says, and a word apart from its adverb.
- *OpenCorpora's dictionary, or a morphological library over it*: better at
  names, and under a licence that asks the same of what is built on it.
- *Reading the line to tell two words apart*: a model, for a counter that only
  asks to look twice.

## Consequences

- The binary grows by 0.7 MB.
- The register finds "окон" by "окно" without being told; a form listed by hand
  before does no harm.
- Counts may move after the update: words that were apart meet, and some that
  met by mistake part.
