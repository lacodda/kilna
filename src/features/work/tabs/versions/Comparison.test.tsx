import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { NewVersion } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Two versions compared by the assistant (v1.38): asked from the comparison,
 * and what it said standing beside either of the two, ready to be followed.
 */

let backend: Backend

beforeEach(() => {
  const place = studio()
  const open = place.versions.find((version) => version.id === IDS.lyrics)!
  open.body = '[Verse]\nThe lamp is low\nThe tide is out\nThe same line'
  open.revision = 5
  place.versions.push({
    ...open,
    id: 'v-older',
    revision: 4,
    label: null,
    body: '[Verse]\nThe lamp is out\nThe tide is in\nThe same line',
  })
  place.versions.push({
    ...open,
    id: 'v-said',
    role: 'critique',
    revision: 1,
    label: null,
    parent_version_id: null,
    meta: { about: IDS.lyrics, against: 'v-older', chat: 'gone' },
    body: 'Both hold.\n\n### Better in v4\n\n> The lamp is out\n\nIt is seen.',
  })
  backend = mockBackend(answersFor(place))
  backend.answer('start_task', () => ({ chat_id: 'c', run_id: 'r', title: 'Compare' }))
  minting(place, 6)
})

/** Typing makes the next revision, and the studio lists it. */
function minting(place: ReturnType<typeof studio>, revision: number) {
  backend.answer('create_version', ({ version }) => {
    const asked = version as NewVersion
    const made = {
      ...place.versions.find((one) => one.id === IDS.lyrics)!,
      id: 'v-made',
      revision,
      label: null,
      body: asked.body,
      parent_version_id: asked.parent_version_id ?? null,
    }
    place.versions.push(made)
    return made
  })
}

async function openVersion(id: string, compare = '') {
  const { client } = renderApp(`/works/${IDS.song}/versions?version=${id}${compare}`)
  await settled(client)
  return screen.findByRole('main')
}

describe('two versions compared by the assistant', () => {
  it('is asked of the two on screen, apart from what is asked of the open one', async () => {
    const main = await openVersion(IDS.lyrics, '&compare=v-older')
    fireEvent.click(await within(main).findByRole('button', { name: en.assistant.actions }))

    const both = await screen.findByRole('group', { name: 'Both versions: v5 and v4' })
    expect(screen.getByRole('group', { name: 'Only v5' })).toBeInTheDocument()
    fireEvent.click(within(both).getByRole('menuitem'))
    await waitFor(() => expect(backend.argsOf('start_task')).toHaveLength(1))
    expect(backend.argsOf('start_task')[0]).toMatchObject({
      action: 'compare',
      about: { versionId: IDS.lyrics, againstId: 'v-older' },
    })
  })

  it('has the review step aside while the two are compared, until it is asked for', async () => {
    const main = await openVersion(IDS.lyrics)
    expect(await within(main).findByText('It is seen.')).toBeVisible()
    fireEvent.click(within(main).getByRole('button', { name: /^\+\d/ }))
    expect(within(main).queryByText('It is seen.')).toBeNull()

    fireEvent.click(within(main).getByRole('button', { name: en.versions.beside }))
    fireEvent.click(await screen.findByRole('menuitem', { name: /^Commentary/ }))
    expect(await within(main).findByText('It is seen.')).toBeVisible()
  })

  it('stays put while another tab of the work is looked at', async () => {
    const main = await openVersion(IDS.lyrics)
    // One on the bar, one over the column.
    const stops = () => within(main).queryAllByRole('button', { name: en.versions.stopComparing })
    fireEvent.click(await within(main).findByRole('button', { name: /^\+\d/ }))
    expect(stops()).not.toHaveLength(0)

    fireEvent.click(within(main).getByRole('link', { name: /^Score/ }))
    await waitFor(() => expect(stops()).toHaveLength(0))
    fireEvent.click(within(main).getByRole('link', { name: /^Versions/ }))
    await waitFor(() => expect(stops()).not.toHaveLength(0))
  })

  it('is asked while the text is written, once what was typed is on disk', async () => {
    const main = await openVersion(IDS.lyrics)
    // A pen of its own over the review beside it.
    fireEvent.click((await within(main).findAllByRole('button', { name: en.versions.edit }))[0]!)
    const actions = within(main).getByRole('button', { name: en.assistant.actions })
    expect(actions).toBeEnabled()
    fireEvent.change(within(main).getByRole('textbox', { name: en.versions.edit }), {
      target: { value: 'The lamp is lit' },
    })
    expect(actions).toBeDisabled()
    expect(actions).toHaveAttribute('title', en.assistant.actionsWait)
    await waitFor(() =>
      expect(within(main).getByRole('button', { name: en.assistant.actions })).toBeEnabled(),
    )
  })

  it('is not offered while nothing stands beside the text', async () => {
    const main = await openVersion(IDS.lyrics)
    fireEvent.click(await within(main).findByRole('button', { name: en.assistant.actions }))
    await screen.findAllByRole('menuitem')
    expect(screen.queryByText(/^Both versions/)).toBeNull()
    expect(screen.queryByText(/^Only v5/)).toBeNull()
  })

  it.each([IDS.lyrics, 'v-older'])('stands beside either, and is followed: %s', async (id) => {
    const main = await openVersion(id)
    expect(await within(main).findByText('It is seen.')).toBeVisible()
    expect(within(main).getByText('v5 / v4')).toBeInTheDocument()
    // The chat it was said in is gone, and there is nowhere to go on asking.
    expect(within(main).queryByRole('button', { name: en.versions.discuss })).toBeNull()

    fireEvent.click(await within(main).findByRole('button', { name: en.merge.byReview }))
    const dialog = await screen.findByRole('dialog', { name: en.merge.title })
    const line = (name: string) => within(dialog).getByRole('radio', { name })
    expect(line('The lamp is out')).toHaveAttribute('aria-checked', 'true')
    expect(line('The tide is out')).toHaveAttribute('aria-checked', 'false')
    expect(line('The tide is in')).toHaveAttribute('aria-checked', 'false')
  })
})

describe('the differences of two versions', () => {
  // Three places: a line changed, a line gone, a line come in.
  const NEWER = 'One\nTwo, new\nThree\nFive\nSix\nSeven'
  const OLDER = 'One\nTwo, old\nThree\nFour\nFive\nSix'

  beforeEach(() => {
    const place = studio()
    const open = place.versions.find((version) => version.id === IDS.lyrics)!
    open.body = NEWER
    open.revision = 5
    open.label = 'With the lighthouse'
    place.versions.push({
      ...open,
      id: 'v-older',
      revision: 4,
      label: 'The first draft',
      body: OLDER,
    })
    backend = mockBackend(answersFor(place))
    minting(place, 6)
  })

  const framedLines = (main: HTMLElement) =>
    [...main.querySelectorAll('.diff-place')].map((line) => line.textContent.trim())
  const next = (main: HTMLElement) =>
    within(main).getByRole('button', { name: en.versions.nextDifference })

  it('are walked one place at a time, both sides of each, from the first', async () => {
    const main = await openVersion(IDS.lyrics, '&compare=v-older')
    const steps = await within(main).findByRole('group', { name: en.versions.differences })
    expect(steps).toHaveTextContent('1 of 3')
    expect(framedLines(main)).toEqual(['Two, new', 'Two, old'])
    // Which two they are, by number, whatever they are called.
    expect(within(main).getAllByText('v4', { selector: 'span' })).not.toHaveLength(0)
    expect(within(main).getAllByTitle('The first draft')).not.toHaveLength(0)

    fireEvent.click(next(main))
    expect(steps).toHaveTextContent('2 of 3')
    expect(framedLines(main)).toEqual(['Four'])
    fireEvent.keyDown(document.body, { key: 'F7', code: 'F7' })
    expect(framedLines(main)).toEqual(['Seven'])
    fireEvent.keyDown(document.body, { key: 'F7', code: 'F7' })
    expect(steps).toHaveTextContent('1 of 3')
    fireEvent.keyDown(document.body, { key: 'F7', code: 'F7', shiftKey: true })
    expect(steps).toHaveTextContent('3 of 3')
  })

  it('take the caret along while the text is written, and stand where they were when it is saved', async () => {
    const main = await openVersion(IDS.lyrics, '&compare=v-older')
    fireEvent.click(await within(main).findByRole('button', { name: en.versions.edit }))
    const field = within(main).getByRole<HTMLTextAreaElement>('textbox', { name: en.versions.edit })
    field.focus()
    fireEvent.keyDown(field, { key: 'F7', code: 'F7' })
    fireEvent.keyDown(field, { key: 'F7', code: 'F7' })
    expect(field.selectionStart).toBe(NEWER.indexOf('Seven'))

    fireEvent.change(field, { target: { value: `${NEWER} seas` } })
    await waitFor(() => expect(backend.argsOf('create_version')).toHaveLength(1))
    await waitFor(() => expect(within(main).getAllByText('v6')).not.toHaveLength(0))
    expect(within(main).getByRole('group', { name: en.versions.differences })).toHaveTextContent(
      '3 of 3',
    )
  })

  it('are not walked where there are none', async () => {
    const main = await openVersion('v-older', '&compare=v-older')
    await within(main).findByText('Four')
    expect(within(main).queryByRole('group', { name: en.versions.differences })).toBeNull()
  })
})
