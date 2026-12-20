import { useMemo } from 'react'
import { useQuery } from '@tanstack/react-query'
import { byDate } from '@/lib/month'
import { queries } from '@/lib/query/queries'
import { labelOf, sayRelease, useProfile } from '@/lib/useProfile'

/** One thing that stands on a day: a release booked or out, or a work's plan. */
export interface Taken {
  /** The release's id, or the plan's. */
  id: string
  workId: string
  title: string
  /** What it is, in words: the kind of work where there is more than one, and
   *  the kind of release. */
  what: string
  /** The hour it goes out at; nothing for a plan and for a kind without one. */
  time: string | null
  planned: boolean
}

/**
 * What every day already holds (v0.246): the calendar, asked from wherever a
 * day is picked. Releases first, as the calendar draws them, then the plans.
 *
 * `except` is what the day is being picked for - its release or its plan. It
 * stands on its day too, and said there it would read as somebody else's.
 */
export function useTakenDays(except?: string): ReadonlyMap<string, readonly Taken[]> {
  const { config } = useProfile()
  const releases = useQuery(queries.calendar())
  const plans = useQuery(queries.workPlans())
  // A plan names its work by id alone; a space without plans asks for nothing.
  const works = useQuery({ ...queries.catalogue(), enabled: (plans.data?.length ?? 0) > 0 })

  return useMemo(() => {
    const titles = new Map(works.data?.map((work) => [work.work_id, work]))
    const taken = [
      ...(releases.data ?? []).map((slot) => ({
        day: slot.scheduled_at,
        id: slot.id,
        workId: slot.work_id,
        title: slot.work_title,
        what: sayRelease(config, slot),
        time: slot.hour?.time ?? null,
        planned: false,
      })),
      ...(plans.data ?? []).flatMap((plan) => {
        const work = titles.get(plan.work_id)
        return work === undefined
          ? []
          : [
              {
                day: plan.scheduled_at,
                id: plan.id,
                workId: plan.work_id,
                title: work.title,
                what: config.work_kinds.length > 1 ? labelOf(config.work_kinds, work.kind) : '',
                time: null,
                planned: true,
              },
            ]
      }),
    ]
    return byDate(
      taken.filter((one) => one.id !== except),
      (one) => one.day,
    )
  }, [config, releases.data, plans.data, works.data, except])
}
