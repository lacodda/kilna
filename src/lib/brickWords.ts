import type { BrickContract, Label, PackBrick, ShippedStyle, StyleBrick } from '@/lib/api/types'

/**
 * What a style says, field by field, as two of its versions are read side
 * by side (v0.175): the owner's own words and the words the set or the pack
 * ships for it now. Plain strings, so any two can be compared word by word.
 */
export interface BrickWords {
  name: string
  description: string
  when: string
  explanation: string
  colours: string
  needs: string
  provides: string
  conflicts: string
  facets: string
}

const WORD_FIELDS = [
  'name',
  'description',
  'when',
  'explanation',
  'colours',
  'needs',
  'provides',
  'conflicts',
  'facets',
] as const satisfies readonly (keyof BrickWords)[]

type WordField = (typeof WORD_FIELDS)[number]

type Say = (label: Label | null | undefined) => string

const listed = (items: readonly string[] | undefined): string => (items ?? []).join(', ')

function contractWords(contract: BrickContract | undefined) {
  return {
    needs: listed(contract?.needs),
    provides: listed(contract?.provides),
    conflicts: listed(contract?.conflicts),
  }
}

/** A brick of the space, as its owner has it. */
export function wordsOfBrick(brick: StyleBrick, say: Say): BrickWords {
  return {
    name: brick.label !== null ? say(brick.label) : brick.name,
    description: brick.description ?? '',
    when: brick.when_to_use ?? '',
    explanation: say(brick.explanation),
    colours: listed(brick.colours),
    ...contractWords(brick.contract),
    facets: listed(brick.facets),
  }
}

/** What the set or the pack ships for a brick. */
export function wordsOfShipped(shipped: ShippedStyle, say: Say): BrickWords {
  return {
    name: say(shipped.label),
    description: shipped.description,
    when: shipped.when_to_use ?? '',
    explanation: say(shipped.explanation),
    colours: listed(shipped.colours),
    ...contractWords(shipped.contract),
    facets: listed(shipped.facets),
  }
}

/** A brick as a pack's manifest has it. */
export function wordsOfPackBrick(brick: PackBrick, say: Say): BrickWords {
  return {
    name: say(brick.label),
    description: brick.description,
    when: brick.when ?? '',
    explanation: say(brick.explanation),
    colours: listed(brick.colours),
    needs: listed(brick.needs),
    provides: listed(brick.provides),
    conflicts: listed(brick.conflicts),
    facets: listed(brick.facets),
  }
}

/** The fields the two versions say differently, in the order a style is read. */
export function differing(mine: BrickWords, theirs: BrickWords): WordField[] {
  return WORD_FIELDS.filter((field) => mine[field].trim() !== theirs[field].trim())
}
