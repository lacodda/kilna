import type { StyleBrick, StyleType } from '@/lib/api/types'
import { packOf } from '@/lib/facets'
import { say } from '@/lib/useProfile'

/*
 * How a style is found among the ones a place offers (v1.6): the quick lists
 * and packs and families it is looked for in, the ranked search over what it
 * is called and says, and the styles this machine took last. Pure, so they
 * are tested rather than looked at.
 */

/** Styles of the starter set, listed beside the packs. */
const STARTER = 'pack:'
/** Styles the person made, listed after them. */
const MINE = 'own'

/** Where styles are looked for: a quick list, a pack or a family. */
export type Shelf = 'all' | 'favorite' | 'recent' | 'house' | `from:${string}` | `family:${string}`

export interface ShelfRow {
  shelf: Shelf
  label: string
  count: number
}

/** What the shelves are read against, besides the styles themselves. */
export interface ShelfNeeds {
  types: readonly StyleType[]
  house: ReadonlySet<string>
  recent: readonly string[]
}

const familyOf = (brick: StyleBrick, types: readonly StyleType[]) =>
  types
    .find((type) => type.key === brick.type_key)
    ?.families?.find((one) => one.key === brick.family)

/** Where a style came from: its pack, the starter set, or its author. */
const cameFrom = (brick: StyleBrick): string =>
  packOf(brick) ?? (brick.set_key == null ? MINE : STARTER)

/** Whether a style stands on a shelf. */
export function onShelf(brick: StyleBrick, shelf: Shelf, needs: ShelfNeeds): boolean {
  if (shelf === 'all') return true
  if (shelf === 'favorite') return brick.favorite === true
  if (shelf === 'recent') return needs.recent.includes(brick.id)
  if (shelf === 'house') return needs.house.has(brick.id)
  if (shelf.startsWith('from:')) return cameFrom(brick) === shelf.slice('from:'.length)
  return `family:${brick.type_key}/${brick.family ?? ''}` === shelf
}

/**
 * The packs and the families the styles are filed under, each with how many
 * of them it holds. A pack that filed its styles under a family of its own is
 * one shelf and not two of the same name: the family is left out.
 */
export function shelvesOf(
  bricks: readonly StyleBrick[],
  types: readonly StyleType[],
  words: { starter: string; mine: string },
): { packs: ShelfRow[]; families: ShelfRow[] } {
  const packs = new Map<string, ShelfRow>()
  const families = new Map<string, ShelfRow & { from: Set<string> }>()
  for (const brick of bricks) {
    const from = cameFrom(brick)
    const family = familyOf(brick, types)
    const pack = packs.get(from)
    if (pack === undefined) {
      const label =
        from === STARTER
          ? words.starter
          : from === MINE
            ? words.mine
            : family === undefined
              ? from.slice('pack:'.length)
              : say(family.label)
      packs.set(from, { shelf: `from:${from}`, label, count: 1 })
    } else pack.count += 1
    if (family === undefined) continue
    const key = `${brick.type_key}/${family.key}`
    const held = families.get(key)
    if (held === undefined) {
      families.set(key, {
        shelf: `family:${key}`,
        label: say(family.label),
        count: 1,
        from: new Set([from]),
      })
    } else {
      held.count += 1
      held.from.add(from)
    }
  }
  const place = (row: ShelfRow) =>
    row.shelf === `from:${STARTER}` ? 0 : row.shelf === `from:${MINE}` ? 2 : 1
  return {
    packs: [...packs.values()].sort(
      (a, b) => place(a) - place(b) || a.label.localeCompare(b.label),
    ),
    families: [...families.values()]
      .filter(({ from, label, count }) => {
        const [only] = from
        const pack = from.size === 1 && only !== undefined ? packs.get(only) : undefined
        return pack === undefined || pack.label !== label || pack.count !== count
      })
      .map(({ shelf, label, count }) => ({ shelf, label, count })),
  }
}

/** Letters compared as a person types them: no case, and `ё` is `е`. */
const plain = (text: string) => text.toLowerCase().replaceAll('ё', 'е')

/** A field's worth when a word of the search stands in it: as its opening,
 *  at the start of one of its words, or anywhere. */
const WORTH = {
  name: [100, 70, 45],
  filed: [40, 40, 25],
  when: [16, 16, 10],
  text: [8, 8, 4],
} as const

function worthOf(field: keyof typeof WORTH, text: string, word: string): number {
  const at = text.indexOf(word)
  if (at === -1) return 0
  const [opening, start, inside] = WORTH[field]
  if (at === 0) return opening
  // Any opening of a word counts, not only the first place the letters stand.
  for (let from = at; from !== -1; from = text.indexOf(word, from + 1)) {
    if (!/[\p{L}\p{N}]/u.test(text[from - 1] ?? ' ')) return start
  }
  return inside
}

/** A name in every language it ships in: a style is asked for by either. */
const everyName = (brick: StyleBrick): string[] => [
  brick.name,
  ...(brick.label === null
    ? []
    : typeof brick.label === 'string'
      ? [brick.label]
      : Object.values(brick.label).filter((one): one is string => typeof one === 'string')),
]

/**
 * How well a style answers a search, zero when it does not: every word has to
 * stand somewhere, and a word in the name is worth more than one in what the
 * style is filed under, and that more than one in its description - the
 * descriptions say what a style never has, too. `filed` gives its family, its
 * type and its facets in the window's words.
 */
export function answersSearch(
  brick: StyleBrick,
  search: string,
  filed: (brick: StyleBrick) => readonly string[],
): number {
  const words = plain(search).split(/\s+/).filter(Boolean)
  if (words.length === 0) return 1
  const fields: [keyof typeof WORTH, string][] = [
    ...everyName(brick).map((one): ['name', string] => ['name', plain(one)]),
    ...filed(brick).map((one): ['filed', string] => ['filed', plain(one)]),
    ['when', plain(brick.when_to_use ?? '')],
    ['text', plain(brick.description ?? '')],
  ]
  let total = 0
  for (const word of words) {
    const best = Math.max(...fields.map(([field, text]) => worthOf(field, text, word)))
    if (best === 0) return 0
    total += best
  }
  return total
}

/** The styles that answer a search, the best first; the ones that answer it
 *  as well as each other keep the order they came in. */
export function ranked(
  bricks: readonly StyleBrick[],
  search: string,
  filed: (brick: StyleBrick) => readonly string[],
): StyleBrick[] {
  if (search.trim() === '') return [...bricks]
  return bricks
    .map((brick) => ({ brick, worth: answersSearch(brick, search, filed) }))
    .filter(({ worth }) => worth > 0)
    .sort((a, b) => b.worth - a.worth)
    .map(({ brick }) => brick)
}

/** The values each axis holds among some styles, with how many hold each. */
export function facetCounts(bricks: readonly StyleBrick[]): Map<string, number> {
  const counts = new Map<string, number>()
  for (const brick of bricks) {
    for (const facet of brick.facets ?? []) counts.set(facet, (counts.get(facet) ?? 0) + 1)
  }
  return counts
}

const RECENT_KEY = 'kilna.styles.recent'

/** How many styles are remembered as taken last. */
const MOST_RECENT = 60

type RecentStore = Pick<Storage, 'getItem' | 'setItem'>

/** The styles this machine took last, the latest first. */
export function recentStyles(store: RecentStore = localStorage): string[] {
  try {
    const kept: unknown = JSON.parse(store.getItem(RECENT_KEY) ?? '[]')
    return Array.isArray(kept) ? kept.filter((one): one is string => typeof one === 'string') : []
  } catch {
    return []
  }
}

/** Remember a style as taken just now. */
export function keepRecent(id: string, store: RecentStore = localStorage): void {
  const next = [id, ...recentStyles(store).filter((one) => one !== id)].slice(0, MOST_RECENT)
  try {
    store.setItem(RECENT_KEY, JSON.stringify(next))
  } catch {
    // Storage the machine refuses: the style is taken all the same.
  }
}
