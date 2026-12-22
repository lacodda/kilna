import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { CardSummary, Character, ShelfView } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, castOf, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The characters (v1.20, ADR 0179): one list of people looked at five ways,
 * narrowed and grouped, each of them a card of the canon a press away.
 */

const card = (id: string, title: string, drafts = 0): CardSummary => ({
  id,
  kind: 'character',
  title,
  work_id: null,
  work_title: null,
  layer: 'public',
  aliases: [],
  facts: 1,
  drafts,
  open: 0,
  portrait: null,
  updated_at: '2026-01-01T00:00:00Z',
})
const wren = castOf(card('c-wren', 'Wren', 2), {
  part: 'main',
  being: 'human',
  role: 'The ferry keeper',
  role_written: true,
  groups: ['g-crew'],
})
const moss = castOf(card('c-moss', 'Moss'), { being: 'animal', role: 'A grey dog' })
const crew = {
  id: 'g-crew',
  name: 'Crew',
  holds: 'characters',
  note_ids: ['c-wren'],
  position: 0,
} as unknown as ShelfView

let backend: Backend
beforeEach(() => {
  backend = mockBackend(answersFor(studio()))
  backend.answer('list_characters', () => [wren, moss])
  backend.answer('list_groups', () => [crew])
  backend.answer('set_character', () => null)
})

async function opened() {
  const { client } = renderApp('/characters')
  await settled(client)
  return client
}
const face = (one: Character) => screen.getByText(one.card.title!).closest('button')!
const view = (name: string) => fireEvent.click(screen.getByRole('radio', { name }))

describe('the characters', () => {
  it('stand by their faces, with who they are and what waits', async () => {
    await opened()
    const list = screen.getByRole('list', { name: en.characters.title })
    expect(within(list).getAllByRole('listitem')).toHaveLength(2)
    expect(within(list).getByText('The ferry keeper')).toBeVisible()
    expect(within(list).getByText('2 waiting')).toBeVisible()
  })

  it('are found by who they are, and all come back on a reset', async () => {
    await opened()
    fireEvent.change(screen.getByRole('searchbox', { name: en.characters.search }), {
      target: { value: 'grey' },
    })
    await waitFor(() => expect(screen.queryByText('Wren')).toBeNull())
    expect(screen.getByText('1 of 2')).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: en.characters.reset }))
    expect(await screen.findByText('Wren')).toBeVisible()
  })

  it('say when nobody fits', async () => {
    await opened()
    fireEvent.change(screen.getByRole('searchbox', { name: en.characters.search }), {
      target: { value: 'nobody' },
    })
    expect(await screen.findByText(en.characters.noMatches)).toBeVisible()
  })

  it('stand under their groups, and the ones in none last', async () => {
    await opened()
    fireEvent.click(screen.getByRole('button', { name: /^Groups/ }))
    fireEvent.click(
      await screen.findByRole('menuitemcheckbox', { name: en.characters.groupingName.group }),
    )
    const region = await screen.findByRole('region', { name: 'Crew' })
    expect(within(region).getByText('Wren')).toBeVisible()
    expect(within(region).queryByText('Moss')).toBeNull()
    expect(
      within(screen.getByRole('region', { name: en.characters.unsaid.group })).getByText('Moss'),
    ).toBeVisible()
  })

  it('are a table and a map as well', async () => {
    const client = await opened()
    view(en.characters.viewName.table)
    const table = await screen.findByRole('table')
    expect(within(table).getByRole('row', { name: /Wren.*The ferry keeper.*Crew/ })).toBeVisible()
    view(en.characters.viewName.map)
    await settled(client)
    expect(await screen.findByRole('region', { name: en.characters.viewName.map })).toBeVisible()
  })

  it('are starred on the face', async () => {
    await opened()
    fireEvent.click(screen.getByRole('button', { name: `${en.characters.star}: Moss` }))
    await waitFor(() =>
      expect(backend.argsOf('set_character')).toMatchObject([
        {
          id: 'c-moss',
          patch: { starred: true },
          groups: null,
        },
      ]),
    )
  })

  it('take a role, and a group by its name, in one change', async () => {
    await opened()
    fireEvent.contextMenu(face(moss))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.characters.edit }))
    const dialog = await screen.findByRole('dialog')
    // The line read from a fact is not offered as the person's own words.
    const role = within(dialog).getByRole('textbox', { name: en.characters.role })
    expect(role).toHaveValue('')
    fireEvent.change(role, { target: { value: 'The yard dog' } })
    fireEvent.click(within(dialog).getByRole('button', { name: 'Crew' }))
    fireEvent.click(within(dialog).getByRole('button', { name: en.characters.save }))
    await waitFor(() =>
      expect(backend.argsOf('set_character')).toMatchObject([
        {
          id: 'c-moss',
          patch: { role: 'The yard dog', part: null, being: 'animal' },
          groups: ['Crew'],
        },
      ]),
    )
  })

  it('open their card', async () => {
    await opened()
    fireEvent.click(face(wren))
    await waitFor(() => expect(backend.argsOf('read_card')).toMatchObject([{ id: 'c-wren' }]))
  })

  it('say on the card who they are, and take a group there', async () => {
    const { client } = renderApp(`/characters/${IDS.character}`)
    await settled(client)
    const role = await screen.findByRole('textbox', { name: en.characters.role })
    fireEvent.change(role, { target: { value: 'Lights the bridge' } })
    fireEvent.blur(role)
    await waitFor(() =>
      expect(backend.argsOf('set_character')).toMatchObject([
        { id: IDS.character, patch: { role: 'Lights the bridge' }, groups: null },
      ]),
    )
    fireEvent.click(screen.getByRole('button', { name: en.characters.addGroup }))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Crew' }))
    await waitFor(() =>
      expect(backend.argsOf('set_character')[1]).toMatchObject({ groups: ['Crew'] }),
    )
  })

  it('lead from the card to the facts proposed for it', async () => {
    backend.answer('pending_canon_proposals', () => [
      {
        message_id: 'm-facts',
        chat_id: 'ch',
        chat_title: null,
        work_id: null,
        body: '',
        cards: [IDS.character],
        created_at: '2026-01-01T00:00:00Z',
        proposal: {
          kind: 'canon',
          package: {
            cards: [],
            facts: [
              { card: IDS.character, body: 'Hums', change: 'add' },
              { card: 'c-moss', body: 'Barks', change: 'add' },
            ],
            links: [],
            relations: [],
            pictures: [],
            descriptions: [],
            dropped: [],
          },
        },
      },
    ])
    const { client } = renderApp(`/characters/${IDS.character}`)
    await settled(client)
    expect(await screen.findByText('The assistant proposed 1 fact')).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: en.canon.toQueue }))
    await waitFor(() => expect(screen.queryByRole('button', { name: en.canon.toQueue })).toBeNull())
  })
})
