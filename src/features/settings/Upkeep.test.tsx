import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Examination } from '@/lib/api/types'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * Looking after the space, in Settings → Data (v0.114): the copies kilna
 * keeps and putting one back, and the examination. The backend's own tests
 * hold what a restore and an examination do; these hold that the window asks
 * for the copy the person pointed at, only after they agreed, and says what
 * an examination found by name.
 */

let backend: Backend

const found: Examination = {
  damage: [],
  dangling: 0,
  ownerless: { count: 0, names: [] },
  lost: {
    count: 3,
    aside: 1,
    files: [
      {
        assetId: 'a-cover',
        name: 'cover-final.png',
        workId: 'w-1',
        workTitle: 'Harbour Lights',
        held: true,
        aside: false,
      },
      {
        assetId: 'a-take',
        name: 'take.wav',
        workId: 'w-1',
        workTitle: 'Harbour Lights',
        held: false,
        aside: false,
      },
      {
        assetId: 'a-frame',
        name: 'still.png',
        workId: 'w-1',
        workTitle: 'Harbour Lights',
        held: true,
        aside: true,
      },
    ],
  },
  stray: { count: 2, names: ['a.bin', 'b.bin'] },
  strayBytes: 2048,
}

beforeEach(() => {
  backend = mockBackend({
    ...answersFor(studio()),
    restore_backup: () => ({
      before: 'C:/workspace/backups/before-restore-2026-09-16T09-00-00.db',
      lost: 0,
      stray: 0,
    }),
    examine_workspace: () => found,
    set_aside_strays: () => ({
      count: 2,
      bytes: 2048,
      folder: 'C:/workspace/set-aside/2026-09-16T09-00-00',
      left: 0,
    }),
    put_back_set_aside: () => 1,
    hand_back_file: () => null,
  })
})

async function openData(): Promise<void> {
  const { client } = renderApp('/settings/data')
  await settled(client)
  await screen.findByText(en.data.backups)
}

describe('looking after the space', () => {
  it('puts back the copy that was pointed at, once it is agreed', async () => {
    await openData()

    fireEvent.click(await screen.findByRole('button', { name: en.data.restoreThis }))
    // Asked first: nothing is sent by the press that opens the question.
    const question = await screen.findByRole('alertdialog')
    expect(backend.argsOf('restore_backup')).toHaveLength(0)

    fireEvent.click(within(question).getByRole('button', { name: en.data.restoreConfirm }))
    await waitFor(() => expect(backend.argsOf('restore_backup')).toHaveLength(1))
    expect(backend.argsOf('restore_backup')[0]).toEqual({
      path: 'C:/workspace/backups/daily-2026-09-15T08-00-00.db',
    })
  })

  it('names what an examination found', async () => {
    await openData()

    fireEvent.click(screen.getByRole('button', { name: en.data.examineAction }))

    expect(
      await screen.findByText(en.data.examined.lost.replace('{{count}}', '3')),
    ).toBeInTheDocument()
    expect(screen.getByText('cover-final.png · Harbour Lights')).toBeInTheDocument()
    expect(screen.getByText('a.bin')).toBeInTheDocument()
    expect(screen.queryByText(en.data.examineClean)).toBeNull()
  })

  // v0.220 (8039 p.1): what the examination finds comes with what to do.
  it('sets the strays aside and examines again', async () => {
    await openData()
    fireEvent.click(screen.getByRole('button', { name: en.data.examineAction }))

    fireEvent.click(await screen.findByRole('button', { name: en.data.examined.setAside }))

    await waitFor(() => expect(backend.argsOf('set_aside_strays')).toHaveLength(1))
    expect(await screen.findByRole('button', { name: en.data.showFolder })).toBeInTheDocument()
    await waitFor(() => expect(backend.argsOf('examine_workspace')).toHaveLength(2))
  })

  it('offers each lost file the way back it has', async () => {
    await openData()
    fireEvent.click(screen.getByRole('button', { name: en.data.examineAction }))

    const putBack = await screen.findByRole('button', {
      name: en.data.examined.putBack.replace('{{count}}', '1'),
    })
    // A copy kilna kept is handed back; a file of a work's folder is found
    // in the folder; one set aside is put back with the others.
    expect(screen.getAllByRole('button', { name: en.data.examined.find })).toHaveLength(1)
    expect(screen.getAllByRole('button', { name: en.data.examined.openWork })).toHaveLength(1)
    expect(screen.getByText(en.data.examined.foundAside)).toBeInTheDocument()

    fireEvent.click(putBack)
    await waitFor(() => expect(backend.argsOf('put_back_set_aside')).toHaveLength(1))
    expect(
      await screen.findByText(en.data.putBackDone.replace('{{count}}', '1')),
    ).toBeInTheDocument()
  })

  // v0.220 (8039 p.2): a copy is the database only; one that parts from the
  // files on disk says so, and the examination opens on them by itself.
  it('examines the space by itself when a restored copy parts from its files', async () => {
    backend.answer('restore_backup', () => ({
      before: 'C:/workspace/backups/before-restore-2026-09-16T09-00-00.db',
      lost: 3,
      stray: 2,
    }))
    await openData()

    fireEvent.click(await screen.findByRole('button', { name: en.data.restoreThis }))
    const question = await screen.findByRole('alertdialog')
    fireEvent.click(within(question).getByRole('button', { name: en.data.restoreConfirm }))

    expect(
      await screen.findByText(
        en.data.restoredApart.replace('{{lost}}', '3').replace('{{stray}}', '2'),
      ),
    ).toBeInTheDocument()
    expect(
      await screen.findByText(en.data.examined.lost.replace('{{count}}', '3')),
    ).toBeInTheDocument()
    expect(backend.argsOf('examine_workspace')).toHaveLength(1)
  })

  it('leaves the examination closed after a copy that agrees with its files', async () => {
    await openData()

    fireEvent.click(await screen.findByRole('button', { name: en.data.restoreThis }))
    const question = await screen.findByRole('alertdialog')
    fireEvent.click(within(question).getByRole('button', { name: en.data.restoreConfirm }))

    await waitFor(() => expect(backend.argsOf('restore_backup')).toHaveLength(1))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull())
    expect(backend.argsOf('examine_workspace')).toHaveLength(0)
  })
})
