import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { NewVersion, Version } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A version put together from two (v1.38): opened from the comparison, a line
 * picked at a time, saved as the next version.
 */

const OPEN = '[Verse]\nThe lamp is low\nThe tide is out\nThe same line'
const OLDER = '[Verse]\nThe lamp is out\nThe tide is in\nThe same line'

let backend: Backend

beforeEach(() => {
  const place = studio()
  const open = place.versions.find((version) => version.id === IDS.lyrics)!
  open.body = OPEN
  open.revision = 5
  place.versions.push({ ...open, id: 'v-older', revision: 4, label: null, body: OLDER })
  backend = mockBackend(answersFor(place))
  backend.answer('create_version', ({ workId, version }) => {
    const asked = version as NewVersion
    const made: Version = {
      trial_id: null,
      id: 'v-made',
      work_id: workId as string,
      role: asked.role,
      revision: 6,
      label: null,
      body: asked.body,
      meta: {},
      parent_version_id: asked.parent_version_id ?? null,
      created_at: NOW,
    }
    place.versions.push(made)
    return made
  })
})

it('is there while the text is written, and waits for what is typed to be saved', async () => {
  backend.answer('update_version_body', () => new Promise(() => undefined))
  const { client } = renderApp(
    `/works/${IDS.song}/versions?version=${IDS.lyrics}&compare=v-older&edit=1`,
  )
  await settled(client)
  const main = await screen.findByRole('main')
  const button = await within(main).findByRole('button', { name: en.merge.open })
  expect(button).toBeEnabled()

  const [text] = await within(main).findAllByRole('textbox')
  fireEvent.change(text!, { target: { value: `${OPEN}\nOne more` } })
  expect(button).toBeDisabled()
})

async function openMerge() {
  const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.lyrics}&compare=v-older`)
  await settled(client)
  const main = await screen.findByRole('main')
  fireEvent.click(await within(main).findByRole('button', { name: en.merge.open }))
  return screen.findByRole('dialog', { name: en.merge.title })
}

const saveName = en.merge.save.replace('{{name}}', 'v6')
const line = (dialog: HTMLElement, name: string) => within(dialog).getByRole('radio', { name })

describe('a version put together from two', () => {
  it('waits for every line that differs, and is saved as the next version', async () => {
    const dialog = await openMerge()
    const save = within(dialog).getByRole('button', { name: saveName })
    // The lines both have are no question.
    expect(within(dialog).getAllByRole('radiogroup')).toHaveLength(2)
    expect(save).toBeDisabled()

    fireEvent.click(line(dialog, 'The lamp is out'))
    expect(line(dialog, 'The lamp is out')).toHaveAttribute('aria-checked', 'true')
    expect(line(dialog, 'The lamp is low')).toHaveAttribute('aria-checked', 'false')
    expect(
      within(dialog).getByText(
        en.merge.left_one.replace('{{count}}', '1').replace('{{total}}', '2'),
      ),
    ).toBeInTheDocument()
    expect(save).toBeDisabled()

    fireEvent.click(line(dialog, 'The tide is out'))
    expect(save).toBeEnabled()
    fireEvent.click(save)

    await waitFor(() => expect(backend.argsOf('create_version')).toHaveLength(1))
    expect(backend.argsOf('create_version')[0]!.version).toEqual({
      role: 'lyrics',
      body: '[Verse]\nThe lamp is out\nThe tide is out\nThe same line',
      make_current: true,
      parent_version_id: IDS.lyrics,
    })
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('does not save one of the two over again', async () => {
    const dialog = await openMerge()
    fireEvent.click(within(dialog).getAllByRole('button', { name: en.merge.takeAll })[1]!)
    expect(within(dialog).getByText(en.merge.same.replace('{{name}}', 'v4'))).toBeInTheDocument()
    expect(within(dialog).getByRole('button', { name: saveName })).toBeDisabled()
  })

  it('keeps both lines when asked, and shows what comes out', async () => {
    const dialog = await openMerge()
    fireEvent.click(line(dialog, 'The lamp is low'))
    fireEvent.click(within(dialog).getByRole('button', { name: en.merge.both }))
    expect(line(dialog, 'The lamp is low')).toHaveAttribute('aria-checked', 'true')
    expect(line(dialog, 'The lamp is out')).toHaveAttribute('aria-checked', 'true')

    fireEvent.click(within(dialog).getByRole('button', { name: en.merge.result }))
    expect(within(dialog).queryAllByRole('radio')).toHaveLength(0)
    expect(within(dialog).getByText('The lamp is low')).toBeInTheDocument()
    expect(within(dialog).getByText('The lamp is out')).toBeInTheDocument()
  })

  it('is walked with the arrows, and Shift takes the whole run', async () => {
    const dialog = await openMerge()
    fireEvent.click(within(dialog).getByRole('button', { name: en.merge.next }))
    expect(line(dialog, 'The lamp is low')).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowRight' })
    expect(line(dialog, 'The lamp is out')).toHaveFocus()
    expect(line(dialog, 'The lamp is out')).toHaveAttribute('aria-checked', 'true')
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowDown' })
    expect(line(dialog, 'The tide is in')).toHaveFocus()

    fireEvent.click(line(dialog, 'The lamp is low'), { shiftKey: true })
    expect(line(dialog, 'The tide is out')).toHaveAttribute('aria-checked', 'true')
  })

  it('remembers what was picked while the two stay side by side', async () => {
    const dialog = await openMerge()
    fireEvent.click(line(dialog, 'The lamp is out'))
    fireEvent.click(within(dialog).getAllByRole('button', { name: en.dialog.cancel })[0]!)
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())

    fireEvent.click(screen.getByRole('button', { name: en.merge.open }))
    const again = await screen.findByRole('dialog', { name: en.merge.title })
    expect(line(again, 'The lamp is out')).toHaveAttribute('aria-checked', 'true')
  })
})
