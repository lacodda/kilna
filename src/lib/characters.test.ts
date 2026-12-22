import { describe, expect, it } from 'vitest'
import type { CardSummary, ShelfView } from '@/lib/api/types'
import { companies, isNarrowed, narrowed, NO_FILTER, UNSAID } from '@/lib/characters'
import { castOf } from '@/test/workspace'

const card = (id: string, title: string, drafts = 0) =>
  ({ id, title, aliases: [], drafts }) as unknown as CardSummary
const group = (id: string, name: string) => ({ id, name, note_ids: [] }) as unknown as ShelfView

const wren = castOf(card('wren', 'Wren', 2), {
  part: 'main',
  being: 'human',
  role: 'The ferry keeper',
  groups: ['crew', 'home'],
  reach: 'clips',
  starred: true,
})
const moss = castOf(card('moss', 'Moss'), {
  being: 'animal',
  features: ['A grey muzzle'],
  groups: ['home'],
})
const otto = castOf(card('otto', 'Otto'), { part: 'episodic', being: 'human', voiced: true })
const cast = [wren, moss, otto]
const groups = [group('home', 'Home'), group('crew', 'Crew')]
const names = (people: typeof cast) => people.map((one) => one.card.title)

describe('the characters narrowed', () => {
  it('are found by a name, by who they are and by how they look', () => {
    expect(names(narrowed(cast, { ...NO_FILTER, text: ' FERRY ' }))).toEqual(['Wren'])
    expect(names(narrowed(cast, { ...NO_FILTER, text: 'muzzle' }))).toEqual(['Moss'])
  })

  it('answer to every filter at once, and to the ones nothing was said of', () => {
    expect(names(narrowed(cast, { ...NO_FILTER, being: 'human', voiced: true }))).toEqual(['Otto'])
    expect(names(narrowed(cast, { ...NO_FILTER, part: UNSAID }))).toEqual(['Moss'])
    expect(names(narrowed(cast, { ...NO_FILTER, group: UNSAID }))).toEqual(['Otto'])
    expect(names(narrowed(cast, { ...NO_FILTER, group: 'crew', waiting: true }))).toEqual(['Wren'])
  })

  it('know when nothing is narrowed', () => {
    expect(isNarrowed({ ...NO_FILTER, text: '  ' })).toBe(false)
    expect(isNarrowed({ ...NO_FILTER, starred: true })).toBe(true)
  })
})

describe('the characters under headings', () => {
  const told = (by: Parameters<typeof companies>[1], once = false) =>
    companies(cast, by, groups, once).map(({ key, people }) => [key, ...names(people)])

  it('stand under every group they are in, in the order of the groups', () => {
    expect(told('group')).toEqual([
      ['home', 'Wren', 'Moss'],
      ['crew', 'Wren'],
      [UNSAID, 'Otto'],
    ])
  })

  it('stand once on a map, and a group left empty by it is not drawn', () => {
    expect(told('group', true)).toEqual([
      ['home', 'Wren', 'Moss'],
      [UNSAID, 'Otto'],
    ])
  })

  it('go from the main ones down, those nobody sorted last', () => {
    expect(told('part')).toEqual([
      ['main', 'Wren'],
      ['episodic', 'Otto'],
      [UNSAID, 'Moss'],
    ])
  })
})
