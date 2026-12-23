import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { CanonLink, CardSummary, Fact, NewFact } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The canon's card (v0.84): the lens dims what a task may not read - by the
 * backend's word, carried on each fact - and a fact is written into the
 * section it was added under.
 */

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  const workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    add_fact: ({ fact }) => {
      const asked = fact as NewFact
      const written: Fact = {
        id: 'f-new',
        profile_id: IDS.profile,
        note_id: asked.note_id,
        section: asked.section,
        body: asked.body,
        layer: asked.layer ?? 'public',
        status: asked.status ?? 'canon',
        retired_reason: null,
        source: null,
        when: null,
        scope_work_id: null,
        data: {},
        position: 2,
        created_at: NOW,
        updated_at: NOW,
      }
      workspace.facts.push(written)
      return written
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** The lantern keeper's card, open. */
async function keeper() {
  const { client } = renderApp(`/canon/${IDS.character}`)
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findByText('A long grey coat', { exact: false })
  return { client, main }
}

/** Whether the row of the fact reading `words` is set aside: drawn in the
 *  quiet ink, which is what dimming is since v0.167 - never an opacity. */
function dimmed(main: HTMLElement, words: string): boolean {
  const row = within(main).getByText(words, { exact: false }).closest('.grid')
  expect(row, `no row for ${words}`).not.toBeNull()
  expect([...row!.classList].filter((name) => name.startsWith('opacity-'))).toEqual([])
  return row!.classList.contains('set-aside')
}

describe('a card of the canon', () => {
  it('dims, through a cover, what a cover may not read', async () => {
    const { client, main } = await keeper()
    const coat = 'A long grey coat'
    const bridge = 'Has sold lanterns by the bridge'
    expect(dimmed(main, coat)).toBe(false)
    expect(dimmed(main, bridge)).toBe(false)

    // The lens waits behind "How the AI reads this" (v0.141).
    fireEvent.click(screen.getByRole('button', { name: en.canon.howAiReads }))
    fireEvent.click(await screen.findByRole('radio', { name: en.canon.lensName.cover }))
    await settled(client)

    expect(dimmed(main, coat), 'a settled public look is what a cover reads').toBe(false)
    expect(dimmed(main, bridge), 'an internal draft of the biography reached a cover').toBe(true)
  })

  it('shows the sections that hold something, and adds an empty one on request (v0.141)', async () => {
    const { main } = await keeper()
    expect(within(main).getByRole('region', { name: 'Appearance' })).toBeInTheDocument()
    expect(within(main).queryByRole('region', { name: 'Tastes' })).toBeNull()

    fireEvent.click(within(main).getByRole('button', { name: en.canon.addSection }))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Tastes' }))

    const tastes = within(main).getByRole('region', { name: 'Tastes' })
    expect(within(tastes).getByRole('textbox', { name: en.canon.factWords })).toBeInTheDocument()
  })

  it('writes a pasted list as facts in one call (v0.142)', async () => {
    backend.answer('add_facts', ({ facts }) => facts)
    const { client, main } = await keeper()
    const looks = within(main).getByRole('region', { name: 'Appearance' })

    fireEvent.click(within(looks).getByRole('button', { name: en.canon.add.facts }))
    fireEvent.click(within(looks).getByRole('radio', { name: en.canon.asList }))
    fireEvent.change(within(looks).getByRole('textbox', { name: en.canon.factWords }), {
      target: { value: '- A scar.\n- Freckles.' },
    })
    await act(async () => {
      fireEvent.click(within(looks).getByRole('button', { name: en.canon.addFact }))
    })
    await settled(client)

    const [asked] = backend.argsOf('add_facts') as { facts: NewFact[] }[]
    expect(asked?.facts.map((one) => [one.section, one.body])).toEqual([
      ['looks', 'A scar.'],
      ['looks', 'Freckles.'],
    ])
  })

  it('draws the card among its neighbours, and a press opens one (v0.143)', async () => {
    const workspace = studio()
    const keeperCard = workspace.notes.find((note) => note.id === IDS.character)!
    backend.answer('read_card', ({ id }) =>
      id === IDS.character
        ? {
            card: keeperCard,
            work_title: null,
            facts: [],
            relations: [
              {
                card: keeperCard,
                link: {
                  id: 'l-river',
                  profile_id: IDS.profile,
                  from_id: IDS.character,
                  to_id: 'n-river',
                  kind: 'place',
                  label: 'sells by it',
                  back_label: null,
                  layer: 'public',
                  created_at: NOW,
                  updated_at: NOW,
                },
                other_id: 'n-river',
                other_title: 'The river',
                other_kind: 'location',
                other_layer: 'public',
                label: 'sells by it',
                section: 'circle',
                lenses: ['work'],
              },
            ],
            pictures: [],
            appearances: [],
            basis: null,
            prompt_stale: false,
            lenses: ['work'],
          }
        : Promise.reject(new Error('no such card')),
    )
    const { client } = renderApp(`/canon/${IDS.character}`)
    await settled(client)
    const drawing = await screen.findByRole('group', {
      name: en.canon.graphOf.replace('{{title}}', 'The lantern keeper'),
    })
    await act(async () => {
      fireEvent.click(within(drawing).getByRole('link', { name: /The river/ }))
    })
    await settled(client)
    expect(backend.argsOf('read_card')).toContainEqual({ id: 'n-river' })
  })

  it('opens a card beside the map of the canon, and goes into it on the second press (v0.248)', async () => {
    const { client } = renderApp('/canon?graph')
    await settled(client)
    const node = await screen.findByRole('button', { name: /^The lantern keeper · / })
    await act(async () => {
      fireEvent.click(node, { clientX: 40, clientY: 40 })
    })
    await settled(client)
    expect(backend.argsOf('read_card')).toContainEqual({ id: IDS.character })
    expect(screen.getByRole('complementary', { name: 'The lantern keeper' })).toBeVisible()
    expect(screen.getByRole('group', { name: en.canon.graphMap })).toBeVisible()

    // The second press lands where the first did, whatever stands there now.
    await act(async () => {
      fireEvent.click(screen.getByRole('group', { name: en.canon.graphMap }), {
        clientX: 41,
        clientY: 40,
      })
    })
    await settled(client)
    expect(screen.queryByRole('group', { name: en.canon.graphMap })).toBeNull()
    expect(screen.getByDisplayValue('The lantern keeper')).toBeVisible()
  })

  it('finds a card on the map by a typed name, and Enter opens it', async () => {
    const { client } = renderApp('/canon?graph')
    await settled(client)
    const search = await screen.findByRole('textbox', { name: en.canon.graphSearch })
    fireEvent.change(search, { target: { value: 'lantern' } })
    expect(screen.getByRole('status')).toHaveTextContent('1 card')
    await act(async () => {
      fireEvent.keyDown(search, { key: 'Enter' })
    })
    await settled(client)
    expect(screen.getByRole('complementary', { name: 'The lantern keeper' })).toBeVisible()
    fireEvent.keyDown(search, { key: 'Escape' })
    expect(search).toHaveValue('')
  })

  it('shows what stands round a card, so many steps from it', async () => {
    const at = (from_id: string, to_id: string): CanonLink => ({
      id: `${from_id}-${to_id}`,
      profile_id: 'p1',
      from_id,
      to_id,
      kind: null,
      label: 'near',
      back_label: null,
      layer: 'public',
      created_at: '2026-12-01T00:00:00Z',
      updated_at: '2026-12-01T00:00:00Z',
    })
    const answers = answersFor(studio())
    const known = answers.list_cards!({}) as CardSummary[]
    const others = ['The river', 'The mill', 'The road'].map((title, n) => ({
      ...known[0]!,
      id: `n-${String(n)}`,
      title,
    }))
    backend = mockBackend({
      ...answers,
      list_cards: () => [...known, ...others],
      canon_links: () => [at(IDS.character, 'n-0'), at('n-0', 'n-1')],
    })
    const names = () =>
      screen
        .getAllByRole('button', { name: / · (no relations|\d+ relations?)$/ })
        .map((node) => node.getAttribute('aria-label')!.split(' · ')[0])
        .sort()

    const { client } = renderApp(`/canon?graph=${IDS.character}&steps=1`)
    await settled(client)
    expect(names()).toEqual(['The lantern keeper', 'The river'])
    await act(async () => {
      fireEvent.click(screen.getByRole('radio', { name: '2 steps' }))
    })
    await settled(client)
    expect(names()).toEqual(['The lantern keeper', 'The mill', 'The river'])
    await act(async () => {
      fireEvent.click(screen.getByRole('radio', { name: en.canon.graphWhole }))
    })
    await settled(client)
    // The whole canon keeps the cards nothing is related to aside, counted.
    expect(names()).not.toContain('The road')
    fireEvent.click(screen.getByRole('button', { name: new RegExp(en.canon.graphLoose) }))
    expect(names()).toContain('The road')
  })

  it('puts a fact in its place among all of its section, by the keyboard too (v1.36)', async () => {
    // Ten facts: the section shows five, and the order sent holds them all.
    const workspace = studio()
    const coat = workspace.facts.find((fact) => fact.id === 'f-keeper-coat')!
    const ids = Array.from({ length: 10 }, (_, at) => `look-${at}`)
    workspace.facts = ids.map((id, at) => ({ ...coat, id, body: `Look ${at}`, position: at + 1 }))
    const answers = answersFor(workspace)
    backend.answer('read_card', answers.read_card!)
    backend.answer('reorder_facts', () => null)
    const { client } = renderApp(`/canon/${IDS.character}`)
    await settled(client)

    const row = (await screen.findByText('Look 1')).closest('[data-reorder-id]')!
    await act(async () => {
      fireEvent.keyDown(row, { key: 'ArrowUp', altKey: true })
    })
    await settled(client)

    expect(backend.argsOf('reorder_facts')).toEqual([
      {
        noteId: IDS.character,
        section: 'looks',
        ids: ['look-1', 'look-0', ...ids.slice(2)],
      },
    ])
  })

  it('writes a fact into the section it was added under', async () => {
    const { client, main } = await keeper()
    const looks = within(main).getByRole('region', { name: 'Appearance' })

    fireEvent.click(within(looks).getByRole('button', { name: en.canon.add.facts }))
    const words = within(looks).getByRole('textbox', { name: en.canon.factWords })
    fireEvent.change(words, { target: { value: 'A scar over the left eyebrow.' } })
    await act(async () => {
      fireEvent.keyDown(words, { key: 'Enter', ctrlKey: true })
    })
    await settled(client)

    const [asked] = backend.argsOf('add_fact') as { fact: NewFact }[]
    expect(asked?.fact).toMatchObject({
      note_id: IDS.character,
      section: 'looks',
      body: 'A scar over the left eyebrow.',
    })
  })
})
