import { describe, expect, it } from 'vitest'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import { Providers } from '@/app/Providers'
import { DuplicatesDialog } from '@/components/DuplicatesDialog'
import type { DuplicateGroup, Duplicates } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend, type Backend } from '@/test/backend'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The files held twice (v0.190): found by a reading that says how far it has
 * got, one content to a group with the name to keep chosen, and cleaned up -
 * a group at a time, or all at once after a question.
 */

const DIR = 'D:\\media\\songs\\Dawn'

function group(sha256: string, names: string[], keep = 0): DuplicateGroup {
  return {
    size: 2048,
    sha256,
    keep,
    files: names.map((relative, index) => ({
      path: `${DIR}\\${relative.replaceAll('/', '\\')}`,
      relative: `songs/Dawn/${relative}`,
      modified: NOW,
      also: [],
      records:
        index === 0
          ? [{ asset_id: `a-${sha256}`, kind: 'cover', work_id: 'w', title: 'Dawn' }]
          : [],
    })),
  }
}

function open(answers: Record<string, (args: Record<string, unknown>) => unknown>): Backend {
  const backend = mockBackend({
    ...answersFor(studio()),
    merge_files: () => ({ binned: 1, freed: 2048, failed: [] }),
    last_undoable: () => ({ undoable: null, stoppedBy: null }),
    ...answers,
  })
  render(
    <Providers client={createQueryClient()}>
      <DuplicatesDialog open onOpenChange={() => {}} />
    </Providers>,
  )
  return backend
}

const said = (key: string, values: Record<string, string | number>) =>
  Object.entries(values).reduce(
    (text, [name, value]) => text.replace(`{{${name}}}`, String(value)),
    key,
  )

describe('the files held twice', () => {
  it('says how far the reading has got, then keeps the name chosen', async () => {
    let answer: (found: Duplicates) => void = () => {}
    const backend = open({
      find_duplicates: () =>
        new Promise<Duplicates>((resolve) => {
          answer = resolve
        }),
    })
    await waitFor(() => expect(backend.argsOf('find_duplicates')).toEqual([{ workId: null }]))
    await act(() => emit('duplicates:progress', { stage: 'reading', done: 3, of: 10 }))
    expect(
      await screen.findByText(said(en.duplicates.readingOf, { done: 3, of: 10 })),
    ).toBeVisible()

    act(() =>
      answer({
        groups: [group('aa', ['images/still.png', 'raw/still (2).png'])],
        read: 40,
        wasted: 2048,
        truncated: false,
      }),
    )
    const radios = await screen.findAllByRole('radio')
    // The cover is the name kept unless another is chosen.
    expect(radios[0]).toBeChecked()
    // Read across the space, a record says whose it is.
    expect(screen.getByText(`Dawn · ${en.files.role.cover}`)).toBeVisible()

    fireEvent.click(radios[1]!)
    fireEvent.click(screen.getByRole('button', { name: en.duplicates.keepChosen }))
    await waitFor(() =>
      expect(backend.argsOf('merge_files')).toEqual([
        {
          sets: [{ keep: `${DIR}\\raw\\still (2).png`, drop: [`${DIR}\\images\\still.png`] }],
        },
      ]),
    )
    expect(await screen.findByText(/^1 copy sent to the recycle bin/)).toBeVisible()
    expect(await screen.findByText(said(en.duplicates.none_other, { count: 40 }))).toBeVisible()
  })

  it('cleans up every group at once, only once the question is answered', async () => {
    const backend = open({
      find_duplicates: () => ({
        groups: [
          group('aa', ['a.png', 'a (2).png']),
          group('bb', ['b.wav', 'raw/b.wav', 'old/b.wav']),
        ],
        read: 12,
        wasted: 6144,
        truncated: false,
      }),
      merge_files: () => ({ binned: 3, freed: 6144, failed: [] }),
    })
    fireEvent.click(
      await screen.findByRole('button', { name: said(en.duplicates.mergeAll_other, { count: 3 }) }),
    )
    const question = await screen.findByRole('alertdialog')
    expect(backend.argsOf('merge_files')).toEqual([])

    fireEvent.click(within(question).getByRole('button', { name: en.duplicates.mergeAllConfirm }))
    await waitFor(() => expect(backend.argsOf('merge_files')).toHaveLength(1))
    const [{ sets }] = backend.argsOf('merge_files') as [
      { sets: { keep: string; drop: string[] }[] },
    ]
    expect(sets.map((set) => set.drop.length)).toEqual([1, 2])
  })

  it('reads again when some files could not go to the bin', async () => {
    const backend = open({
      find_duplicates: () => ({
        groups: [group('aa', ['a.png', 'a (2).png'])],
        read: 2,
        wasted: 2048,
        truncated: false,
      }),
      merge_files: () => ({
        binned: 0,
        freed: 0,
        failed: [{ path: `${DIR}\\a (2).png`, cause: 'in use' }],
      }),
    })
    fireEvent.click(await screen.findByRole('button', { name: en.duplicates.keepChosen }))
    expect(await screen.findByText(said(en.duplicates.notBinned_one, { count: 1 }))).toBeVisible()
    await waitFor(() => expect(backend.argsOf('find_duplicates')).toHaveLength(2))
  })
})
