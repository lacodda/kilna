import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { ProfileConfig, WorkKind } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { openProfilePart } from '@/test/profile'

/*
 * What a kind says about the works made from others (v0.86), edited in the
 * profile's draft: the title a made work takes, the shape of each door's
 * cover - refused in the window when it is not one, so the draft never holds
 * a profile that cannot be saved - and whether the kind plays under a frame.
 */

let backend: Backend
let workspace: Studio

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  // The audio kind alone, and two actions: every box of the profile editor is
  // measured by jsdom on every render, and what is tested here is one kind.
  const config = workspace.profile.config
  config.work_kinds = config.work_kinds.filter((kind) => kind.key === 'audio')
  config.prompts = config.prompts.slice(0, 2)
  backend = mockBackend({
    ...answersFor(workspace),
    update_profile_config: ({ config }) => {
      workspace.profile = { ...workspace.profile, config: config as ProfileConfig }
      return workspace.profile
    },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const bar = () =>
  document.querySelector<HTMLElement>(`[role="toolbar"][aria-label="${en.settings.unsaved}"]`)

async function openProfile() {
  const view = renderApp('/settings/profile')
  await settled(view.client)
  await openProfilePart('Audio')
  const madeTitle = await screen.findByRole('textbox', { name: en.editor.madeTitle })
  return { ...view, madeTitle }
}

/** Save the draft from the bar, and answer with the audio kind as it went. */
async function saveAudio(client: Awaited<ReturnType<typeof openProfile>>['client']) {
  fireEvent.click(within(bar()!).getByRole('button', { name: en.editor.save }))
  await settled(client)
  const [saved] = backend.argsOf('update_profile_config')
  return (saved!.config as ProfileConfig).work_kinds.find((kind) => kind.key === 'audio')!
}

const door = (kind: WorkKind, key: string) => kind.release_kinds!.find((d) => d.key === key)!

describe('the title of a made work', () => {
  it('is written into the draft as one word, and refused without {title}', async () => {
    const { client, madeTitle } = await openProfile()
    expect(madeTitle).toHaveValue('{title} (audio)')

    fireEvent.change(madeTitle, { target: { value: 'Lanterns' } })
    expect(screen.getByText(en.editor.madeTitleNoTitle)).toBeInTheDocument()
    expect(bar(), 'a refused title reached the draft').toBeNull()

    fireEvent.change(madeTitle, { target: { value: '{title} (audio {n})' } })
    expect(screen.queryByText(en.editor.madeTitleNoTitle)).toBeNull()
    expect(bar()).not.toBeNull()

    const audio = await saveAudio(client)
    expect(audio.made_title).toBe('{title} (audio {n})')
  })

  it('is removed when cleared', async () => {
    const { client, madeTitle } = await openProfile()

    fireEvent.change(madeTitle, { target: { value: '' } })

    const audio = await saveAudio(client)
    expect(audio.made_title ?? null).toBeNull()
  })
})

describe("a door's cover shape", () => {
  it('is kept only as two whole numbers with a colon', async () => {
    const { client } = await openProfile()
    const youtube = screen.getByRole('textbox', { name: 'YouTube' })
    expect(youtube).toHaveValue('16:9')

    for (const refused of ['16:', '16x9', '0:9', '4:5:1']) {
      fireEvent.change(youtube, { target: { value: refused } })
      expect(youtube).toHaveValue(refused)
      expect(screen.getByText(en.editor.coverFormatInvalid)).toBeInTheDocument()
      expect(bar(), `${refused} reached the draft`).toBeNull()
    }

    fireEvent.change(youtube, { target: { value: '4:5' } })
    expect(screen.queryByText(en.editor.coverFormatInvalid)).toBeNull()
    // Emptied, a door shows no picture of its own.
    fireEvent.change(screen.getByRole('textbox', { name: 'Streaming' }), { target: { value: '' } })

    const audio = await saveAudio(client)
    expect(door(audio, 'youtube').cover_format).toBe('4:5')
    expect(door(audio, 'streaming').cover_format ?? null).toBeNull()
    // The keys are the document's, and stay as they were.
    expect(audio.release_kinds!.map((d) => d.key)).toEqual(['youtube', 'streaming'])
  })
})

describe("a door's cover title (v0.255)", () => {
  const of = (template: string, door: string, side?: string) =>
    template.replace('{{door}}', door).replace('{{side}}', side ?? '')

  it('says the band, the lines, the run, the smallest letters and the cut, and clears to an empty set', async () => {
    const { client } = await openProfile()
    const rules = screen.getByRole('group', { name: of(en.editor.coverTitleOf, 'YouTube') })

    fireEvent.click(
      within(rules).getByRole('combobox', { name: of(en.editor.coverTitleBandOf, 'YouTube') }),
    )
    const middle = await screen.findByRole('option', { name: en.editor.coverTitleBands.middle })
    fireEvent.pointerDown(middle, { pointerType: 'mouse' })
    fireEvent.click(middle)

    const lines = within(rules).getByRole('textbox', {
      name: of(en.editor.coverTitleLinesOf, 'YouTube'),
    })
    fireEvent.change(lines, { target: { value: '3' } })
    fireEvent.blur(lines)
    const top = within(rules).getByRole('textbox', {
      name: of(en.editor.coverTitleCutOf, 'YouTube', en.editor.coverTitleSides.top),
    })
    fireEvent.change(top, { target: { value: '15' } })
    fireEvent.blur(top)

    const audio = await saveAudio(client)
    expect(door(audio, 'youtube').cover_title).toEqual({
      band: 'middle',
      lines: 3,
      cut: { top: 15, bottom: 0, left: 0, right: 0 },
    })
    expect(door(audio, 'streaming').cover_title ?? null).toBeNull()
  })

  it('takes rules off as an empty set, so a shipped one stays off', async () => {
    workspace.profile.config.work_kinds[0]!.release_kinds![0]!.cover_title = {
      band: 'top',
      align: 'centre',
    }
    const { client } = await openProfile()
    const rules = screen.getByRole('group', { name: of(en.editor.coverTitleOf, 'YouTube') })
    fireEvent.click(within(rules).getByRole('button', { name: en.editor.coverTitleClear }))

    const audio = await saveAudio(client)
    expect(door(audio, 'youtube').cover_title).toEqual({})
  })
})

describe('the file a door is handed', () => {
  it('is named for a door that does not take the finished one, and taken back', async () => {
    const { client } = await openProfile()
    const streaming = screen.getByRole('combobox', {
      name: en.editor.doorFileOf.replace('{{door}}', 'Streaming'),
    })
    fireEvent.click(streaming)
    // Pressed the way a pointer does: Base UI picks on the press.
    const video = await screen.findByRole('option', { name: en.editor.doorFile.video })
    fireEvent.pointerDown(video, { pointerType: 'mouse' })
    fireEvent.click(video)

    const audio = await saveAudio(client)
    expect(door(audio, 'streaming').takes).toBe('video')
    expect(door(audio, 'youtube').takes ?? null).toBeNull()
  })
})

describe('the plugin a door goes out through', () => {
  it('is offered once a publishing plugin is here, and named in the door', async () => {
    backend.answer('list_plugins', () => [
      {
        executable: 'kilna-plugin-demo',
        path: 'C:/plugins/kilna-plugin-demo.exe',
        usable: true,
        reason: null,
        enabled: true,
        settings: {},
        manifest: {
          protocol_version: 1,
          name: 'demo',
          version: '0.1.0',
          description: null,
          descriptions: {},
          settings: [],
          commands: [],
          publish: { service: 'Demo' },
        },
      },
    ])
    const { client } = await openProfile()
    const youtube = await screen.findByRole('combobox', {
      name: en.editor.publisherOf.replace('{{door}}', 'YouTube'),
    })
    expect(youtube).toHaveTextContent(en.editor.byHand)

    fireEvent.click(youtube)
    const demo = await screen.findByRole('option', { name: 'Demo · kilna-plugin-demo' })
    fireEvent.pointerDown(demo, { pointerType: 'mouse' })
    fireEvent.click(demo)

    const audio = await saveAudio(client)
    expect(door(audio, 'youtube').publisher).toBe('kilna-plugin-demo')
    expect(door(audio, 'streaming').publisher ?? null).toBeNull()
  })

  it('is not offered where no plugin publishes', async () => {
    await openProfile()
    expect(screen.queryByText(en.editor.publishers)).toBeNull()
  })
})

describe('a kind with a frame', () => {
  it('says so, and offers nothing to change it', async () => {
    await openProfile()
    expect(screen.getByText(en.editor.frameLine)).toBeInTheDocument()
  })
})
