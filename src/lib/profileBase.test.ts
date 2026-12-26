import { describe, expect, it } from 'vitest'
import type { Axis, ProfileConfig, WorkKind } from '@/lib/api/types'
import { asBase, counted, goneFrom, standingOf, wasInBase, withBack } from '@/lib/profileBase'
import { studio } from '@/test/workspace'

const axis = (key: string, weight = 1): Axis => ({
  key,
  label: key,
  weight,
  scale: 10,
  kind: 'scale',
})

/** The studio's profile, and the same with a hand laid on its first kind. */
function pair(change: (mine: ProfileConfig) => void) {
  const base = structuredClone(studio().profile.config)
  base.work_kinds[0]!.axes = [axis('hook'), axis('words'), axis('risk')]
  const mine = structuredClone(base)
  change(mine)
  const at = `work_kinds/${base.work_kinds[0]!.key}`
  return { base, mine, at, kind: `kind:${base.work_kinds[0]!.key}` as const }
}

describe('a profile read against its base', () => {
  it('counts what is changed, added and taken out as its owner’s', () => {
    const { base, mine, kind } = pair((config) => {
      const [hook, words] = config.work_kinds[0]!.axes!
      config.work_kinds[0]!.axes = [{ ...hook!, weight: 2 }, words!, axis('flow')]
    })
    const before = counted(base, base, kind)
    expect(before.own).toBe(0)
    // A weight, an axis of one's own, an axis taken out: three; the base has
    // two rows the less - one changed, one gone.
    expect(counted(base, mine, kind)).toEqual({ base: before.base - 2, own: 3 })
  })

  it('counts a changed field of the kind that is not a list', () => {
    const { base, mine, kind } = pair((config) => {
      config.work_kinds[0]!.folder = '{title} (mine)'
    })
    expect(counted(base, mine, kind).own).toBe(1)
  })

  it('does not call a kind changed when only its statuses are', () => {
    const { base, mine } = pair((config) => {
      config.work_kinds[0]!.statuses = []
    })
    const [was, is] = [base.work_kinds[0]!, mine.work_kinds[0]!]
    expect(standingOf('work_kinds', is, was)).toBe('base')
    const renamed: WorkKind = { ...is, label: 'Tune' }
    expect(standingOf('work_kinds', renamed, was)).toBe('own')
    expect(standingOf('work_kinds', is, undefined)).toBe('added')
  })

  it('gives a kind its word back and leaves the rest of it as it is', () => {
    const { base, mine } = pair((config) => {
      config.work_kinds[0]!.label = 'Tune'
      config.work_kinds[0]!.statuses = []
    })
    const back = asBase('work_kinds', mine.work_kinds[0]!, base.work_kinds[0]!)
    expect(back.label).toEqual(base.work_kinds[0]!.label)
    expect(back.statuses).toEqual([])
  })

  it('drops a field the base has none of when an entry goes back', () => {
    const { at } = pair(() => undefined)
    const mine = { ...axis('hook', 3), description: 'mine' }
    expect(asBase(`${at}/axes`, mine, axis('hook'))).toEqual(axis('hook'))
  })

  it('says what the base had: the word, the number, and how much else', () => {
    const { at } = pair(() => undefined)
    const mine = { ...axis('hook', 3), label: 'Pull', scale: 20 }
    expect(wasInBase(`${at}/axes`, mine, axis('hook'))).toEqual({
      label: 'hook',
      weight: 1,
      others: 1,
    })
  })

  it('returns what was taken out to the place it had', () => {
    const base = [axis('hook'), axis('words'), axis('risk')]
    const mine = [axis('flow'), axis('hook'), axis('risk')]
    expect(goneFrom(base, mine).map((one) => one.key)).toEqual(['words'])
    expect(withBack(mine, base, 'words').map((one) => one.key)).toEqual([
      'flow',
      'hook',
      'words',
      'risk',
    ])
    expect(withBack([axis('risk')], base, 'hook').map((one) => one.key)).toEqual(['hook', 'risk'])
  })
})
