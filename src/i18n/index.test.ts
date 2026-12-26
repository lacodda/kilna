import { afterEach, describe, expect, it } from 'vitest'
import i18n from '@/i18n'

afterEach(() => i18n.changeLanguage('en'))

describe('a sentence', () => {
  it('ends once, whatever stands at its end', async () => {
    await i18n.changeLanguage('ru')
    const planned = i18n.t('journal.workPlan.created', { title: 'Паром', day: '5 янв. 2027 г.' })
    expect(planned).toBe('«Паром» запланирована на 5 янв. 2027 г.')
    // Not a stop too many: a word that ends in none keeps the sentence's own.
    expect(i18n.t('journal.workPlan.created', { title: 'Паром', day: '5 мая' })).toBe(
      '«Паром» запланирована на 5 мая.',
    )
  })

  it('keeps the dots that are not its end', () => {
    const say = (title: string) => i18n.t('journal.workPlan.created', { title, day: 'May 5' })
    expect(say('Wait...')).toContain('“Wait...”')
    expect(say('C:\\media\\.. and on')).toContain('“C:\\media\\.. and on”')
  })
})
