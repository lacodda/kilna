import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, fireEvent, screen, within } from '@testing-library/react'
import type { CheckAnswer, Plugin, Readiness, ScheduledRelease } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * What plugins say of a work before it goes out (v1.40, ADR 0218): their
 * lines stand among kilna's own, an answer that holds is read and one that
 * does not is asked for again by itself, and each plugin has its switch.
 */

const SOUND: Plugin = {
  executable: 'kilna-plugin-sound',
  path: 'C:/workspace/plugins/kilna-plugin-sound.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: {},
  manifest: {
    protocol_version: 1,
    name: 'sound',
    version: '0.1.0',
    description: null,
    descriptions: {},
    commands: [
      {
        key: 'loudness',
        label: 'Sound',
        labels: {},
        description: 'loudness, silence',
        descriptions: {},
        target: 'check',
      },
    ],
    settings: [],
  },
}

const READINESS: Readiness = {
  checks: [
    { need: { kind: 'cover' }, done: true },
    { need: { kind: 'field', key: 'description' }, done: false },
  ],
  ready: false,
}

const SAID: CheckAnswer = {
  plugin: SOUND.executable,
  command: 'loudness',
  standing: 'fresh',
  stamp: 'one',
  lines: [
    { title: 'Loudness -14.2 LUFS', verdict: 'ok', detail: null, url: null },
    {
      title: 'The music is known',
      verdict: 'warn',
      detail: '1:12-1:31',
      url: 'https://example.com/a',
    },
  ],
  failed: null,
  checked_at: NOW,
}

let backend: Backend

function workspaceWith(answer: CheckAnswer, plugin = SOUND, readiness = READINESS) {
  const answers = answersFor(studio())
  backend = mockBackend({
    ...answers,
    list_plugins: () => [plugin],
    work_checks: () => (plugin.enabled ? [answer] : []),
    run_check: () => ({ ...SAID, stamp: 'two' }),
    set_plugin_enabled: () => null,
    releases_for_work: (args) =>
      (answers.releases_for_work!(args) as ScheduledRelease[]).map((release) => ({
        ...release,
        readiness,
      })),
  })
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function checklist() {
  const { client } = renderApp(`/works/${IDS.video}`)
  await settled(client)
  const list = await screen.findByRole('list', { name: en.readiness.checklist })
  await settled(client)
  const lines = () =>
    within(list)
      .getAllByRole('listitem')
      .map((item) => item.textContent)
  return { client, list, lines }
}

describe('a checklist plugins speak on', () => {
  it('sets what they found among its own lines, and asks nothing that still holds', async () => {
    workspaceWith(SAID)
    const { list, lines } = await checklist()

    expect(lines()).toEqual([
      `${en.readiness.cover}, ${en.readiness.done}`,
      `Description, ${en.readiness.missing}${en.readiness.asked}${en.readiness.write}`,
      `Loudness -14.2 LUFS, ${en.readiness.done}Sound`,
      `The music is known, ${en.readiness.doubtful}1:12-1:31Sound${en.readiness.more}`,
    ])
    expect(
      screen.getByText(en.readiness.heading.replace('{{done}}', '2').replace('{{count}}', '4')),
    ).toBeInTheDocument()
    expect(backend.argsOf('run_check')).toEqual([])
    expect(within(list).queryByTitle(en.readiness.before)).toBeNull()
  })

  it('asks again by itself when the file is another, once', async () => {
    workspaceWith({
      ...SAID,
      standing: 'stale',
      lines: [{ title: '4 s of silence', verdict: 'bad', detail: null, url: null }],
    })
    const { lines } = await checklist()

    expect(backend.argsOf('run_check')).toEqual([
      expect.objectContaining({
        workId: IDS.video,
        asked: {
          plugin: SOUND.executable,
          command: 'loudness',
          version: '0.1.0',
          reads: ['file'],
          language: 'en',
        },
      }),
    ])
    expect(lines().join()).toContain('Loudness -14.2 LUFS')
    expect(lines().join()).not.toContain('4 s of silence')
  })

  it('asks for what still holds only on a press', async () => {
    workspaceWith(SAID)
    const { client } = await checklist()
    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: en.readiness.again }))
    })
    await settled(client)
    expect(backend.argsOf('run_check')).toHaveLength(1)
  })

  it('says why a plugin could not check', async () => {
    workspaceWith({
      ...SAID,
      lines: [],
      failed: { key: 'plugins.why.said', params: { said: 'no ffmpeg' } },
    })
    const { lines } = await checklist()
    expect(lines().at(-1)).toContain(en.readiness.couldNot.replace('{{label}}', 'Sound'))
    expect(backend.argsOf('run_check')).toEqual([])
  })

  it('says a check the place asks for once, by the lines of its plugin', async () => {
    const asked: Readiness = {
      checks: [{ need: { kind: 'check', key: SOUND.executable }, done: false }],
      ready: false,
    }
    workspaceWith({ ...SAID, standing: 'nothing', stamp: null, lines: [] }, SOUND, asked)
    const { lines } = await checklist()
    expect(lines()).toHaveLength(1)
    expect(lines()[0]).toContain(en.readiness.unchecked)
    expect(backend.argsOf('run_check')).toEqual([])
  })

  it('has a switch for each that checks, on or off', async () => {
    workspaceWith(SAID, { ...SOUND, enabled: false })
    const { client, lines } = await checklist()
    expect(lines()).toHaveLength(2)
    await act(async () => {
      fireEvent.click(screen.getByRole('switch', { name: 'Sound' }))
    })
    await settled(client)
    expect(backend.argsOf('set_plugin_enabled')).toEqual([
      expect.objectContaining({ executable: SOUND.executable, enabled: true }),
    ])
  })
})
