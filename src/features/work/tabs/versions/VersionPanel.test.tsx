import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { NewVersion, Version } from '@/lib/api/types'
import { mockBackend, type Args } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import { keepInSpace } from '@/lib/spaceStore'
import en from '@/i18n/locales/en.json'

/*
 * The Versions tab reads first and writes when asked.
 *
 * Until v0.80 the whole text was a button into a full-screen editor, so a
 * press meant to select a line threw the text into a box instead; the new
 * version's form was appended under the text and turned the column into a
 * page; and the role chips left out the roles written about the text. These
 * hold what replaced that: the text is read in place and can be selected,
 * writing starts from the pencil or a key, the form takes the text's place,
 * and every role is a chip with its count - zero included.
 */

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  mockBackend(answersFor(studio()))
})

afterEach(() => {
  vi.useRealTimers()
})

/** The song's Versions tab, with its second lyric open and read - by a
 *  link, the way a score row opens the draft it judged. */
async function openVersions() {
  const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.lyrics}`)
  await settled(client)
  const main = await screen.findByRole('main')
  // The section header of the open revision, as the reading text draws it.
  const header = await within(main).findByText('[Chorus]')
  return { main, header }
}

const editBox = () => screen.queryByRole('textbox', { name: en.versions.edit })

describe('the Versions tab', () => {
  it('shows every role as a chip with its count, the empty ones too', async () => {
    const { main } = await openVersions()
    const lanes = within(main).getByRole('group', { name: en.versions.lanes })
    const chip = (name: RegExp) => within(lanes).getByRole('button', { name })

    expect(chip(/^Lyrics/)).toHaveTextContent('2')
    expect(chip(/^Lyrics/)).toHaveAttribute('aria-pressed', 'true')
    expect(chip(/^Style prompt/)).toHaveTextContent('1')
    // Commentary is a lane of its own now, and says it holds nothing yet.
    expect(chip(/^Review/)).toHaveTextContent('0')
    expect(chip(/^Critique/)).toHaveTextContent('0')
  })

  it('draws the section headers of the text in the accent', async () => {
    const { header } = await openVersions()
    expect(header).toHaveClass('text-accent-2')
    expect(screen.getByText('Paper, paper, carry the light')).not.toHaveClass('text-accent-2')
  })

  it('stays reading when the text is clicked, so a line can be selected', async () => {
    const { header } = await openVersions()
    fireEvent.mouseDown(header)
    fireEvent.click(header)
    expect(editBox()).toBeNull()
    expect(header.closest('.selectable'), 'a text that cannot be copied').not.toBeNull()
  })

  it('writes when the pencil is pressed, and reads again on Escape', async () => {
    const { main } = await openVersions()
    fireEvent.click(within(main).getByRole('button', { name: en.versions.edit }))

    const box = await screen.findByRole('textbox', { name: en.versions.edit })
    expect(box).toHaveValue(
      '[Verse]\nLanterns on the water\nfloating out of reach\n\n[Chorus]\nPaper, paper, carry the light',
    )

    fireEvent.keyDown(box, { key: 'Escape', code: 'Escape' })
    expect(editBox()).toBeNull()
    expect(screen.getByText('[Chorus]')).toBeInTheDocument()
  })

  it('opens a version already in edit when the address asks for it', async () => {
    // v0.166: the overview's "Edit" leads here with `&edit=1`; before it the
    // link opened the version and left Edit to be pressed a second time.
    const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.lyrics}&edit=1`)
    await settled(client)
    expect(await screen.findByRole('textbox', { name: en.versions.edit })).toBeInTheDocument()
  })

  it('opens a version in edit from its row, in one step', async () => {
    const { main } = await openVersions()
    expect(editBox()).toBeNull()
    // The menu at the end of a version's row.
    fireEvent.click(main.querySelector('li button[aria-haspopup="menu"]')!)
    fireEvent.click(await screen.findByRole('menuitem', { name: en.versions.editThis }))
    expect(await screen.findByRole('textbox', { name: en.versions.edit })).toBeInTheDocument()
  })

  it('writes when E is pressed on the text, on any keyboard layout', async () => {
    const { header } = await openVersions()
    // The key's place, not its letter: on a Cyrillic layout it types `у`.
    fireEvent.keyDown(header, { key: 'у', code: 'KeyE' })
    expect(await screen.findByRole('textbox', { name: en.versions.edit })).toBeInTheDocument()
  })

  it('writes on E from the list too, and not from inside a menu', async () => {
    const { main } = await openVersions()
    fireEvent.click(main.querySelector('li button[aria-haspopup="menu"]')!)
    const item = await screen.findByRole('menuitem', { name: en.versions.editThis })
    fireEvent.keyDown(item, { key: 'e', code: 'KeyE' })
    expect(editBox()).toBeNull()

    fireEvent.keyDown(document.body, { key: 'e', code: 'KeyE' })
    expect(await screen.findByRole('textbox', { name: en.versions.edit })).toBeInTheDocument()
  })

  it('puts the text over the whole window, and back on Escape', async () => {
    const { main } = await openVersions()
    fireEvent.click(within(main).getByRole('button', { name: en.versions.expand }))

    // On the stage, outside the card, and only there.
    const staged = await screen.findByText('[Chorus]')
    expect(main).not.toContainElement(staged)
    expect(screen.getByText(en.versions.stageHint)).toBeInTheDocument()

    fireEvent.keyDown(window, { key: 'Escape', code: 'Escape' })
    expect(screen.queryByText(en.versions.stageHint)).toBeNull()
    expect(within(main).getByText('[Chorus]')).toBeInTheDocument()
  })

  it('puts the form for a new version in the place of the text, and back', async () => {
    const { main } = await openVersions()
    fireEvent.click(within(main).getByRole('button', { name: en.versions.new }))

    const form = await within(main).findByRole('textbox', { name: en.versions.draftPlaceholder })
    expect(form).toBeInTheDocument()
    // Not under the text: the text is not on screen while the form is.
    expect(within(main).queryByText('Paper, paper, carry the light')).toBeNull()

    fireEvent.click(within(main).getByRole('button', { name: en.versions.cancel }))
    expect(await within(main).findByText('[Chorus]')).toBeInTheDocument()
    expect(within(main).queryByRole('textbox', { name: en.versions.draftPlaceholder })).toBeNull()
  })

  it('starts a version from nothing at the skeleton its role ships, not as a kept draft', async () => {
    const { main } = await openVersions()
    fireEvent.click(within(main).getByRole('button', { name: en.versions.new }))

    const form = await within(main).findByRole('textbox', { name: en.versions.draftPlaceholder })
    expect((form as HTMLTextAreaElement).value.startsWith('[Intro]\n\n[Verse 1]')).toBe(true)
    expect(within(main).queryByText(en.versions.kept)).toBeNull()

    // A whole lyric pasted over it takes its place: the paste finds the
    // skeleton selected. One line goes in where the caret is.
    const box = form as HTMLTextAreaElement
    const paste = (text: string) =>
      fireEvent.paste(box, { clipboardData: { getData: () => text, files: [] } })
    box.setSelectionRange(0, 0)
    paste('lanterns')
    expect([box.selectionStart, box.selectionEnd]).toEqual([0, 0])
    paste('[Verse 1]\nLanterns on the water\n\n[Chorus]\nHold on')
    expect([box.selectionStart, box.selectionEnd]).toEqual([0, box.value.length])

    // Once written in, it is the person's, and a paste is only a paste.
    fireEvent.change(box, { target: { value: '[Verse 1]\nMine' } })
    box.setSelectionRange(0, 0)
    paste('[Verse 1]\nLanterns on the water\n\n[Chorus]\nHold on')
    expect([box.selectionStart, box.selectionEnd]).toEqual([0, 0])
  })

  it('draws the tree beside the list where a version was written from another', async () => {
    const { main } = await openVersions()
    const list = within(main).getByRole('listbox', { name: en.versions.title })
    // The second lyric was written from the first: a dot per row, joined.
    const cells = list.querySelectorAll('[data-graph-column]')
    expect(cells).toHaveLength(2)
    expect(cells[0]).toHaveAttribute('title', 'Written from v1')
  })

  it('steps to the version the open one was written from, and back to it', async () => {
    const { main } = await openVersions()
    const open = within(main).getByRole('option', { name: /Second pass/ })
    open.focus()
    fireEvent.keyDown(open, { key: 'ArrowLeft' })
    // The first lyric has no part headers.
    expect(
      await within(main).findByRole('option', { name: /^v1/, selected: true }),
    ).toBeInTheDocument()
    expect(within(main).queryByText('[Chorus]')).toBeNull()

    fireEvent.keyDown(within(main).getByRole('option', { name: /^v1/ }), {
      key: 'ArrowRight',
    })
    expect(await within(main).findByText('[Chorus]')).toBeInTheDocument()
  })

  it('says the words, the lines and how far a row moved from the one it came from', async () => {
    const { main } = await openVersions()
    const row = within(main).getByRole('option', { name: /Second pass/ })
    // Headers are not words; four lines came in since the first lyric.
    expect(await within(row).findByText(/13 words · 3 lines/)).toBeInTheDocument()
    expect(within(row).getByText('+4')).toBeInTheDocument()
    expect(within(row).getByText('−0')).toBeInTheDocument()
  })

  it('marks what changed since the version it came from, and puts that one beside it on a press', async () => {
    const { main, header } = await openVersions()
    // The chorus came in with the second pass: a bar in its margin.
    expect(header.closest('[data-line]')?.className).toContain('before:bg-good')
    expect(
      screen.getByText('Lanterns on the water').closest('[data-line]')?.className ?? '',
    ).not.toContain('before:bg-good')

    const since = within(main).getByRole('button', { name: /since v1/ })
    // An item of the bar's own row, which wraps before it, rather than of the
    // name's box, which let it run into the button beside it (v0.204).
    expect(
      within(since.parentElement!).getByRole('button', { name: en.versions.view }),
    ).toBeVisible()
    fireEvent.click(since)
    // The first lyric stands beside the text, and the margin steps aside
    // for the comparison's own marks.
    expect(
      await within(main).findAllByRole('button', { name: en.versions.stopComparing }),
    ).not.toHaveLength(0)
    expect(within(main).queryByRole('button', { name: /since v1/ })).toBeNull()
  })

  it('keeps the lane a link opened when a version in it is clicked', async () => {
    // A link to a style prompt opens the style lane. Clicking a row there fell
    // back to the first lane and its newest text, because only a pick by hand
    // told the panel which lane it was in.
    const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.style}`)
    await settled(client)
    const main = await screen.findByRole('main')
    const prompt = 'warm synth pop, slow build, airy female vocal'
    await within(main).findByText(prompt)
    const lanes = within(main).getByRole('group', { name: en.versions.lanes })
    expect(within(lanes).getByRole('button', { name: /^Style prompt/ })).toHaveAttribute(
      'aria-pressed',
      'true',
    )

    fireEvent.click(within(main).getByRole('option', { name: /^v1/ }))
    expect(await within(main).findByText(prompt)).toBeInTheDocument()
    expect(within(lanes).getByRole('button', { name: /^Style prompt/ })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
  })

  // Walk of 15.12 (v0.204): a song made after reading another's style prompt
  // opened its first editor as "New version · Style prompt".
  it("opens a work with no version on its kind's first lane, not the one kept", async () => {
    const workspace = studio()
    const blank = { ...workspace.works.find((one) => one.id === IDS.draft)!, id: 'w-blank' }
    workspace.works.push({ ...blank, title: 'A blank song', current_version_id: null })
    mockBackend(answersFor(workspace))
    keepInSpace('versions.lane.song', 'style')
    try {
      const { client } = renderApp('/works/w-blank/versions')
      await settled(client)
      const main = await screen.findByRole('main')
      const lanes = await within(main).findByRole('group', { name: en.versions.lanes })
      expect(within(lanes).getByRole('button', { name: /^Lyrics/ })).toHaveAttribute(
        'aria-pressed',
        'true',
      )
    } finally {
      sessionStorage.clear()
    }
  })

  it('marks a style prompt main, and offers it only where a version is no draft', async () => {
    // Since v0.99 a style prompt cannot be the work's current text, and with
    // that went the only way to say which one the song is made with. A role
    // that is no draft has a main version instead (v0.100.3).
    const studio_ = studio()
    const backend = mockBackend({
      ...answersFor(studio_),
      set_main_version: ({ versionId }) => ({ id: versionId }),
    })
    const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.style}`)
    await settled(client)
    const main = await screen.findByRole('main')
    await within(main).findByText('warm synth pop, slow build, airy female vocal')

    fireEvent.click(within(main).getByRole('button', { name: en.versions.setMain }))
    await settled(client)

    expect(backend.argsOf('set_main_version')).toContainEqual({
      workId: IDS.song,
      versionId: IDS.style,
    })
    expect(within(main).queryByRole('button', { name: en.versions.setCurrent })).toBeNull()
  })

  it('labels the main style prompt and offers nothing more for it', async () => {
    const studio_ = studio()
    const answers = answersFor(studio_)
    const listed = answers.list_versions
    mockBackend({
      ...answers,
      list_versions: async (args) =>
        ((await listed?.(args)) as { id: string; is_main: boolean }[]).map((version) => ({
          ...version,
          is_main: version.id === IDS.style,
        })),
    })
    const { client } = renderApp(`/works/${IDS.song}/versions?version=${IDS.style}`)
    await settled(client)
    const main = await screen.findByRole('main')
    await within(main).findByText('warm synth pop, slow build, airy female vocal')

    expect(within(main).getByText(en.versions.main)).toBeInTheDocument()
    expect(within(main).queryByRole('button', { name: en.versions.setMain })).toBeNull()
  })

  it('offers no main version on a draft', async () => {
    await openVersions()
    const main = await screen.findByRole('main')
    expect(within(main).queryByRole('button', { name: en.versions.setMain })).toBeNull()
  })

  it('narrows the list to names while a review stands beside the text (v0.199)', async () => {
    const workspace = studio()
    workspace.versions.push({
      id: 'v-lanterns-review',
      work_id: IDS.song,
      trial_id: null,
      role: 'review',
      revision: 2,
      label: null,
      meta: {},
      parent_version_id: null,
      created_at: NOW,
      body: 'The chorus lands; the verse wanders.',
    })
    mockBackend(answersFor(workspace))
    const { main } = await openVersions()
    expect(await within(main).findByText('The chorus lands; the verse wanders.')).toBeVisible()

    // Three columns in one tab: the rows keep their names and give up the
    // compare buttons, so the text keeps the most of the width.
    expect(within(main).queryAllByRole('button', { name: en.versions.compare })).toEqual([])

    fireEvent.click(within(main).getByRole('button', { name: en.versions.besideClose }))
    expect(
      within(main).getAllByRole('button', { name: en.versions.compare }).length,
    ).toBeGreaterThan(0)
    expect(within(main).queryByText('The chorus lands; the verse wanders.')).toBeNull()
  })

  it('puts the style prompt beside the lyric it is for, and remembers it (v1.38)', async () => {
    const { main } = await openVersions()
    const prompt = 'warm synth pop, slow build, airy female vocal'
    // Nothing is written about this text, so nothing stands there unasked.
    expect(within(main).queryByText(prompt)).toBeNull()

    const toggle = within(main).getByRole('button', { name: 'Style prompt, beside the text' })
    fireEvent.click(toggle)
    expect(await within(main).findByText(prompt)).toBeVisible()
    expect(toggle).toHaveAttribute('aria-pressed', 'true')

    fireEvent.click(toggle)
    expect(within(main).queryByText(prompt)).toBeNull()
  })

  it('offers the invitation, not a form, in a role of commentary with nothing in it', async () => {
    const { main } = await openVersions()
    const lanes = within(main).getByRole('group', { name: en.versions.lanes })
    fireEvent.click(within(lanes).getByRole('button', { name: /^Review/ }))

    expect(await within(main).findAllByText(en.versions.noCommentary)).not.toHaveLength(0)
    expect(within(main).queryByRole('textbox', { name: en.versions.draftPlaceholder })).toBeNull()
    expect(within(main).queryByRole('button', { name: en.versions.new })).toBeNull()
  })

  it('keeps the text and the caret while the revision typed into an older version is on its way to the list', async () => {
    // v0.265, the owner's paste that landed in the wrong place. The older of
    // two lyrics is opened from the list and typed into; the revision that
    // mints was opened before the list had heard of it, the panel fell back
    // to the newest lyric, and its text stood in the box with the caret at
    // its end - where the next paste went.
    const workspace = studio()
    const answers = answersFor(workspace)
    const backend = mockBackend(answers)
    let release: () => void = () => {}
    let held: Promise<void> | null = null
    backend.answer('create_version', ({ workId, version }: Args) => {
      const asked = version as NewVersion
      const made: Version = {
        trial_id: null,
        id: 'v-lanterns-lyrics-3',
        work_id: workId as string,
        role: asked.role,
        revision: 3,
        label: null,
        body: asked.body,
        meta: {},
        parent_version_id: asked.parent_version_id ?? null,
        created_at: NOW,
      }
      workspace.versions.push(made)
      // The list is slow to say so: the moment the bug lived in, held open.
      held = new Promise((resolve) => (release = resolve))
      return made
    })
    backend.answer('list_versions', async (args: Args) => {
      await held
      return answers.list_versions!(args)
    })
    backend.answer('update_version_body', () => null)

    const { client } = renderApp(`/works/${IDS.song}/versions`)
    await settled(client)
    const main = await screen.findByRole('main')
    fireEvent.click(main.querySelector(`[data-version="${IDS.lyricsFirst}"]`)!)
    await within(main).findByText('floating out of reach')
    fireEvent.click(within(main).getByRole('button', { name: en.versions.edit }))
    const box = await screen.findByRole<HTMLTextAreaElement>('textbox', { name: en.versions.edit })

    const typed = '[Intro: soft piano]\nLanterns on the water\nfloating out of reach'
    fireEvent.change(box, { target: { value: typed } })
    box.setSelectionRange(20, 20)
    fireEvent.keyDown(box, { key: 's', code: 'KeyS', ctrlKey: true })
    await waitFor(() => expect(backend.argsOf('create_version')).toHaveLength(1))
    // Long enough for a version already known to be read and drawn.
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)))

    expect(box).toHaveValue(typed)
    expect(box.selectionStart).toBe(20)

    await act(async () => release())
    await settled(client)
    expect(box).toHaveValue(typed)
    expect(box.selectionStart).toBe(20)
    // And the revision is the open one, once the list shows it.
    expect(main.querySelector('[data-version="v-lanterns-lyrics-3"]')).toHaveAttribute(
      'aria-selected',
      'true',
    )
  })

  it('holds a selection to the column it was begun in, of two texts side by side', async () => {
    // v0.265: a drag begun in one text and strayed over the edge took the
    // neighbour's lines along. The column the press was not in is held out.
    const { client } = renderApp(
      `/works/${IDS.song}/versions?version=${IDS.lyrics}&compare=${IDS.lyricsFirst}`,
    )
    await settled(client)
    const main = await screen.findByRole('main')
    const open = await within(main).findByText('[Chorus]')
    const beside = main.querySelector('aside [data-line]')!
    const column = (node: Element) => node.closest('.unselectable')

    expect(column(open)).toBeNull()
    expect(column(beside)).toBeNull()

    fireEvent.mouseDown(beside)
    expect(column(open)).not.toBeNull()
    expect(column(beside)).toBeNull()

    fireEvent.mouseDown(open)
    expect(column(open)).toBeNull()
    expect(column(beside)).not.toBeNull()
  })
})
