import type {
  ChannelDna,
  Composition,
  DnaPhrase,
  LinePhrase,
  LinePick,
  StyleBrick,
} from '@/lib/api/types'

/*
 * A style as a line of phrases (v1.31, ADR 0187), the window's half: what the
 * editor does to the line between reading it off a version and saving it as
 * the next. The words themselves are written by the backend, one writer for
 * the window and an agent. Pure, so it is tested rather than rolled.
 */

/** A phrase as phrases are compared: the backend's `key_of`, as far as two
 *  phrases a person puts in one line need telling apart. */
export const phraseKey = (text: string): string =>
  text
    .toLowerCase()
    .replace(/[-‐‑]/g, ' ')
    .split(/\s+/)
    .map((word) => word.replace(/^[^\p{L}\p{N}/#]+|[^\p{L}\p{N}/#]+$/gu, ''))
    .filter((word) => word !== '')
    .join(' ')

export const pickOf = ({ text, type_key }: LinePhrase): LinePick => ({
  text,
  ...(type_key === undefined ? {} : { type_key }),
})

export const says = (line: readonly LinePick[], text: string): boolean =>
  line.some((pick) => phraseKey(pick.text) === phraseKey(text))

/** The phrase put at the end of the line, or taken out of it. */
export function toggled(line: readonly LinePick[], pick: LinePick): LinePick[] {
  const key = phraseKey(pick.text)
  if (key === '') return [...line]
  const rest = line.filter((one) => phraseKey(one.text) !== key)
  return rest.length < line.length ? rest : [...rest, pick]
}

/** The phrase `by` places nearer the front or the end, as far as there is. */
export function moved(line: readonly LinePick[], text: string, by: number): LinePick[] {
  const from = line.findIndex((one) => phraseKey(one.text) === phraseKey(text))
  const to = from + by
  const next = [...line]
  if (from < 0 || to < 0 || to >= line.length) return next
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}

/** Whether two lines say the same, in the same order. */
export const sameLine = (a: readonly LinePick[], b: readonly LinePick[]): boolean =>
  a.length === b.length &&
  a.every((pick, at) => {
    const other = b[at]
    return (
      other !== undefined &&
      phraseKey(pick.text) === phraseKey(other.text) &&
      pick.type_key === other.type_key
    )
  })

/** What the line gained and lost against the one it was opened as. */
export const against = (
  now: readonly LinePick[],
  before: readonly LinePick[],
): { added: LinePick[]; removed: LinePick[] } => ({
  added: now.filter((pick) => !says(before, pick.text)),
  removed: before.filter((pick) => !says(now, pick.text)),
})

/** Which block each phrase the dictionary lacks was put in: what a version
 *  keeps in its meta, since the words alone do not say. */
export const filedBlocks = (phrases: readonly LinePhrase[]): Record<string, string> =>
  Object.fromEntries(
    phrases.flatMap(({ key, type_key, brick_id }) =>
      type_key !== undefined && brick_id === undefined ? [[key, type_key]] : [],
    ),
  )

/** Where a block takes as many as one likes, a rolled line takes this many
 *  more than it needs. */
const OPEN_END = 2

/**
 * A style by chance, out of the channel's own phrases and nothing else: each
 * block as many as it may take, in the composition's order. A block the
 * channel has no phrase for stays empty, and the editor says so - a phrase
 * from outside would be somebody else's sound. A phrase of the dictionary
 * switched off or let go since is passed by.
 */
export function rolled(
  dna: ChannelDna,
  composition: Composition,
  offered: ReadonlySet<string>,
  random: () => number = Math.random,
): LinePick[] {
  const line: LinePick[] = []
  for (const part of composition.parts) {
    const pool = dna.phrases.filter(
      (one) =>
        one.type_key === part.type && (one.brick_id === undefined || offered.has(one.brick_id)),
    )
    const most = part.max ?? part.min + OPEN_END
    const wanted = part.min + Math.floor(random() * (most - part.min + 1))
    for (let left = wanted; left > 0 && pool.length > 0; left -= 1) {
      const [taken] = pool.splice(Math.floor(random() * pool.length), 1)
      if (taken !== undefined) line.push({ text: taken.phrase, type_key: part.type })
    }
  }
  return line
}

/** A phrase a block offers. */
export interface Offer {
  text: string
  /** The brick it is; null for the owner's own word, said by their songs. */
  brick: StyleBrick | null
  /** How many of the channel's works say it; 0 when it is not the channel's. */
  works: number
}

/**
 * What a block offers: the channel's own first, the most widely said before
 * the rest, then the dictionary in the order it is given.
 */
export function offersOf(
  bricks: readonly StyleBrick[],
  dna: readonly DnaPhrase[],
  typeKey: string,
): Offer[] {
  const own = new Map(dna.filter((one) => one.type_key === typeKey).map((one) => [one.key, one]))
  const offers = bricks.map((brick): Offer => {
    const text = brick.description ?? brick.name
    const said = own.get(phraseKey(text))
    if (said !== undefined) own.delete(said.key)
    return { text, brick, works: said?.works ?? 0 }
  })
  for (const one of own.values()) {
    // One the dictionary has and does not offer - switched off, let go - is
    // not brought back by the songs that said it.
    if (one.brick_id === undefined) offers.push({ text: one.phrase, brick: null, works: one.works })
  }
  return offers.sort((a, b) => b.works - a.works)
}

/**
 * The offers of a block on their shelves (v1.36): the channel's own, then the
 * families of the type in the profile's order, and what is filed under none
 * of them last. Seventy genres in one heap were read to the end or not at all.
 */
export function shelved(
  offers: readonly Offer[],
  families: readonly { key: string }[],
): { key: 'dna' | 'unfiled' | `family:${string}`; offers: Offer[] }[] {
  const known = new Set(families.map((one) => one.key))
  const shelfOf = ({ brick, works }: Offer) => {
    if (works > 0) return 'dna'
    const family = brick?.family
    return family != null && known.has(family) ? (`family:${family}` as const) : 'unfiled'
  }
  const order = [
    'dna' as const,
    ...families.map((one) => `family:${one.key}` as const),
    'unfiled' as const,
  ]
  return order
    .map((key) => ({ key, offers: offers.filter((one) => shelfOf(one) === key) }))
    .filter((shelf) => shelf.offers.length > 0)
}
