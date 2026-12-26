import { describe, expect, it } from 'vitest'
import { modelName } from '@/lib/models'

describe('modelName', () => {
  it.each([
    ['claude-haiku-5-5-20260901', 'haiku 5.5'],
    ['claude-opus-5-6', 'opus 5.6'],
    ['claude-sonnet-5', 'sonnet 5'],
    ['claude-sonnet-5-20260101', 'sonnet 5'],
    ['sonnet', 'sonnet'],
    ['some-other-model:latest', 'some-other-model:latest'],
  ])('says %s as %s', (full, said) => {
    expect(modelName(full)).toBe(said)
  })
})
