import { beforeEach, describe, expect, it } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { ChannelDna, LineRequest, NewVersion, StyleBrick } from '@/lib/api/types'
import { forgetDock, openTool } from '@/lib/dock'
import { forgetStyleEditor, openStyleEditor } from '@/lib/styleEditor'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The style editor (v1.31, ADR 0187): a line built phrase by phrase out of a
 * version, saved as the next one - never over it.
 */

const words = en.styleEditor

const brick = (id: string, type: string, phrase: string): StyleBrick => ({
  ...studio().bricks[0]!,
  id,
  type_key: type,
  name: phrase,
  description: phrase,
  status: 'ready',
})

const DNA: ChannelDna = {
  works: 2,
  phrases: [
    { phrase: 'dream pop', key: 'dream pop', type_key: 'genre', brick_id: 'b-dream', works: 2 },
    { phrase: 'creaking stairs', key: 'creaking stairs', works: 1 },
  ],
  out: [{ phrase: 'trance', key: 'trance', type_key: 'genre', works: 1 }],
}

let backend: Backend

beforeEach(() => {
  localStorage.clear()
  forgetDock()
  forgetStyleEditor()
  const workspace = studio()
  workspace.bricks.push(brick('b-dream', 'genre', 'dream pop'), brick('b-tech', 'genre', 'techno'))
  backend = mockBackend(answersFor(workspace))
  backend.answer('channel_dna', () => DNA)
  backend.answer('create_version', ({ version }) => ({
    ...workspace.versions.find((one) => one.id === IDS.style)!,
    ...(version as NewVersion),
    id: 'v-made',
    revision: 2,
  }))
  backend.answer('set_main_version', () => null)
})

/** The editor beside the song, on the version its style reads as. */
async function openEditor(path = `/works/${IDS.song}/overview`) {
  const { client } = renderApp(path)
  await settled(client)
  act(() => openStyleEditor(IDS.song))
  const dock = await screen.findByRole('complementary', { name: words.title })
  const line = await within(dock).findByRole('region', { name: words.line })
  await within(line).findByRole('button', { name: 'warm synth pop' })
  await settled(client)
  return { dock, line, client }
}

const saveOf = (dock: HTMLElement) => within(dock).getByRole('button', { name: /^Save as v/ })

const press = (within_: HTMLElement, name: string | RegExp) =>
  fireEvent.click(within(within_).getByRole('button', { name }))

/** Take a phrase of the block that is open: the first of the two halves, both
 *  of which stand in the page. */
const take = (dock: HTMLElement, phrase: string) =>
  press(within(dock).getAllByRole('region', { name: 'Genre core' })[0]!, new RegExp(`^${phrase}`))

describe('the style editor', () => {
  it('saves the line as the next version and makes it the main one', async () => {
    const { dock, line } = await openEditor()
    expect(saveOf(dock)).toBeDisabled()

    press(within(dock).getByRole('region', { name: words.blocks }), /^Genre/)
    take(dock, 'dream pop')
    expect(await within(line).findByRole('button', { name: 'dream pop' })).toBeVisible()
    await waitFor(() => expect(saveOf(dock)).toBeEnabled())
    fireEvent.click(saveOf(dock))

    await waitFor(() => expect(backend.argsOf('create_version')).toHaveLength(1))
    const { version } = backend.argsOf('create_version')[0] as { version: NewVersion }
    expect(version.body).toMatch(/^warm synth pop, .*dream pop$/)
    expect(version).toMatchObject({ role: 'style', parent_version_id: IDS.style })
    await waitFor(() =>
      expect(backend.argsOf('set_main_version')).toEqual([
        { workId: IDS.song, versionId: 'v-made' },
      ]),
    )
  })

  it('keeps the version that stands standing when the new one is only to be tried', async () => {
    const { dock } = await openEditor()
    fireEvent.click(within(dock).getByRole('checkbox', { name: words.makeMain }))
    take(dock, 'dream pop')
    await waitFor(() => expect(saveOf(dock)).toBeEnabled())
    fireEvent.click(saveOf(dock))
    await waitFor(() => expect(backend.argsOf('create_version')).toHaveLength(1))
    await waitFor(() =>
      expect(backend.argsOf('set_main_version')).toEqual([
        { workId: IDS.song, versionId: IDS.style },
      ]),
    )
  })

  it('files the block of a phrase of one’s own beside the text', async () => {
    const { dock } = await openEditor()
    press(within(dock).getByRole('region', { name: words.blocks }), /^Genre/)
    fireEvent.change(within(dock).getByRole('textbox', { name: words.own }), {
      target: { value: 'attic folk' },
    })
    press(dock, words.ownAdd)
    await waitFor(() => expect(saveOf(dock)).toBeEnabled())
    fireEvent.click(saveOf(dock))
    await waitFor(() => expect(backend.argsOf('create_version')).toHaveLength(1))
    const { version } = backend.argsOf('create_version')[0] as { version: NewVersion }
    expect((version.meta as { blocks: Record<string, string> }).blocks['attic folk']).toBe('genre')
  })

  it('moves the phrase picked out, and goes back to the saved in one press', async () => {
    const { dock, line } = await openEditor()
    const said = () =>
      within(line)
        .getAllByRole('listitem')
        .map((one) => one.textContent)
    const before = said()
    press(line, 'warm synth pop')
    press(line, words.later)
    await waitFor(() => expect(said()[1]).toBe('warm synth pop'))
    press(dock, words.revert)
    await waitFor(() => expect(said()).toEqual(before))
  })

  it('names the artist the generator would refuse', async () => {
    backend.answer('write_style_line', (args) => {
      const { request } = args as unknown as { request: LineRequest }
      return {
        text: request.picks.map((pick) => pick.text).join(', '),
        length: 1004,
        limit: 1000,
        closing: ['92 bpm'],
        problems: [{ type_key: 'genre', picked: 0, min: 1, max: 2 }],
        phrases: request.picks.map((pick, at) => ({
          text: pick.text,
          key: pick.text,
          ...(at === 0 ? { artist: { said: 'Synth Person', sure: true } } : {}),
        })),
      }
    })
    const { dock, line } = await openEditor()
    const warnings = await within(dock).findByRole('list', { name: words.warnings })
    expect(warnings).toHaveTextContent('Synth Person')
    expect(warnings).toHaveTextContent(words.tooLong.replace('{{count}}', '4'))
    expect(warnings).toHaveTextContent('Genre core: at least 1 needed, 0 now')
    expect(within(line).getByText('92 bpm')).toBeVisible()
  })

  it('puts a key said as a phrase into the field of the song', async () => {
    backend.answer('update_work', ({ id }) => ({ id }))
    backend.answer('write_style_line', (args) => {
      const { request } = args as unknown as { request: LineRequest }
      return {
        text: request.picks.map((pick) => pick.text).join(', '),
        length: 40,
        limit: 1000,
        closing: [],
        problems: [],
        phrases: request.picks.map((pick, at) => ({
          text: pick.text,
          key: pick.text,
          ...(at === 0 ? { field: { field: 'key', value: 'D minor' } } : {}),
        })),
      }
    })
    const { dock, line } = await openEditor()
    const first = within(line).getAllByRole('listitem')[0]!.textContent
    const warnings = await within(dock).findByRole('list', { name: words.warnings })
    press(warnings, words.toField)
    await waitFor(() =>
      expect(backend.argsOf('update_work')).toEqual([
        { id: IDS.song, patch: { meta: { key: 'D minor' } } },
      ]),
    )
    await waitFor(() =>
      expect(within(line).getAllByRole('listitem')[0]!.textContent).not.toBe(first),
    )
  })

  it('takes a phrase out of the channel’s sound and brings one back', async () => {
    const { dock } = await openEditor()
    fireEvent.click(within(dock).getByRole('radio', { name: words.dna }))
    press(dock, words.takeOutOf.replace('{{phrase}}', 'creaking stairs'))
    await waitFor(() =>
      expect(backend.argsOf('take_out_of_dna')).toEqual([
        { composition: 'sound', phrases: ['creaking stairs'] },
      ]),
    )
    press(dock, /^Basket/)
    press(dock, words.bringBack.replace('{{phrase}}', 'trance'))
    await waitFor(() =>
      expect(backend.argsOf('bring_back_to_dna')).toEqual([
        { composition: 'sound', phrases: ['trance'] },
      ]),
    )
  })

  it('keeps a line half built for the song while the window is elsewhere', async () => {
    const { dock } = await openEditor()
    take(dock, 'dream pop')
    await within(dock).findByText(words.unsaved)
    forgetStyleEditor()
    act(() => openStyleEditor(IDS.song))
    expect(await within(dock).findByText(words.unsaved)).toBeVisible()
  })

  it('takes the whole screen and gives it back', async () => {
    const { dock } = await openEditor()
    press(dock, en.dock.widen)
    expect(dock).toHaveAttribute('data-dock', 'wide')
    fireEvent.keyDown(dock, { key: 'Escape' })
    expect(dock).toHaveAttribute('data-dock', 'beside')
    expect(dock).toBeVisible()
  })

  it('hands its phrases to the assistant to be written up as prose', async () => {
    backend.answer('start_task', () => ({
      chatId: 'c',
      runId: 'r',
      taskKey: 'k',
      title: 'Style as prose',
    }))
    const { dock, line } = await openEditor()
    const prose = within(line).getByRole('button', { name: 'Write the style as prose' })
    expect(prose).toBeDisabled()
    take(dock, 'dream pop')
    await waitFor(() => expect(prose).toBeEnabled())
    fireEvent.click(prose)
    await waitFor(() => expect(backend.argsOf('start_task')).toHaveLength(1))
    expect(JSON.stringify(backend.argsOf('start_task')[0])).toContain('b-dream')
  })

  it('has a section of its own, with every song and the style it has', async () => {
    const { client } = renderApp('/style-editor')
    await settled(client)
    const main = await screen.findByRole('main')
    const found = await within(main).findByRole('button', { name: /warm synth pop/ })
    press(main, new RegExp(`^${words.unwritten}`))
    expect(within(main).queryByRole('button', { name: /warm synth pop/ })).toBeNull()
    press(main, new RegExp(`^${words.unwritten}`))
    fireEvent.click(await within(main).findByRole('button', { name: found.textContent ?? '' }))
    expect(await within(main).findByRole('region', { name: words.line })).toBeVisible()
    // The same bench is not offered beside itself.
    act(() => openTool('assistant'))
    expect(screen.queryByRole('radio', { name: words.title })).toBeNull()
  })

  it('says where a style comes from when no song was opened', async () => {
    const { client } = renderApp('/notes')
    await settled(client)
    act(() => openStyleEditor('gone'))
    expect(await screen.findByText(words.none)).toBeVisible()
  })
})
