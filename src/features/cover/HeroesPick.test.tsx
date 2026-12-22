import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import type { CardSummary, CoverHero, CoverHeroState } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { HeroesPick, MOST_HEROES } from '@/features/cover/HeroesPick'
import { createQueryClient } from '@/lib/query/client'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend } from '@/test/backend'
import { answersFor, castOf, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The heroes of a cover from the canon (v0.133, FR-05 5.3; several since
 * v0.254): the public cards first, every layer on asking, each inner one with
 * its layer said; the first stands where the frame says, each after it where
 * it is put or where kilna puts it.
 */

function card(
  id: string,
  title: string,
  layer: CardSummary['layer'],
  kind = 'character',
): CardSummary {
  return {
    id,
    kind,
    title,
    aliases: [],
    layer,
    portrait: null,
    work_title: null,
  } as unknown as CardSummary
}

function state(id: string, title: string, spot?: CoverHeroState['spot']): CoverHeroState {
  return {
    id,
    title,
    kind: 'character',
    description: `${title}, as a generator is told`,
    pictures: [],
    ...(spot === undefined ? {} : { spot }),
  }
}

function mounted(
  heroes: CoverHero[] = [],
  states: CoverHeroState[] = [],
  onChange: (heroes: CoverHero[]) => void = () => {},
) {
  const workspace = studio()
  const cards = [
    card('c-open', 'Wren', 'public'),
    card('c-otto', 'Otto', 'public'),
    card('c-mara', 'Mara', 'public'),
    card('c-ilse', 'Ilse', 'public'),
    card('c-bram', 'Bram', 'public'),
    card('c-inner', 'The Warden', 'internal'),
    card('c-harbour', 'The harbour', 'public', 'place'),
  ]
  mockBackend({
    ...answersFor(workspace),
    list_cards: () => cards,
    list_characters: ({ everyKind }) =>
      // What the backend offers for a picture: no card that is only read.
      cards
        .filter((one) => one.kind === 'character' || (everyKind === true && one.kind === 'place'))
        .map((one) => castOf(one)),
  })
  render(
    <Providers client={createQueryClient()}>
      <MemoryRouter>
        <ProfileContext.Provider value={workspace.profile}>
          <HeroesPick heroes={heroes} states={states} onChange={onChange} />
        </ProfileContext.Provider>
      </MemoryRouter>
    </Providers>,
  )
}

const wren: CoverHero = { card: 'c-open', references: true }
const otto: CoverHero = { card: 'c-otto', references: true }
const mara: CoverHero = { card: 'c-mara', references: true }

describe('the heroes picker', () => {
  it('offers the public heroes, and every layer on asking with the layer said', async () => {
    const picked: CoverHero[][] = []
    mounted([], [], (heroes) => picked.push(heroes))
    fireEvent.click(screen.getByRole('button', { name: en.cover.hero.pick }))
    const list = await screen.findByRole('list', { name: en.cover.hero.cards })
    await within(list).findByText('Wren')
    expect(within(list).queryByText('The Warden')).toBeNull()
    // Somebody first; a place is a switch away (v1.20).
    expect(within(list).queryByText('The harbour')).toBeNull()

    fireEvent.click(screen.getByRole('switch', { name: en.cover.hero.everyLayer }))
    const inner = (await within(list).findByText('The Warden')).closest('button')!
    expect(within(inner).getByText(en.canon.layer.short.internal)).toBeVisible()
    fireEvent.click(inner)
    expect(picked).toEqual([[{ card: 'c-inner', references: true }]])
  })

  it('offers what is nobody - a place - on asking', async () => {
    mounted()
    fireEvent.click(screen.getByRole('button', { name: en.cover.hero.pick }))
    await screen.findByText('Wren')
    fireEvent.click(screen.getByRole('switch', { name: en.characters.everyKind }))
    expect(await screen.findByText('The harbour')).toBeVisible()
  })

  it('adds a hero after the ones chosen, and offers none of them again', async () => {
    const picked: CoverHero[][] = []
    mounted([wren], [state('c-open', 'Wren')], (heroes) => picked.push(heroes))
    fireEvent.click(screen.getByRole('button', { name: en.cover.hero.add }))
    const list = await screen.findByRole('list', { name: en.cover.hero.cards })
    await within(list).findByText('Otto')
    expect(within(list).queryByText('Wren')).toBeNull()
    fireEvent.click(within(list).getByText('Otto').closest('button')!)
    expect(picked).toEqual([[wren, otto]])
  })

  it('stops at four heroes and says so', async () => {
    const four = ['c-open', 'c-otto', 'c-mara', 'c-ilse'].map((card) => ({
      card,
      references: true,
    }))
    mounted(four)
    expect(screen.getByRole('button', { name: en.cover.hero.add })).toBeDisabled()
    expect(
      screen.getByText(en.cover.hero.most.replace('{{most}}', String(MOST_HEROES))),
    ).toBeVisible()
  })

  it('says where kilna put the second, and keeps a place once it is changed', async () => {
    const changed: CoverHero[][] = []
    mounted(
      [wren, otto],
      [
        state('c-open', 'Wren'),
        state('c-otto', 'Otto', { column: 'centre', row: 'middle', scale: 'smaller' }),
      ],
      (heroes) => changed.push(heroes),
    )
    const rows = within(screen.getByRole('list', { name: en.cover.hero.list })).getAllByRole(
      'listitem',
    )
    expect(within(rows[0]!).getByText(en.cover.hero.first)).toBeVisible()
    expect(within(rows[0]!).queryByRole('group')).toBeNull()
    const place = within(rows[1]!).getByRole('group', {
      name: en.cover.hero.spot.replace('{{title}}', 'Otto'),
    })
    expect(within(place).getByText(en.cover.hero.placedByKilna)).toBeVisible()
    const third = within(place).getByRole('radiogroup', { name: en.cover.hero.column })
    expect(within(third).getByRole('radio', { name: en.cover.hero.columns.centre })).toBeChecked()

    fireEvent.click(within(place).getByRole('radio', { name: en.cover.hero.scales.far }))
    expect(changed.at(-1)).toEqual([
      wren,
      { ...otto, spot: { column: 'centre', row: 'middle', scale: 'far' } },
    ])
  })

  it('gives a placed hero back to kilna', () => {
    const changed: CoverHero[][] = []
    const placed = { ...otto, spot: { column: 'left', row: 'top', scale: 'same' } } as CoverHero
    mounted(
      [wren, placed],
      [state('c-open', 'Wren'), state('c-otto', 'Otto', placed.spot)],
      (heroes) => changed.push(heroes),
    )
    fireEvent.click(screen.getByRole('button', { name: en.cover.hero.letKilnaPlace }))
    expect(changed).toEqual([[wren, otto]])
  })

  it('makes a hero first, which then stands where the frame says', async () => {
    const changed: CoverHero[][] = []
    const placed = { ...otto, spot: { column: 'left', row: 'top', scale: 'same' } } as CoverHero
    mounted([wren, placed, mara], [], (heroes) => changed.push(heroes))
    fireEvent.click(
      await screen.findByRole('button', { name: en.cover.hero.up.replace('{{title}}', 'Otto') }),
    )
    expect(changed.at(-1)).toEqual([otto, wren, mara])
    // Moved down, it keeps its place: only the first has none.
    fireEvent.click(
      screen.getByRole('button', { name: en.cover.hero.down.replace('{{title}}', 'Otto') }),
    )
    expect(changed.at(-1)).toEqual([wren, mara, placed])
  })

  it('takes a hero off, and the next first loses the place it had', async () => {
    const changed: CoverHero[][] = []
    const placed = { ...otto, spot: { column: 'left', row: 'top', scale: 'same' } } as CoverHero
    mounted([wren, placed], [], (heroes) => changed.push(heroes))
    fireEvent.click(
      await screen.findByRole('button', {
        name: en.cover.hero.remove.replace('{{title}}', 'Wren'),
      }),
    )
    expect(changed).toEqual([[otto]])
    fireEvent.click(screen.getByRole('radio', { name: en.cover.hero.fromScene }))
    expect(changed.at(-1)).toEqual([])
  })
})
