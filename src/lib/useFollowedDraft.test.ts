// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { act, renderHook } from '@testing-library/react'
import { useFollowedDraft } from '@/lib/useFollowedDraft'

/*
 * A field's draft follows its value when the value changes elsewhere, and
 * keeps what is being typed (v0.258).
 */
describe('useFollowedDraft', () => {
  it('follows a value changed elsewhere while nothing was typed', () => {
    const { result, rerender } = renderHook(({ value }) => useFollowedDraft(value), {
      initialProps: { value: 'Elara' },
    })
    act(() => result.current[1]('Elara North'))
    // The save's answer, then the undo of it.
    rerender({ value: 'Elara North' })
    expect(result.current[0]).toBe('Elara North')
    rerender({ value: 'Elara' })
    expect(result.current[0]).toBe('Elara')
  })

  it('keeps what is being typed over a late answer', () => {
    const { result, rerender } = renderHook(({ value }) => useFollowedDraft(value), {
      initialProps: { value: 'Ela' },
    })
    act(() => result.current[1]('Elara'))
    // An answer to an earlier save arrives while the person types on.
    rerender({ value: 'Elar' })
    expect(result.current[0]).toBe('Elara')
    // Their own save's answer is the value they typed.
    rerender({ value: 'Elara' })
    expect(result.current[0]).toBe('Elara')
    // And from there on the draft follows again.
    rerender({ value: 'Mara' })
    expect(result.current[0]).toBe('Mara')
  })
})
