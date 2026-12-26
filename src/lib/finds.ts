import type { ChosenFind, Find } from '@/lib/api/types'

/**
 * What the person said of the rows a plugin found (v1.40): the ones they took
 * the tick from, and whose the unclear ones are - a work's id, or `null` for a
 * new one. By the row's place in the list, which is what tells two of one
 * title apart.
 */
export interface Answers {
  off: ReadonlySet<number>
  whose: ReadonlyMap<number, { id: string; title: string } | null>
}

export const UNANSWERED: Answers = { off: new Set(), whose: new Map() }

/** Whether the row waits for the person to say whose it is. */
export const asks = (find: Find, at: number, answers: Answers): boolean =>
  find.standing === 'choose' && !answers.whose.has(at)

/** Whether there is something of the row to bring in. */
export function comes(find: Find, at: number, answers: Answers): boolean {
  switch (find.standing) {
    case 'numbers':
    case 'release':
    case 'new':
      return true
    case 'choose':
      return answers.whose.has(at)
    case 'here':
    case 'no_release':
    case 'deleted':
      return false
  }
}

/** Whether the row becomes a work of its own. */
export const isNew = (find: Find, at: number, answers: Answers): boolean =>
  find.standing === 'new' || (find.standing === 'choose' && answers.whose.get(at) === null)

/** The rows ticked, as they are handed over. */
export function chosenOf(
  finds: readonly Find[],
  answers: Answers,
): { chosen: ChosenFind[]; numbers: number; made: number } {
  const chosen: ChosenFind[] = []
  let made = 0
  finds.forEach((find, at) => {
    if (!comes(find, at, answers) || answers.off.has(at)) return
    if (isNew(find, at, answers)) {
      made += 1
      chosen.push({ found: find.found, work_id: null })
      return
    }
    const whose = find.standing === 'choose' ? answers.whose.get(at) : find.work
    chosen.push({ found: find.found, work_id: whose?.id ?? null })
  })
  return { chosen, numbers: chosen.length - made, made }
}
