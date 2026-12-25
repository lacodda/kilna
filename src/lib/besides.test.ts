import { describe, expect, it } from 'vitest'
import type { VersionRole, VersionSummary } from '@/lib/api/types'
import { rolesBeside, spokesmanOf } from '@/lib/besides'

const roles: VersionRole[] = [
  { key: 'lyrics', label: 'Lyrics', beside: ['style', 'gone'] },
  { key: 'style', label: 'Style' },
  { key: 'review', label: 'Review', comments_on: 'lyrics' },
]

const keys = (role: string) => rolesBeside(roles, role).map((one) => one.key)

const version = (id: string, fields: Partial<VersionSummary> = {}): VersionSummary => ({
  trial_id: null,
  id,
  work_id: 'w',
  role: 'style',
  revision: 1,
  label: null,
  length: 10,
  parent_version_id: null,
  created_at: '2026-09-01T00:00:00Z',
  is_current: false,
  is_main: false,
  about_version_id: null,
  against_version_id: null,
  ...fields,
})

describe('the roles read side by side', () => {
  it('pair from either side, and leave out a role there is none of', () => {
    expect(keys('lyrics')).toEqual(['style'])
    expect(keys('style')).toEqual(['lyrics'])
    expect(keys('review')).toEqual([])
  })
})

describe('the version a role is read by', () => {
  it('is its main one, then the current one, then the newest', () => {
    const lane = [version('new'), version('current', { is_current: true })]
    expect(spokesmanOf(lane, 'style')?.id).toBe('current')
    expect(spokesmanOf([...lane, version('main', { is_main: true })], 'style')?.id).toBe('main')
    expect(spokesmanOf([version('new'), version('old')], 'style')?.id).toBe('new')
    expect(spokesmanOf(lane, 'lyrics')).toBeNull()
  })
})
