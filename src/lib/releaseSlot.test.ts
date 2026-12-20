import { beforeAll, describe, expect, it } from 'vitest'
import i18n from '@/i18n'
import en from '@/i18n/locales/en.json'
import { formatDay } from '@/lib/format'
import { slotChange } from '@/lib/releaseSlot'

describe('slotChange', () => {
  beforeAll(() => i18n.changeLanguage('en'))
  const words = (was: object, becomes: object) => slotChange({ was, becomes }, i18n.t)
  const day = formatDay('2027-01-10')

  it('says a day alone while neither side names an hour', () => {
    expect(words({}, { day: '2027-01-10' })).toEqual({
      was: en.releases.unscheduled,
      becomes: day,
    })
  })

  // A cleared hour read as the same day twice: what changed was not said.
  it('says the hour given up for the usual one', () => {
    expect(
      words({ day: '2027-01-10', time: '18:30', zone: 'Europe/Madrid' }, { day: '2027-01-10' }),
    ).toEqual({
      was: `${day}, 18:30 (Europe/Madrid)`,
      becomes: `${day}, ${en.releases.proposals.usualHour}`,
    })
  })
})
