import type { Hit, HitKind } from '@/lib/api/types'

/** The card tab each kind of hit lives on, for the hits a card opens on. */
const TAB_FOR: Record<Exclude<HitKind, 'note' | 'comment' | 'fact' | 'term' | 'work'>, string> = {
  version: 'versions',
  message: 'assistant',
}

/**
 * Where opening a hit goes.
 *
 * A note opens on the notes screen and a comment on the comments screen,
 * whether or not either belongs to a work - those screens are their homes
 * since v0.76, and one about nothing in particular has no card to open on at
 * all. A note of a kind of card, and a fact, open on the Canon screen, the
 * card's home since v0.84: `cardKinds` are the kinds the profile gives
 * sections. A term opens on the Register screen (v0.244). Everything else
 * opens the work it belongs to on the tab where it
 * lives - a version on the very version found, not the newest of its role
 * (wish 4199): the tab takes `?version=` over the lane picked by hand.
 */
export function hrefOfHit(hit: Hit, cardKinds: readonly string[] = []): string {
  if (hit.kind === 'fact') return `/canon/${hit.card_id ?? ''}`
  if (hit.about.type === 'note' && cardKinds.includes(hit.about.kind))
    return `/canon/${hit.entity_id}`
  if (hit.kind === 'note') return `/notes/${hit.entity_id}`
  if (hit.kind === 'comment') return `/comments/${hit.entity_id}`
  if (hit.kind === 'term') return `/register/${hit.entity_id}`
  // A work found by its title opens as any work opens (v0.196): on the tab
  // the last of its kind was left on. What is found inside it - a draft, a
  // reply - opens where it is.
  if (hit.kind === 'work') return `/works/${hit.work_id ?? ''}`
  const tab = `/works/${hit.work_id ?? ''}/${TAB_FOR[hit.kind]}`
  if (hit.kind === 'version') return `${tab}?version=${encodeURIComponent(hit.entity_id)}`
  return tab
}
