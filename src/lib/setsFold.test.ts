import { describe, expect, it } from 'vitest'
import { OPEN, loadFold, saveFold, withType, type FoldStore } from './setsFold'

function memory(): FoldStore & { held: Map<string, string> } {
  const held = new Map<string, string>()
  return {
    held,
    getItem: (key) => held.get(key) ?? null,
    setItem: (key, value) => {
      held.set(key, value)
    },
  }
}

describe('the folds of the sets panel', () => {
  it('opens whole the first time', () => {
    expect(loadFold(memory())).toEqual(OPEN)
  })

  it('remembers the panel and each type folded', () => {
    const store = memory()
    const fold = withType(withType({ panel: true, types: [] }, 'image-style', true), 'genre', true)
    saveFold(fold, store)
    expect(loadFold(store)).toEqual({ panel: true, types: ['image-style', 'genre'] })
  })

  it('opens a type again without touching the others', () => {
    const fold = { panel: false, types: ['image-style', 'genre'] }
    expect(withType(fold, 'image-style', false)).toEqual({ panel: false, types: ['genre'] })
    expect(withType(fold, 'genre', true).types).toEqual(['image-style', 'genre'])
  })

  it('reads what it cannot understand as open', () => {
    const store = memory()
    store.setItem('kilna.styles.setsFold', '{"panel":"yes"}')
    expect(loadFold(store)).toEqual(OPEN)
    store.setItem('kilna.styles.setsFold', 'not json')
    expect(loadFold(store)).toEqual(OPEN)
  })

  it('survives a store that refuses', () => {
    const refusing: FoldStore = {
      getItem: () => {
        throw new Error('blocked')
      },
      setItem: () => {
        throw new Error('blocked')
      },
    }
    expect(loadFold(refusing)).toEqual(OPEN)
    expect(() => saveFold(OPEN, refusing)).not.toThrow()
  })
})
