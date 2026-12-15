import { describe, expect, it } from 'vitest'
import {
  NAMESPACES,
  PICTURE_TAGS,
  firstProblem,
  givenByOthers,
  normalTags,
  tagProblem,
} from './contractTags'

/* The same tags `cover::contract`'s test holds good and bad. */
describe('a tag of a contract', () => {
  it('is a namespace and a word, and a crop is one there is', () => {
    for (const good of [
      'subject:person',
      'crop:bust',
      'crop:min:waist',
      'crop:max:head',
      'time:night',
      'color:mono',
      'camera:hand-held',
    ]) {
      expect(tagProblem(good)).toBeNull()
    }
    for (const bad of ['', 'person', 'subject:', ':person', 'Subject:Person', 'subject:a person']) {
      expect(tagProblem(bad)).toBe('shape')
    }
    expect(tagProblem('crop:min:knee')).toBe('crop')
    expect(tagProblem('crop:elbow')).toBe('crop')
    expect(tagProblem('color:mono:dark')).toBe('shape')
  })

  it('is tidied as it is stored', () => {
    expect(normalTags([' Subject:Person ', 'subject:person', '', 'time:night'])).toEqual([
      'subject:person',
      'time:night',
    ])
    expect(firstProblem(['subject:person', 'crop:elbow'])).toEqual({
      tag: 'crop:elbow',
      problem: 'crop',
    })
  })

  it('names the namespaces the picture itself speaks, each one a tag can hold', () => {
    expect(NAMESPACES).toEqual(['subject', 'crop', 'scenery', 'title', 'camera', 'color', 'depth'])
    for (const space of NAMESPACES) expect(tagProblem(`${space}:full`)).toBeNull()
  })
})

describe('what the other styles give (v0.205)', () => {
  it('is said once each, in order, in the words a contract keeps', () => {
    expect(
      givenByOthers([
        { provides: ['color:mono', ' Camera:Static '] },
        null,
        {},
        { provides: ['color:mono', 'mood:rain'] },
      ]),
    ).toEqual(['camera:static', 'color:mono', 'mood:rain'])
  })

  it('offers nothing of the picture a well-formed contract could not hold', () => {
    expect(PICTURE_TAGS.filter((tag) => tagProblem(tag) !== null)).toEqual([])
  })
})
