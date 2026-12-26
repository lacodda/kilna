# 0216 - A plugin is told the language in its environment

Date: 2026-12-26
Status: Accepted

## Context

A manifest carries its words by language beside each label (`labels`,
`descriptions`), and since v0.176 a run is handed the window's language. Between
the two stood a plugin that knows many languages, or computes what a setting says:
it had to write out every word in every language it speaks, or show the first one
only. It needs the language at the moment it is asked what it is.

An argument - `--manifest --language ru` - reads well and breaks plugins: one
written before it exists may refuse an argument it does not know, and kilna would
have to ask twice, the second time without it, five seconds later where the plugin
hangs instead.

## Decision

The language is in the plugin's environment as `KILNA_LANGUAGE`, when it is asked
for its manifest and when it runs. A plugin that knows nothing of it answers as it
always did. The words by language stay, and are still the simpler way.

When the window's language changes, kilna asks every plugin again.

The protocol's version stays 1: nothing is required on either side.

## Consequences

- A run says the language twice, in the environment and in its JSON. They are the
  same but where a command names its own: a comment answered in another language.
- The variable is taken away where the window has named no language, so one set in
  the shell kilna was started from is not taken for the window's word.
