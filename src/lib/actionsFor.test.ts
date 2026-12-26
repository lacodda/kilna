import { describe, expect, it } from 'vitest'
import { actionsFor } from '@/features/assistant/ActionBar'
import { offeredOn } from '@/lib/actions'
import type { PromptTemplate, WorkKind } from '@/lib/api/types'
import { studio } from '@/test/workspace'

function action(over: Partial<PromptTemplate>): PromptTemplate {
  return { key: 'k', label: 'Label', template: 'Do it.', ...over }
}

const KINDS: WorkKind[] = [
  { key: 'song', label: 'Song', version_roles: [{ key: 'lyrics', label: 'Lyrics' }] },
  {
    key: 'video',
    label: 'Clip',
    cover: true,
    scene_blocks: [{ key: 'still', label: 'Still', picture: true }],
  },
]

const profile = (prompts: PromptTemplate[]) => ({ prompts, work_kinds: KINDS })

describe('actionsFor', () => {
  it('offers an action with no kinds on every kind', () => {
    const actions = [action({ key: 'score' })]

    expect(actionsFor(profile(actions), 'video', 'work').map((a) => a.key)).toEqual(['score'])
    expect(actionsFor(profile(actions), 'song', 'work').map((a) => a.key)).toEqual(['score'])
  })

  it('keeps an action off a kind it does not name', () => {
    const actions = [action({ key: 'plot', kinds: ['video'] })]

    expect(actionsFor(profile(actions), 'song', 'work')).toEqual([])
  })

  it('sorts scene actions and work actions into their own bars', () => {
    const actions = [action({ key: 'plot' }), action({ key: 'prompts', scope: 'scene' })]

    expect(actionsFor(profile(actions), 'video', 'work').map((a) => a.key)).toEqual(['plot'])
    expect(actionsFor(profile(actions), 'video', 'scene').map((a) => a.key)).toEqual(['prompts'])
  })

  /* A style action is about a brick of the dictionary, not about a work. Left
     to the `scene ? scene : work` fallback it landed on every card, where it
     would have sent a prompt about nothing. */
  it('keeps a style action off both bars', () => {
    const actions = [action({ key: 'describe-style', scope: 'style' })]

    expect(actionsFor(profile(actions), 'video', 'work')).toEqual([])
    expect(actionsFor(profile(actions), 'video', 'scene')).toEqual([])
  })

  it('offers nothing when the kind is unknown', () => {
    expect(actionsFor(profile([action({ key: 'score' })]), undefined, 'work')).toEqual([])
  })

  /* A form switched off takes the actions that work with it along, and the
     profile still saves (v1.40): they are back the day the form is. */
  it('keeps an action off a kind that lacks what it works with', () => {
    const actions = [
      action({ key: 'board', produces: 'scenes' }),
      action({ key: 'reads', template: 'The board: {scenes}' }),
      action({ key: 'refine', produces: 'conception' }),
      action({ key: 'starred', template: '{starred:research}' }),
    ]
    const keys = (kind: string) => actionsFor(profile(actions), kind, 'work').map((a) => a.key)
    expect(keys('song')).toEqual([])
    expect(keys('video')).toEqual(['board', 'reads'])
  })

  /* An action that names no kinds is for the works that have the text it
     reads or writes (ADR 0214): a new kind breaks nothing. */
  it('keeps an action off a kind that has not the text it reads or writes', () => {
    const actions = [
      action({ key: 'reads', template: '{role:lyrics}' }),
      action({ key: 'writes', produces: 'version:lyrics' }),
      action({ key: 'any', template: '{title}' }),
    ]
    const keys = (kind: string) => actionsFor(profile(actions), kind, 'work').map((a) => a.key)
    expect(keys('song')).toEqual(['reads', 'writes', 'any'])
    expect(keys('video')).toEqual(['any'])
  })

  it('offers each shipped action on every kind it names, as they ship', () => {
    const { config } = studio().profile
    for (const one of config.prompts) {
      for (const kind of one.kinds ?? []) {
        expect(offeredOn(config, one, kind), `${one.key} on ${kind}`).toBe(true)
      }
    }
  })
})
