import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import type { Plugin } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { PluginBar } from '@/features/work/PluginBar'
import i18n from '@/i18n'
import type { PluginTarget } from '@/lib/api/plugins'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend, type Backend } from '@/test/backend'
import en from '@/i18n/locales/en.json'

/*
 * Where a plugin's commands stand (v0.108): one on a release at last, a judge on
 * the Score tab, each in the window's language, and none from a plugin the
 * person turned off. A plugin that cannot run no longer says why in the head of
 * every work: it says that it cannot, and where to read why.
 */

const JUDGE: Plugin = {
  executable: 'kilna-plugin-judge',
  path: 'C:/plugins/kilna-plugin-judge.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: {},
  manifest: {
    protocol_version: 1,
    name: 'judge',
    version: '0.1.0',
    description: null,
    descriptions: {},
    settings: [],
    commands: [
      {
        key: 'judge',
        label: 'Judge it',
        labels: { ru: 'Оценить' },
        description: 'Judges along the axes.',
        descriptions: { ru: 'Оценивает по осям.' },
        target: 'score',
      },
      {
        key: 'stats',
        label: 'Fetch the numbers',
        labels: {},
        description: null,
        descriptions: {},
        target: 'release',
      },
    ],
  },
}

let backend: Backend

function mount(
  target: PluginTarget,
  plugins: Plugin[] = [JUDGE],
  answers: Parameters<typeof mockBackend>[0] = {},
) {
  backend = mockBackend({
    list_plugins: () => plugins,
    run_plugin: () => ({
      message: null,
      meta: {},
      files: [],
      finished: null,
      proposed_score: null,
      takes: [],
      pictures: 0,
      quota: null,
    }),
    work_takes: () => ({ takes: [], length: null }),
    ...answers,
  })
  return render(
    <Providers client={createQueryClient()}>
      <MemoryRouter>
        <PluginBar target={target} id="w1" />
      </MemoryRouter>
    </Providers>,
  )
}

beforeEach(async () => {
  await i18n.changeLanguage('en')
})

afterEach(async () => {
  vi.restoreAllMocks()
  await i18n.changeLanguage('en')
})

describe('the plugin bar', () => {
  it('opens the takes a run offered, which wait on the work, and keeps only the one picked', async () => {
    const maker: Plugin = {
      ...JUDGE,
      manifest: {
        ...JUDGE.manifest!,
        commands: [
          {
            key: 'make',
            label: 'Make takes',
            labels: {},
            description: null,
            descriptions: {},
            target: 'work',
          },
        ],
      },
    }
    mount('work', [maker])
    const take = (label: string, file: string, seconds: number, position: number) => ({
      id: `take-${String(position)}`,
      profile_id: 'p',
      work_id: 'w1',
      trial_id: null,
      plugin: maker.executable,
      command: 'make',
      position,
      label,
      url: null,
      seconds,
      note: null,
      files: [file],
      meta: {},
      fetch: null,
      cost: null,
      created_at: '2026-12-18T10:00:00.000Z',
      kept_at: null,
    })
    const offered = [take('Take 1', 'C:/t1.mp3', 181, 0), take('Take 2', 'C:/t2.mp3', 176, 1)]
    let waiting = false
    backend.answer('run_plugin', () => {
      waiting = true
      return {
        message: null,
        meta: {},
        files: [],
        finished: null,
        proposed_score: null,
        takes: offered,
        pictures: 0,
        quota: { used: 10, left: 490, limit: null, unit: 'credits' },
      }
    })
    // The work's length as the backend read it (v0.178).
    backend.answer('work_takes', () => ({
      takes: waiting ? offered : [],
      length: { seconds: 177, corridor: 45 },
    }))
    backend.answer('keep_take', () => ({
      take: { ...offered[1], kept_at: '2026-12-18T10:01:00.000Z' },
      files: ['C:/t2.mp3'],
      finished: 'C:/t2.mp3',
    }))

    fireEvent.click(await screen.findByRole('button', { name: 'Make takes' }))
    const dialog = await screen.findByRole('dialog', { name: 'Takes offered' })
    // Each take is heard before it is kept, and held against the work's length.
    expect(await within(dialog).findByRole('button', { name: 'Play “t1.mp3”' })).toBeInTheDocument()
    expect(within(dialog).getByText('2:56 · -1 s from 2:57 · 1 file')).toBeInTheDocument()
    const keep = within(dialog).getAllByRole('button', { name: 'Keep' })
    fireEvent.click(keep[1]!)
    await waitFor(() => expect(backend.argsOf('keep_take')).toHaveLength(1))
    expect(backend.argsOf('keep_take')[0]).toMatchObject({ id: 'take-1' })
  })

  it('says how many takes wait on the work, and opens them', async () => {
    mount('work', [JUDGE], {
      work_takes: () => ({
        takes: [
          {
            id: 'take-0',
            profile_id: 'p',
            work_id: 'w1',
            trial_id: null,
            plugin: 'kilna-plugin-suno',
            command: 'generate',
            position: 0,
            label: 'Take 1',
            url: 'https://suno.com/song/abc',
            seconds: 180,
            note: null,
            files: [],
            meta: {},
            fetch: { clip: 'abc' },
            cost: { used: 1, left: null, limit: null, unit: 'downloads' },
            created_at: '2026-12-18T10:00:00.000Z',
            kept_at: null,
          },
        ],
        length: null,
      }),
    })

    fireEvent.click(await screen.findByRole('button', { name: '1 take waiting' }))
    const dialog = await screen.findByRole('dialog', { name: 'Takes offered' })
    expect(
      await within(dialog).findByRole('button', { name: 'Fetch and keep · 1 downloads' }),
    ).toBeInTheDocument()
  })

  it('offers on a release what is meant for a release, and only that', async () => {
    mount('release')

    const button = await screen.findByRole('button', { name: 'Fetch the numbers' })
    expect(screen.queryByRole('button', { name: 'Judge it' })).toBeNull()

    fireEvent.click(button)
    await waitFor(() => expect(backend.argsOf('run_plugin')).toHaveLength(1))

    expect(backend.argsOf('run_plugin')[0]).toMatchObject({
      executable: JUDGE.executable,
      command: 'stats',
      target: 'release',
      id: 'w1',
    })
  })

  it('offers a judge on the Score tab, in the window’s language', async () => {
    await i18n.changeLanguage('ru')
    mount('score')

    const button = await screen.findByRole('button', { name: 'Оценить' })

    expect(button).toHaveAttribute('title', 'Оценивает по осям.')
  })

  it('offers nothing from a plugin that was turned off', async () => {
    mount('score', [{ ...JUDGE, enabled: false }])

    await waitFor(() => expect(backend.argsOf('list_plugins')).toHaveLength(1))
    await waitFor(() => expect(screen.queryByRole('group')).toBeNull())
    expect(screen.queryByRole('button', { name: 'Judge it' })).toBeNull()
  })

  it('says that a plugin cannot run and where to read why, not the why', async () => {
    const reason = { key: 'plugins.why.badManifest', params: { cause: 'expected value' } }
    mount('work', [
      { ...JUDGE, executable: 'kilna-plugin-a', usable: false, manifest: null, reason },
      { ...JUDGE, executable: 'kilna-plugin-b', usable: false, manifest: null, reason },
    ])

    const link = await screen.findByRole('link', { name: '2 plugins cannot run' })

    expect(link).toHaveAttribute('href', '/settings/plugins')
    expect(screen.queryByText(/its manifest could not be read/)).toBeNull()
    expect(en.plugins.cannotRun_other).toContain('{{count}}')
  })

  it('says so once on a card: in the head of the work, not on each of its bars', async () => {
    mount('release', [
      {
        ...JUDGE,
        usable: false,
        manifest: null,
        reason: { key: 'plugins.why.refused', params: {} },
      },
    ])

    await waitFor(() => expect(backend.argsOf('list_plugins')).toHaveLength(1))
    await waitFor(() => expect(screen.queryByRole('group')).toBeNull())
    expect(screen.queryByRole('link')).toBeNull()
  })

  it('leaves alone a plugin that cannot run and was turned off', async () => {
    mount('work', [
      {
        ...JUDGE,
        usable: false,
        manifest: null,
        reason: { key: 'plugins.why.refused', params: {} },
        enabled: false,
      },
    ])

    await waitFor(() => expect(backend.argsOf('list_plugins')).toHaveLength(1))
    await waitFor(() => expect(screen.queryByRole('group')).toBeNull())
    expect(screen.queryByRole('link')).toBeNull()
  })
})
