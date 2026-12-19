import { describe, expect, it } from 'vitest'
import i18n from '@/i18n'
import type { Undoable } from '@/lib/api/types'
import { sayUndone } from '@/lib/undone'

const taken = (over: Partial<Undoable>): Undoable => ({
  operationId: 'op',
  action: 'undo.scene.create',
  params: {},
  also: 0,
  whole: false,
  ...over,
})

describe('sayUndone', () => {
  it('says a gesture that named itself by its name, without counting its parts', async () => {
    await i18n.changeLanguage('en')
    expect(sayUndone(taken({ action: 'undo.gesture.keepProposal', also: 3, whole: true }))).toBe(
      "Taken back: keeping the assistant's proposal",
    )
  })

  it('says an unnamed gesture by its last operation and how many went with it', async () => {
    await i18n.changeLanguage('en')
    expect(sayUndone(taken({ also: 3 }))).toBe('Taken back: adding a scene, and 3 more with it')
    expect(sayUndone(taken({}))).toBe('Taken back: adding a scene')
  })

  it('names the work it was about, when the log names one', async () => {
    await i18n.changeLanguage('en')
    const params = { name: 'Harbour lights' }
    expect(sayUndone(taken({ action: 'undo.work.update', params }))).toBe(
      'Taken back: an edit to a work - “Harbour lights”',
    )
    expect(sayUndone(taken({ params: { name: '' } }))).toBe('Taken back: adding a scene')
  })
})
