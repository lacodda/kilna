import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { FoundPhrase } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The owner's own words (v0.94), sorted out (v0.241): a long list opens on
 * the phrases said in more than one work, and what is no phrase for the
 * dictionary is set aside - and can be brought back.
 */

const found = (phrase: string, works: number, extra: Partial<FoundPhrase> = {}): FoundPhrase => ({
  phrase,
  works,
  versions: works,
  seen_in: [],
  aside: false,
  ...extra,
})

let backend: Backend
let list: FoundPhrase[]

beforeEach(() => {
  list = [
    found('emotional female vocals', 26, {
      like: { brick_id: 'b-vocal', phrase: 'female vocal' },
    }),
    found('rusted choir', 3),
    found('radio friendly production', 2),
    ...Array.from({ length: 40 }, (_, n) => found(`once ${n}`, 1)),
    found('very loud', 4, { aside: true }),
  ]
  backend = mockBackend(answersFor(studio()))
  backend.answer('phrases_from_texts', () => list)
})

async function openList() {
  const { client } = renderApp('/styles')
  await settled(client)
  fireEvent.click(await screen.findByRole('radio', { name: 'Sound' }))
  fireEvent.click(await screen.findByRole('button', { name: en.phrases.fromTexts }))
  const dialog = await screen.findByRole('dialog')
  await within(dialog).findByText('rusted choir')
  return dialog
}

const pick = (dialog: HTMLElement, phrase: string) =>
  within(dialog).getByRole('checkbox', { name: en.phrases.pick.replace('{{phrase}}', phrase) })

describe('the phrases of the owner’s texts', () => {
  it('open on those said more than once, and nothing is ticked for them', async () => {
    const dialog = await openList()
    expect(within(dialog).queryByText('once 0')).toBeNull()
    expect(within(dialog).queryByText('very loud')).toBeNull()
    expect(pick(dialog, 'rusted choir')).not.toBeChecked()
    expect(
      within(dialog).getByText(en.phrases.like.replace('{{phrase}}', 'female vocal')),
    ).toBeVisible()
    fireEvent.click(within(dialog).getByRole('radio', { name: en.phrases.anyWorks }))
    expect(await within(dialog).findByText('once 0')).toBeVisible()
  })

  it('are set aside several at once, in one gesture', async () => {
    const dialog = await openList()
    fireEvent.click(pick(dialog, 'rusted choir'))
    fireEvent.click(pick(dialog, 'radio friendly production'))
    fireEvent.click(
      within(dialog).getByRole('button', {
        name: en.phrases.setAsideN_other.replace('{{count}}', '2'),
      }),
    )
    await waitFor(() =>
      expect(backend.argsOf('set_phrases_aside')).toEqual([
        { composition: 'sound', phrases: ['rusted choir', 'radio friendly production'] },
      ]),
    )
  })

  it('come back from the shelf they were set aside on', async () => {
    const dialog = await openList()
    fireEvent.click(
      within(dialog).getByRole('radio', {
        name: en.phrases.asideList.replace('{{count}}', '1'),
      }),
    )
    fireEvent.click(await within(dialog).findByRole('checkbox', { name: /very loud/ }))
    fireEvent.click(
      within(dialog).getByRole('button', {
        name: en.phrases.bringBackN_one.replace('{{count}}', '1'),
      }),
    )
    await waitFor(() =>
      expect(backend.argsOf('bring_phrases_back')).toEqual([
        { composition: 'sound', phrases: ['very loud'] },
      ]),
    )
  })
})
