import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import type { PromptTemplate } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { TaskPreviewDialog } from '@/features/assistant/TaskPreviewDialog'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend } from '@/test/backend'
import en from '@/i18n/locales/en.json'

/*
 * What a run may read beyond its prompt, said before it starts (v0.108): the
 * same paths its brief will name, and none for a run that reads the web.
 */

const ACTION = { key: 'critique', label: 'Critique', template: '{body}' } as PromptTemplate

function mount(action: PromptTemplate, sight: string[]) {
  const backend = mockBackend({
    preview_task: () => ({ prompt: 'The prompt.', key: 'critique:w1', title: 'Critique' }),
    run_sight: () => sight,
  })
  render(
    <Providers client={createQueryClient()}>
      <TaskPreviewDialog
        open
        onOpenChange={() => {}}
        target={{ on: 'work', workId: 'w1' }}
        action={action}
        onStarted={() => {}}
      />
    </Providers>,
  )
  return backend
}

describe('the preview of a task', () => {
  it('is named for the action in words, whichever way its label is written', async () => {
    // A shipped action's label is a word per language; handed to the
    // sentence as it was, the dialog read "[object Object] — what will be
    // sent" (FR-19 19.4).
    const paired = { ...ACTION, label: { en: 'Critique the lyrics', ru: 'Критика текста' } }
    mount(paired as PromptTemplate, [])

    expect(
      await screen.findByRole('heading', { name: 'Critique the lyrics — what will be sent' }),
    ).toBeVisible()
  })

  it('names what the run may also read, when the setting opens anything', async () => {
    mount(ACTION, ['C:/media/songs/tide', 'C:/workspace/media/a.png'])

    expect(await screen.findByText('C:/media/songs/tide')).toBeVisible()
    expect(screen.getByText('C:/workspace/media/a.png')).toBeVisible()
    expect(screen.getByText(en.assistant.sightTitle)).toBeVisible()
  })

  it('says nothing of it when the setting opens nothing', async () => {
    const backend = mount(ACTION, [])

    expect(await screen.findByText('The prompt.')).toBeVisible()
    await waitFor(() => expect(backend.argsOf('run_sight')).toHaveLength(1))
    expect(screen.queryByText(en.assistant.sightTitle)).toBeNull()
  })

  it('does not ask for a run that reads the web: it has no file tools', async () => {
    const backend = mount({ ...ACTION, web: true }, ['C:/media/songs/tide'])

    expect(await screen.findByText('The prompt.')).toBeVisible()
    expect(backend.argsOf('run_sight')).toEqual([])
    expect(screen.queryByText(en.assistant.sightTitle)).toBeNull()
  })
})

describe('the preview of phrases that go as several runs', () => {
  const batch = (first: string, last: string, phrases: number) => ({
    composed: { prompt: `Explain ${first}.`, key: first, title: 'Explain' },
    phrases,
    first,
    last,
  })
  const phrases = (batches: ReturnType<typeof batch>[], slots: number) => {
    const onStarted = vi.fn()
    const backend = mockBackend({
      preview_phrases_task: () => ({ batches, slots }),
      start_phrases_task: () => ({ started: [{ chatId: 'c1', title: 'Explain' }], queued: 1 }),
    })
    render(
      <Providers client={createQueryClient()}>
        <TaskPreviewDialog
          open
          onOpenChange={() => {}}
          target={{ on: 'phrases', composition: 'style', phrases: [{ phrase: 'felt', count: 1 }] }}
          action={ACTION}
          onStarted={onStarted}
        />
      </Providers>,
    )
    return { backend, onStarted }
  }

  it('is turned from one to the next, and says how many start at once', async () => {
    const { backend } = phrases(
      [
        batch('analog tape', 'hushed choir', 40),
        batch('iron gate', 'slow bow', 40),
        batch('tin', 'wax', 7),
      ],
      2,
    )
    expect(await screen.findByText('Explain analog tape.')).toBeVisible()
    expect(screen.getByText('Run 1 of 3')).toBeVisible()
    expect(screen.getByText('87 phrases, 3 runs: 2 start now, 1 waits for a slot.')).toBeVisible()
    expect(screen.getByRole('button', { name: en.assistant.batches.previous })).toBeDisabled()

    const next = screen.getByRole('button', { name: en.assistant.batches.next })
    fireEvent.click(next)
    expect(screen.getByText('Explain iron gate.')).toBeVisible()
    fireEvent.click(next)
    expect(screen.getByText('Run 3 of 3')).toBeVisible()
    expect(next).toBeDisabled()

    fireEvent.click(screen.getByRole('button', { name: 'Start 3 runs' }))
    await waitFor(() => expect(backend.argsOf('start_phrases_task')).toHaveLength(1))
  })

  it('is one message with nothing to turn when they fit in one run', async () => {
    phrases([batch('felt', 'felt', 1)], 3)
    expect(await screen.findByText('Explain felt.')).toBeVisible()
    expect(screen.queryByRole('group', { name: en.assistant.batches.title })).toBeNull()
    expect(screen.getByRole('button', { name: en.assistant.previewStart })).toBeEnabled()
  })
})
