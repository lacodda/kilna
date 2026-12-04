import type { TFunction } from 'i18next'
import type { CoverProblem, StyleType } from '@/lib/api/types'
import { say } from '@/lib/useProfile'

/**
 * A place of a cover or a frame, as a problem names it to a person (v0.175):
 * the label of the style type it stands for - `Lighting`, not `lighting` -
 * and the window's own word for the places no one type fills: the style,
 * the movement, the depth. A place nobody has a word for is said as it is.
 */
export function placeName(place: string, types: readonly StyleType[], t: TFunction): string {
  const type = types.find((one) => one.key === place)
  if (type !== undefined) return say(type.label)
  return t(`cover.placeName.${place}`, { defaultValue: place })
}

/** What a problem says, its place and its set in words. */
export function problemWords(
  problem: CoverProblem,
  types: readonly StyleType[],
  t: TFunction,
): string {
  return t(`cover.problem.${problem.kind}`, {
    ...problem,
    by: 'by' in problem ? (problem.by ?? '') : '',
    ...('place' in problem ? { place: placeName(problem.place, types, t) } : {}),
    ...('set' in problem ? { set: say(problem.set) } : {}),
  })
}
