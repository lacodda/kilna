import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, createEvent, fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Trial, TrialBoard, TrialCard } from '@/lib/api/types'
import { forgetDock } from '@/lib/dock'
import { forgetStyleEditor } from '@/lib/styleEditor'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, IDS, NOW, studio, type Studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The board of trials on an experiment's card (v0.95, ADR 0061): what the
 * window asks the backend for when a person sweeps the field, judges a
 * trial, varies it, or takes a kept one into a song. What lands on the board
 * is the backend's; these hold the window to what it sends.
 */

/** What the window hears of files held over it and dropped on it. */
type Dropped = (event: {
  payload: { type: string; paths: string[]; position: { x: number; y: number } }
}) => void
let drop: Dropped = () => {}
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: (heard: Dropped) => {
      drop = heard
      return Promise.resolve(() => {})
    },
  }),
}))

const LAB = IDS.lab

let backend: Backend
let workspace: Studio

function trial(id: string, over: Partial<Trial> = {}): Trial {
  return {
    id,
    profile_id: IDS.profile,
    work_id: LAB,
    series: 'A sweep of the field',
    position: 1,
    parent_id: null,
    angle: `angle ${id}`,
    body: `amen break, fuzz bass, ${id}`,
    bricks: [],
    reference: '',
    outcome: '',
    verdict: null,
    source_version_id: null,
    run_first: false,
    created_at: '2026-10-01T10:00:00Z',
    updated_at: '2026-10-01T10:00:00Z',
    ...over,
  }
}

function card(one: Trial, over: Partial<TrialCard> = {}): TrialCard {
  return {
    trial: one,
    takes: [],
    offered: [],
    harvest: [],
    lost_anchors: [],
    source: null,
    ...over,
  }
}

function board(cards: TrialCard[], over: Partial<TrialBoard> = {}): TrialBoard {
  return {
    work_id: LAB,
    anchors: ['fuzz bass'],
    harvest_role: 'style',
    harvest_kinds: ['song'],
    composition: 'sound',
    judged: 'heard',
    series: [...new Set(cards.map((one) => one.trial.series))],
    trials: cards,
    ...over,
  }
}

beforeEach(() => {
  localStorage.clear()
  forgetDock()
  forgetStyleEditor()
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  workspace = studio()
  backend = mockBackend({
    ...answersFor(workspace),
    start_lab_task: ({ id, action }) => ({
      chatId: 'chat-trials',
      runId: 'run-trials',
      taskKey: `${action as string}:lab:${id as string}:-:vary:A sweep of the field`,
      title: 'Propose trials',
    }),
    judge_trial: ({ id, verdict }) => ({ ...trial(id as string), verdict }),
    vary_trial: ({ id, angle }) =>
      trial('child', { parent_id: id as string, angle: angle as string }),
    harvest_trial: ({ id, workId }) => ({
      id: 'v-harvest',
      work_id: workId,
      role: 'style',
      revision: 2,
      label: null,
      body: 'amen break',
      meta: {},
      parent_version_id: null,
      trial_id: id,
      created_at: NOW,
    }),
    update_trial: ({ id }) => trial(id as string),
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function openBoard() {
  const { client } = renderApp(`/works/${LAB}/trials`)
  await screen.findByRole('button', { name: new RegExp(en.trials.new) })
  await settled(client)
}

describe('the board of trials', () => {
  it('sweeps the field from an empty board', async () => {
    await openBoard()
    expect(screen.getByText(en.trials.emptyBoard)).toBeInTheDocument()

    fireEvent.click(screen.getAllByRole('button', { name: en.trials.sweepGo })[0]!)
    await waitFor(() => expect(backend.argsOf('start_lab_task')).toHaveLength(1))
    expect(backend.argsOf('start_lab_task')[0]).toEqual({
      id: LAB,
      action: 'propose-trials',
      request: { count: 6, series: en.trials.series.sweep, around: null, fix: false },
    })
  })

  it('lists the series as a tree, and judges the open trial', async () => {
    backend.answer('trial_board', () =>
      board([
        card(trial('core', { position: 1 })),
        card(trial('slower', { position: 2, parent_id: 'core' }), {
          lost_anchors: ['fuzz bass'],
        }),
      ]),
    )
    await openBoard()

    const list = screen.getByRole('region', { name: 'A sweep of the field' })
    expect(within(list).getByRole('button', { name: /angle core/ })).toBeInTheDocument()
    fireEvent.click(within(list).getByRole('button', { name: /angle slower/ }))

    // The open one has lost an anchor, and says which.
    expect(await screen.findByText(en.trials.lost)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('radio', { name: en.trials.verdict.keep }))
    await waitFor(() =>
      expect(backend.argsOf('judge_trial')).toEqual([{ id: 'slower', verdict: 'keep' }]),
    )
  })

  it('varies the open trial with what is to move', async () => {
    backend.answer('trial_board', () => board([card(trial('core'))]))
    await openBoard()

    fireEvent.click(screen.getByRole('button', { name: en.trials.more }))
    fireEvent.click(await screen.findByRole('menuitem', { name: en.trials.vary }))
    const dialog = await screen.findByRole('dialog', { name: en.trials.varyTitle })
    fireEvent.change(within(dialog).getByRole('textbox', { name: en.trials.angle }), {
      target: { value: 'denser' },
    })
    fireEvent.click(within(dialog).getByRole('button', { name: en.trials.vary }))

    await waitFor(() =>
      expect(backend.argsOf('vary_trial')).toEqual([{ id: 'core', angle: 'denser', series: null }]),
    )
  })

  it('takes a kept trial into a song, beside its current style', async () => {
    backend.answer('trial_board', () => board([card(trial('kept', { verdict: 'keep' }))]))
    await openBoard()

    fireEvent.click(await screen.findByRole('button', { name: en.trials.intoWork }))
    const picker = await screen.findByRole('dialog')
    fireEvent.click(await within(picker).findByText('Paper Lanterns'))

    await waitFor(() =>
      expect(backend.argsOf('harvest_trial')).toEqual([
        { id: 'kept', workId: IDS.song, label: null, makeCurrent: false },
      ]),
    )
  })

  it('takes the sounds dropped on the open trial, and says what was no sound', async () => {
    backend.answer('trial_board', () => board([card(trial('heard'))]))
    backend.answer('attach_asset', () => ({}))
    await openBoard()

    act(() =>
      drop({
        payload: {
          type: 'drop',
          paths: ['D:/in/take 1.mp3', 'D:/in/cover.png', 'D:/in/take 2.wav'],
          position: { x: 0, y: 0 },
        },
      }),
    )
    await waitFor(() =>
      expect(backend.argsOf('attach_asset')).toEqual([
        { source: 'D:/in/take 1.mp3', asset: { trial_id: 'heard' }, twin: null },
        { source: 'D:/in/take 2.wav', asset: { trial_id: 'heard' }, twin: null },
      ]),
    )
    expect(
      await screen.findByText(en.trials.notSounds_one.replace('{{count}}', '1')),
    ).toBeInTheDocument()
  })

  it('opens the take that has just been added in the player', async () => {
    const take = (name: string) => ({
      id: name,
      profile_id: IDS.profile,
      work_id: null,
      release_id: null,
      trial_id: 'heard',
      kind: 'audio',
      path: `C:/ws/media/${name}`,
      label: null,
      original_name: name,
      style_brick_id: null,
      note_id: null,
      canon_fact_id: null,
      created_at: NOW,
      size_bytes: 1024,
      modified_at: NOW,
    })
    let takes = [take('first.mp3')]
    backend.answer('trial_board', () => board([card(trial('heard'), { takes })]))
    backend.answer('attach_asset', ({ source }) => {
      takes = [...takes, take((source as string).split('/').at(-1)!)]
      return takes.at(-1)
    })
    await openBoard()
    expect(await screen.findByText('first.mp3')).toBeVisible()

    act(() =>
      drop({ payload: { type: 'drop', paths: ['D:/in/second.mp3'], position: { x: 0, y: 0 } } }),
    )
    expect(await screen.findByText('second.mp3')).toBeVisible()
    expect(screen.queryByText('first.mp3')).toBeNull()
  })

  it('takes a sound pasted while the trial is open, and leaves pasted words alone', async () => {
    backend.answer('trial_board', () => board([card(trial('heard'))]))
    backend.answer('paste_trial_take', () => ({}))
    await openBoard()
    // The bytes are the request's body, and whose they are is in its header.
    const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: unknown } })
      .__TAURI_INTERNALS__
    const sent = vi.spyOn(internals as { invoke: (...args: unknown[]) => unknown }, 'invoke')

    const paste = (files: File[]) => {
      const box = screen.getByRole('textbox', { name: en.trials.body })
      const event = createEvent.paste(box, { clipboardData: { files } })
      fireEvent(box, event)
      return event
    }
    expect(paste([]).defaultPrevented).toBe(false)
    expect(paste([new File(['x'], 'shot.png', { type: 'image/png' })]).defaultPrevented).toBe(false)
    expect(paste([new File([Uint8Array.of(1, 2)], 'Дубль 1.mp3')]).defaultPrevented).toBe(true)

    await waitFor(() => expect(backend.argsOf('paste_trial_take')).toHaveLength(1))
    const [, bytes, options] = sent.mock.calls.find(([cmd]) => cmd === 'paste_trial_take')!
    expect(Array.from(bytes as Uint8Array)).toEqual([1, 2])
    const { take } = (options as { headers: { take: string } }).headers
    expect(take).toMatch(/^[\x20-\x7e]+$/)
    expect(JSON.parse(take)).toEqual({ trialId: 'heard', name: 'Дубль 1.mp3' })
  })

  it('renames a series whole', async () => {
    backend.answer('trial_board', () => board([card(trial('one')), card(trial('two'))]))
    backend.answer('rename_trial_series', () => null)
    await openBoard()

    const name = 'A sweep of the field'
    fireEvent.click(
      screen.getByRole('button', {
        name: en.trials.renameSeriesOf.replace('{{series}}', name),
      }),
    )
    const dialog = await screen.findByRole('dialog', { name: en.trials.renameSeries })
    const box = within(dialog).getByRole('textbox', { name: en.trials.seriesName })
    expect(box).toHaveValue(name)
    fireEvent.change(box, { target: { value: 'The first night' } })
    fireEvent.click(within(dialog).getByRole('button', { name: en.trials.renameSeriesSave }))

    await waitFor(() =>
      expect(backend.argsOf('rename_trial_series')).toEqual([
        { workId: LAB, from: name, to: 'The first night' },
      ]),
    )
  })

  it('moves a trial in its series with Alt and an arrow', async () => {
    backend.answer('trial_board', () =>
      board([card(trial('one')), card(trial('two')), card(trial('three'))]),
    )
    // Never answered here: the row stands where it was put before the write is.
    backend.answer('arrange_trial_series', () => new Promise(() => {}))
    await openBoard()

    const list = screen.getByRole('region', { name: 'A sweep of the field' })
    fireEvent.keyDown(within(list).getByRole('button', { name: /angle three/ }), {
      key: 'ArrowUp',
      altKey: true,
    })
    await waitFor(() =>
      expect(backend.argsOf('arrange_trial_series')).toEqual([
        { workId: LAB, series: 'A sweep of the field', ids: ['one', 'three', 'two'] },
      ]),
    )
    expect(
      within(list)
        .getAllByRole('button', { name: /angle/ })
        .map((row) => /angle (one|two|three)/.exec(row.textContent)?.[1]),
    ).toEqual(['one', 'three', 'two'])
  })

  it('shows what an agent proposed for this board, with its note, until it is answered', async () => {
    const waiting = (over: object) => ({
      message_id: 'm-1',
      chat_id: 'c-1',
      chat_title: 'Claude',
      work_id: LAB,
      kind: 'trials',
      board: null,
      note: 'Slower than the last sweep.',
      created_at: NOW,
      ...over,
    })
    backend.answer('pending_proposals', () => [
      waiting({}),
      waiting({ message_id: 'm-2', work_id: IDS.song, note: 'Of another work.' }),
      waiting({ message_id: 'm-3', kind: 'cards', note: 'For another board.' }),
    ])
    backend.answer('apply_proposal', () => ({}))
    await openBoard()

    const line = (await screen.findByText('Slower than the last sweep.')).closest('li')!
    expect(screen.queryByText('Of another work.')).toBeNull()
    expect(screen.queryByText('For another board.')).toBeNull()
    fireEvent.click(within(line).getByRole('button', { name: en.ideas.putProposed }))
    await waitFor(() =>
      expect(backend.argsOf('apply_proposal')).toEqual([{ messageId: 'm-1', overrides: null }]),
    )
  })

  /** The board with `cards`, and the style editor on the trial `body`. */
  async function buildOn(cards: TrialCard[]) {
    backend.answer('trial_board', () => board(cards))
    const { client } = renderApp(`/works/${LAB}/trials`)
    await settled(client)
    fireEvent.click(await screen.findByRole('button', { name: en.styleEditor.open }))
    const dock = await screen.findByRole('complementary', { name: en.styleEditor.title })
    const line = await within(dock).findByRole('region', { name: en.styleEditor.line })
    fireEvent.click(await within(line).findByRole('button', { name: 'fuzz bass' }))
    fireEvent.click(within(line).getByRole('button', { name: en.styleEditor.remove }))
    return dock
  }

  it('is built phrase by phrase in the style editor, and kept in the trial', async () => {
    const dock = await buildOn([card(trial('t1'))])
    const save = within(dock).getByRole('button', { name: en.styleEditor.saveTrial })
    await waitFor(() => expect(save).toBeEnabled())
    fireEvent.click(save)
    await waitFor(() =>
      expect(backend.argsOf('update_trial')).toEqual([
        { id: 't1', patch: { body: 'amen break, t1', bricks: [] } },
      ]),
    )
  })

  it('offers a variation first once the trial was heard', async () => {
    backend.answer('create_trial', () => trial('t2', { parent_id: 't1' }))
    const dock = await buildOn([card(trial('t1', { outcome: 'Muddy.' }))])
    const [first] = within(dock)
      .getAllByRole('button')
      .filter((one) =>
        [en.styleEditor.saveTrial, en.styleEditor.varyTrial].includes(one.textContent ?? ''),
      )
    expect(first).toHaveTextContent(en.styleEditor.varyTrial)
    await waitFor(() => expect(first).toBeEnabled())
    fireEvent.click(first!)
    await waitFor(() =>
      expect(backend.argsOf('create_trial')).toEqual([
        {
          trial: expect.objectContaining({
            work_id: LAB,
            parent_id: 't1',
            series: 'A sweep of the field',
            body: 'amen break, t1',
          }) as unknown,
        },
      ]),
    )
  })

  /* A lab of texts (v1.40, ADR 0214): the trial is the thing itself, so
     nothing on its card speaks of a generator. */
  it('has no takes and nobody to listen to where trials are read', async () => {
    const read = { judged: 'read', composition: null, harvest_role: 'lyrics' } as const
    backend.answer('trial_board', () =>
      board([card(trial('t1', { body: 'One.\n\nTwo.', reference: '' }))], read),
    )
    await openBoard()
    const body = await screen.findByRole('textbox', { name: en.trials.body })
    expect(body).toHaveAttribute('placeholder', en.trials.bodyPlaceholder_read)
    expect(screen.queryByRole('button', { name: en.trials.addTakes })).not.toBeInTheDocument()
    expect(screen.queryByText(en.trials.reference)).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: new RegExp(en.trials.new) }))
    expect(
      await screen.findByRole('menuitem', { name: en.trials.newFromSong_read }),
    ).toBeInTheDocument()
  })

  it('offers no harvest for a trial not kept', async () => {
    backend.answer('trial_board', () => board([card(trial('open'))]))
    await openBoard()
    expect(screen.queryByRole('button', { name: en.trials.intoWork })).not.toBeInTheDocument()
  })
})
