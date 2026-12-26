import type { CheckAnswer, CheckAsked, CheckLine, Plugin } from '@/lib/api/types'
import { offersAt, type Offer } from '@/lib/pluginCommands'

// What plugins say of a work before it goes out (v1.40, ADR 0218).

/** A checking command as the backend is asked about it, in the language its
 *  lines are to be worded in. A command that does not say what it reads reads
 *  the finished file. */
export const askedOf = ({ plugin, command }: Offer, language: string): CheckAsked => ({
  plugin: plugin.executable,
  command: command.key,
  version: plugin.manifest?.version ?? '',
  reads: command.reads ?? ['file'],
  language,
})

/** One plugin that checks: what it is called on the checklist and what it
 *  looks at, whether it is on or not. */
export interface Checker {
  plugin: Plugin
  name: string
  about: string
}

/**
 * The plugins that check works, on or off: the switch beside each is where one
 * is let in and put out. One with a single command goes by the command's name,
 * which says what is checked; one with several by its own.
 */
export function checkersOf(plugins: readonly Plugin[], language: string): Checker[] {
  return plugins.flatMap((plugin) => {
    const offers = offersAt([{ ...plugin, enabled: true }], 'check', language)
    const [only] = offers
    if (only === undefined) return []
    return [
      {
        plugin,
        name: offers.length === 1 ? only.label : (plugin.manifest?.name ?? plugin.executable),
        about: offers
          .map((offer) => (offers.length === 1 ? offer.description : offer.label))
          .filter((word) => word !== undefined)
          .join(', '),
      },
    ]
  })
}

/** A line on the checklist, with the command that said it. */
export interface SaidLine {
  key: string
  line: CheckLine
  offer: Offer
  /** Said of what was there before: the new answer is on its way. */
  old: boolean
}

/** Every line said of a work, in the order its plugins offer them. */
export function linesOf(offers: readonly Offer[], answers: readonly CheckAnswer[]): SaidLine[] {
  return offers.flatMap((offer) => {
    const answer = answerTo(offer, answers)
    return (answer?.lines ?? []).map((line, at) => ({
      key: `${offer.id}:${at}`,
      line,
      offer,
      old: answer?.standing === 'stale',
    }))
  })
}

export const answerTo = (offer: Offer, answers: readonly CheckAnswer[]): CheckAnswer | undefined =>
  answers.find((one) => one.plugin === offer.plugin.executable && one.command === offer.command.key)

/** The next command to ask: the first whose answer no longer holds and which
 *  was not tried on this very file already. */
export function nextToAsk(
  offers: readonly Offer[],
  answers: readonly CheckAnswer[],
  tried: ReadonlySet<string>,
): Offer | undefined {
  return offers.find((offer) => {
    const answer = answerTo(offer, answers)
    return answer?.standing === 'stale' && !tried.has(triedKey(offer, answer))
  })
}

/** What a try is remembered by: the command, and what it was tried on. */
export const triedKey = (offer: Offer, answer: CheckAnswer): string =>
  `${offer.id}:${answer.stamp ?? ''}`
