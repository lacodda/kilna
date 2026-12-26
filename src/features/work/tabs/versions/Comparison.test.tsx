import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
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
})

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
