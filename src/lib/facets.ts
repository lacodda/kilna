import type { StyleBrick } from '@/lib/api/types'

/*
 * The facets of a style (v1.0, ADR 0165): what it is found by - its era, its
 * genre, its technique, the script a lettering holds in - as `axis:value`
 * tags of one closed vocabulary. The backend refuses any other word, so the
 * window offers these and types none.
 */

/** The vocabulary in the order it is offered. Mirrors `style_facet::AXES`. */
export const AXES = [
  {
    axis: 'era',
    values: [
      'ancient',
      'medieval',
      'early-modern',
      '19c',
      '1900s',
      '1920s',
      '1930s',
      '1940s',
      '1950s',
      '1960s',
      '1970s',
      '1980s',
      '1990s',
      '2000s',
      '2010s',
      '2020s',
    ],
  },
  {
    axis: 'genre',
    values: [
      'abstract',
      'action',
      'advertising',
      'ambient',
      'bright',
      'calm',
      'children',
      'cinema',
      'city',
      'classical',
      'club',
      'dark',
      'documentary',
      'editorial',
      'electronic',
      'everyday',
      'experimental',
      'fantasy',
      'fashion',
      'folk',
      'hip-hop',
      'horror',
      'industrial',
      'interior',
      'jazz',
      'luxury',
      'melancholic',
      'metal',
      'minimal',
      'music',
      'nature',
      'noir',
      'nostalgic',
      'pop',
      'portrait',
      'propaganda',
      'punk',
      'rock',
      'romance',
      'sacred',
      'sci-fi',
      'scientific',
      'soul',
      'street',
      'surreal',
      'tattoo',
      'tender',
      'tense',
      'travel',
    ],
  },
  {
    axis: 'technique',
    values: [
      '3d',
      'animation',
      'arrangement',
      'bass',
      'body',
      'brush',
      'camera',
      'carving',
      'collage',
      'craft',
      'digital',
      'drawing',
      'drum-machine',
      'drums',
      'effects',
      'fabric',
      'film',
      'flat',
      'glitch',
      'gradient',
      'guitar',
      'ink',
      'keys',
      'layout',
      'lens',
      'light',
      'live-room',
      'machine',
      'material',
      'metalwork',
      'mosaic',
      'natural-light',
      'orchestra',
      'ornament',
      'painting',
      'paper',
      'pen',
      'photo',
      'practical-light',
      'print',
      'sampling',
      'stencil',
      'studio-light',
      'synth',
      'tape',
      'type',
      'voice',
      'water',
      'weather',
    ],
  },
  { axis: 'script', values: ['cyrillic', 'latin'] },
] as const

/** Every facet there is, `axis:value`, in the vocabulary's order. */
export const FACETS: readonly string[] = AXES.flatMap(({ axis, values }) =>
  values.map((value) => `${axis}:${value}`),
)

/** The key a facet's words stand under in the locale: a colon there would
 *  name a namespace. */
export const facetKey = (facet: string) => facet.replace(':', '_')

/** Facets in the vocabulary's order, once each, as they are stored. */
export function orderedFacets(facets: readonly string[]): string[] {
  return FACETS.filter((facet) => facets.includes(facet))
}

/** The pack a style came in, as `pack:<id>`: the one thing it is found by
 *  that is where it came from rather than what it is. */
export const packOf = (brick: Pick<StyleBrick, 'source'>): string | null =>
  brick.source?.startsWith('pack:') === true ? brick.source : null

const axisOf = (tag: string) => tag.slice(0, tag.indexOf(':'))

/**
 * Whether a style answers what is asked: any of the values asked on an axis,
 * and every axis asked. The pack is an axis like the others.
 */
export function answersFacets(
  brick: Pick<StyleBrick, 'facets' | 'source'>,
  asked: readonly string[],
): boolean {
  const pack = packOf(brick)
  const held = new Set([...(brick.facets ?? []), ...(pack === null ? [] : [pack])])
  return [...new Set(asked.map(axisOf))].every((axis) =>
    asked.some((tag) => axisOf(tag) === axis && held.has(tag)),
  )
}
