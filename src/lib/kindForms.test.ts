import { describe, expect, it } from 'vitest'
import type { ProfileConfig, WorkKind } from '@/lib/api/types'
import {
  briefRoles,
  FORMS,
  type FormWords,
  harvestRoles,
  hasForm,
  withForm,
  withoutForm,
} from '@/lib/kindForms'
import { studio } from '@/test/workspace'

const words: FormWords = {
  shots: [{ key: 'wide', label: 'Wide' }],
  blocks: [{ key: 'still', label: 'Still', picture: true }],
  brief: 'Brief',
}

const config = studio().profile.config
const kindOf = (key: string) => config.work_kinds.find((kind) => kind.key === key)!
const bare = (over: Partial<WorkKind> = {}): WorkKind => ({ key: 'essay', label: 'Essay', ...over })
const alone: ProfileConfig = { ...config, work_kinds: [bare()], boards: [] }

describe('the forms of a kind', () => {
  it('switches each form on, and off again', () => {
    for (const form of FORMS) {
      const on = { ...bare(), ...withForm(alone, bare(), form, words) }
      expect(hasForm(on, form), `${form} on`).toBe(true)
      expect(FORMS.filter((one) => hasForm(on, one))).toEqual([form])
      expect(hasForm({ ...on, ...withoutForm(form) }, form), `${form} off`).toBe(false)
    }
  })

  it('starts a storyboard with the words another kind has for its own', () => {
    const board = withForm(config, bare(), 'storyboard', words)
    const first = config.work_kinds.find((kind) => hasForm(kind, 'storyboard'))!
    expect(board.shot_types).toEqual(first.shot_types)
    expect(board.scene_blocks).toEqual(first.scene_blocks)
    expect(withForm(alone, bare(), 'storyboard', words).shot_types).toEqual(words.shots)
  })

  it('gives back what was saved when a form is switched off and on', () => {
    const saved = kindOf('video')
    const off = { ...saved, ...withoutForm('storyboard') }
    expect({ ...off, ...withForm(config, off, 'storyboard', words, saved) }).toEqual({
      ...saved,
      scene_seconds: saved.scene_seconds,
    })
  })

  it('writes a brief in a version that is no draft, made where there is none', () => {
    const drafts = bare({ version_roles: [{ key: 'text', label: 'Text' }] })
    const on = { ...drafts, ...withForm(alone, drafts, 'conception', words) }
    expect(briefRoles(on)).toEqual(['brief'])
    expect(on.conception!.brief).toBe('brief')

    const noted = bare({
      version_roles: [{ key: 'plan', label: 'Plan', counts_as_version: false }],
    })
    const kept = withForm(alone, noted, 'conception', words)
    expect(kept.conception!.brief).toBe('plan')
    expect(kept.version_roles).toBeUndefined()
  })

  it('does not bring back a brief whose version has gone', () => {
    const saved = kindOf('song')
    const gone = {
      ...saved,
      conception: null,
      version_roles: saved.version_roles!.filter((role) => role.key !== saved.conception!.brief),
    }
    const on = { ...gone, ...withForm(config, gone, 'conception', words, saved) }
    expect(briefRoles(on)).toContain(on.conception!.brief)
  })

  it('offers a kept trial the versions of the other kinds alone', () => {
    const lab = config.work_kinds.find((kind) => hasForm(kind, 'lab'))!
    const roles = harvestRoles(config, lab).map((role) => role.key)
    expect(roles).toContain(lab.lab!.harvest)
    expect(new Set(roles).size).toBe(roles.length)
  })
})
