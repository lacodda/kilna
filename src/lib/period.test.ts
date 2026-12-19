import { describe, expect, it } from 'vitest'
import { dayOfStamp, inPeriod, monthsOf, readPeriod } from '@/lib/period'

describe('readPeriod', () => {
  it('reads a year, a month and a day, either way round', () => {
    expect(readPeriod('2024')).toBe('2024')
    expect(readPeriod('2024-03')).toBe('2024-03')
    expect(readPeriod('2024/3')).toBe('2024-03')
    expect(readPeriod('03.2024')).toBe('2024-03')
    expect(readPeriod('15.3.2024')).toBe('2024-03-15')
  })

  it('refuses what is not one', () => {
    for (const text of ['', 'march', '24', '2024-13', '2024-00', '32.01.2024', '2024-1-2-3']) {
      expect(readPeriod(text), text).toBeUndefined()
    }
  })
})

describe('inPeriod', () => {
  it('holds the days written with it in front, and no other', () => {
    expect(inPeriod('2024-03-15', '2024')).toBe(true)
    expect(inPeriod('2024-03-15', '2024-03')).toBe(true)
    expect(inPeriod('2024-03-15', '2024-03-15')).toBe(true)
    expect(inPeriod('2024-03-15', '2024-04')).toBe(false)
    // A day only known to its month lies in the month, not in a day of it.
    expect(inPeriod('2024-03', '2024-03')).toBe(true)
    expect(inPeriod('2024-03', '2024-03-01')).toBe(false)
  })
})

describe('dayOfStamp', () => {
  it('keeps a day and takes a moment to the day it fell on here', () => {
    expect(dayOfStamp('2024-03-15')).toBe('2024-03-15')
    const at = new Date(2024, 2, 15, 23, 30)
    expect(dayOfStamp(at.toISOString())).toBe('2024-03-15')
  })
})

describe('monthsOf', () => {
  it('counts a list once a month, newest first', () => {
    expect(monthsOf([['2024-03-01', '2024-03-20', '2024-02-02'], ['2024-03-05'], []])).toEqual([
      ['2024-03', 2],
      ['2024-02', 1],
    ])
  })
})
