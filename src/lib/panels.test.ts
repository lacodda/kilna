import { describe, expect, it } from 'vitest'
import type { ProfileConfig } from '@/lib/api/types'
import { kindPanel, moved, offeredIn, panelsOf, wideOf, withPanels, type Panel } from '@/lib/panels'

type Laid = Pick<ProfileConfig, 'dashboard' | 'work_kinds'>

const kinds = ['song', 'video'].map((key) => ({ key })) as ProfileConfig['work_kinds']
const shipped: Laid = { work_kinds: kinds }
const ids = (panels: readonly Panel[]) => panels.map(({ id }) => id)

describe('the panels of the dashboard', () => {
  it('ships the week and a panel a kind, and follows the profile as kinds come', () => {
    expect(ids(panelsOf(shipped, 'lead'))).toEqual(['week', 'kind:song', 'kind:video'])
    expect(offeredIn(shipped, 'lead')).toEqual([])
    expect(offeredIn(shipped, 'side')).toContain('comments')
  })

  it('draws what was laid out: once each, in order, an emptied column empty', () => {
    const laid: Laid = {
      work_kinds: kinds,
      dashboard: {
        lead: [
          { id: 'kind:video', view: 'cover', size: 'm' },
          { id: 'kind:gone' },
          { id: 'kind:video' },
          { id: 'week', view: 'from-a-later-build' },
        ],
        side: [],
      },
    }
    expect(panelsOf(laid, 'lead')).toEqual([
      { id: 'kind:video', view: 'cover', half: true },
      { id: 'week', view: 'tile', half: false },
    ])
    expect(offeredIn(laid, 'lead')).toEqual(['kind:song'])
    expect(panelsOf(laid, 'side')).toEqual([])
  })

  it('writes one column, and keeps a panel it does not know', () => {
    const laid: Laid = {
      work_kinds: kinds,
      dashboard: { lead: [{ id: 'from-a-later-build' }, { id: 'week' }] },
    }
    const next = withPanels(laid, 'lead', [
      { id: kindPanel('song'), view: 'table', half: true },
      { id: 'week', view: 'tile', half: false },
    ])
    expect(next.dashboard).toEqual({
      lead: [
        { id: 'kind:song', view: 'table', size: 'm' },
        { id: 'week' },
        { id: 'from-a-later-build' },
      ],
    })
  })

  it('moves a panel to a place', () => {
    const panels = panelsOf(shipped, 'lead')
    expect(ids(moved(panels, 'kind:video', 0))).toEqual(['kind:video', 'week', 'kind:song'])
    expect(ids(moved(panels, 'week', 1))).toEqual(['kind:song', 'week', 'kind:video'])
  })

  it('stands two halves in a row, and gives a lone half the width', () => {
    const row = (...halves: boolean[]) =>
      [
        ...wideOf(halves.map((half, at) => ({ id: String(at), view: 'tile' as const, half }))),
      ].sort()
    expect(row(true, true)).toEqual([])
    expect(row(true, false, true)).toEqual(['0', '1', '2'])
    expect(row(true, true, true)).toEqual(['2'])
  })
})
