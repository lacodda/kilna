import type { TFunction } from 'i18next'
import type { DeletionName, HitAbout, JournalEntry, ProfileConfig } from '@/lib/api/types'
import { formatDay, formatTotal } from '@/lib/format'
import { allOf, labelOf, vocabularyOf } from '@/lib/useProfile'

/*
 * The profile's words for the keys the record keeps (v0.198).
 *
 * The record names a status, a role, a door or a tier by its key - `scored`,
 * `lyrics`, `short` - and a screen that printed the key made the history read
 * "is released now - it was scheduled" and the trash "lyrics 13", while the
 * card beside them said "Released", "Lyrics", "Short". Every screen that says
 * a key says it through here, so a word the profile changes is changed
 * everywhere at once and a key the profile no longer knows still shows as
 * itself rather than as nothing.
 */

/** A status in the words of the work's kind, or of any kind when the work's
 *  kind is not known - the history keeps a status without its work's kind. */
function statusWord(config: ProfileConfig, key: string, kind?: string): string {
  const own = kind === undefined ? [] : vocabularyOf(config, kind).statuses
  return own.some((status) => status.key === key)
    ? labelOf(own, key)
    : labelOf(allOf(config, 'statuses'), key)
}

/** A draft by its role and revision: "Lyrics v2", and its name when it has one. */
function draftWord(
  config: ProfileConfig,
  role: string,
  revision: number,
  label: string | null,
): string {
  const named = `${labelOf(allOf(config, 'version_roles'), role)} v${revision}`
  return label === null ? named : `${named} · ${label}`
}

/** A door a work goes out through: "Short", not `short`. */
function doorWord(config: ProfileConfig, key: string): string {
  return labelOf(allOf(config, 'release_kinds'), key)
}

/** A tier: "Clip", not `clip`. */
function tierWord(config: ProfileConfig, key: string): string {
  return labelOf(allOf(config, 'tiers'), key)
}

/** A kind of note or card: "Phrase", not `phrase`. */
function noteKindWord(config: ProfileConfig, key: string): string {
  return labelOf(config.note_kinds ?? [], key)
}

/** Where a palette hit came from, in words. */
export function hitWords(about: HitAbout, config: ProfileConfig, t: TFunction): string {
  switch (about.type) {
    case 'work':
      // A work opened lately is known by its name alone: nothing to say.
      return [
        about.kind === '' ? '' : labelOf(config.work_kinds, about.kind),
        about.status === '' ? '' : statusWord(config, about.status, about.kind),
      ]
        .filter((word) => word !== '')
        .join(' · ')
    case 'version':
      return draftWord(config, about.role, about.revision, about.label)
    case 'note':
      return noteKindWord(config, about.kind)
    case 'message':
      return t(about.role === 'user' ? 'search.said.user' : 'search.said.assistant')
    case 'comment':
      // A channel is free text a person typed: it is its own word.
      return about.author === null ? about.channel : `${about.channel} · ${about.author}`
    case 'fact':
      return `${noteKindWord(config, about.card_kind)} · ${about.card_title}`
    case 'term':
      return [
        t(`register.kinds.${about.kind}`),
        about.strictness === null
          ? t('register.notSpent')
          : t(`register.strictnesses.${about.strictness}`),
      ].join(' · ')
  }
}

/** What a trashed entry named by the profile's keys is called, in words. */
export function deletionWords(name: DeletionName, config: ProfileConfig, t: TFunction): string {
  switch (name.type) {
    case 'version':
      return draftWord(config, name.role, name.revision, name.label)
    case 'score':
      return name.tier === null
        ? formatTotal(name.total)
        : `${tierWord(config, name.tier)} · ${formatTotal(name.total)}`
    case 'release':
      return doorWord(config, name.kind)
    case 'scene':
      return name.section === null
        ? t('scenes.frameOfScene', { number: name.position })
        : `${t('scenes.frameOfScene', { number: name.position })} · ${name.section}`
  }
}

/** A day the record keeps as `2026-12-01`, which a sentence says as a date. */
const DAY = /^\d{4}-\d{2}-\d{2}$/

/** The params that hold a day. Not every value of that shape: a work may be
 *  called by one. */
const DAYS = new Set(['date', 'day', 'from', 'to'])

/** The params a line's sentence lists, as keys, and the word each one is. */
const KEYED: Record<string, (config: ProfileConfig, key: string) => string> = {
  'work.status:to': statusWord,
  'work.status:from': statusWord,
  'work.restated:to': statusWord,
  'work.restated:from': statusWord,
  'work.statusBatch:to': statusWord,
  'version.created:role': (config, key) => labelOf(allOf(config, 'version_roles'), key),
  'release.created:kind': doorWord,
  'release.released:kind': doorWord,
  'release.unreleased:kind': doorWord,
  'release.opened:kind': doorWord,
  'release.unlisted:kind': doorWord,
  'release.closed:kind': doorWord,
  'release.takenDown:kind': doorWord,
  'tier.pinned:tier': tierWord,
}

/**
 * A line's values in words: the keys a sentence lists said as the profile
 * says them, and a day said as a date. The entry keeps its keys - a line
 * written under one profile's words reads in the next one's.
 */
export function wordedParams(entry: JournalEntry, config: ProfileConfig): JournalEntry['params'] {
  const params: JournalEntry['params'] = { ...entry.params }
  for (const [name, value] of Object.entries(params)) {
    if (typeof value !== 'string') continue
    const word = KEYED[`${entry.action}:${name}`]
    if (word !== undefined) params[name] = word(config, value)
    else if (DAYS.has(name) && DAY.test(value)) params[name] = formatDay(value)
  }
  return params
}
