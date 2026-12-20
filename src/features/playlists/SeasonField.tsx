import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { PlaylistSeason } from '@/lib/api/types'
import { formatMonthName } from '@/lib/format'
import { daysOfMonth } from '@/lib/playlists'
import { FieldGroup } from '@/components/ui/field'
import { Select } from '@/components/AppSelect'

const two = (value: number) => String(value).padStart(2, '0')
const upTo = (count: number) => Array.from({ length: count }, (_, at) => two(at + 1))

/** The ends of a season as four choices, any of them not made yet. */
interface Ends {
  from: { month: string; day: string }
  to: { month: string; day: string }
}

const endOf = (day: string | undefined) => {
  const [month = '', date = ''] = (day ?? '').split('-')
  return { month, day: date }
}
const endsOf = (season: PlaylistSeason | null): Ends => ({
  from: endOf(season?.from),
  to: endOf(season?.to),
})
const said = ({ month, day }: Ends['from']) =>
  month === '' || day === '' ? null : `${month}-${day}`

/**
 * The part of the year a seasonal playlist is brought forward in: a day and a
 * month at each end, without a year. It is kept once both ends are said.
 */
export function SeasonField({
  season,
  onChange,
}: {
  season: PlaylistSeason | null
  onChange: (season: PlaylistSeason) => void
}) {
  const { t } = useTranslation()
  const [ends, setEnds] = useState(() => endsOf(season))
  // Followed when it moves underneath: an undo, another window.
  const [stored, setStored] = useState(season)
  if (JSON.stringify(stored) !== JSON.stringify(season)) {
    setStored(season)
    setEnds(endsOf(season))
  }

  const set = (which: keyof Ends, change: Partial<Ends['from']>) => {
    const end = { ...ends[which], ...change }
    // The 31st, taken to a month that has none, is its last day.
    if (end.month !== '' && end.day !== '') {
      end.day = two(Math.min(Number(end.day), daysOfMonth(Number(end.month))))
    }
    const next = { ...ends, [which]: end }
    setEnds(next)
    const from = said(next.from)
    const to = said(next.to)
    if (from !== null && to !== null && (from !== season?.from || to !== season.to)) {
      onChange({ from, to })
    }
  }

  return (
    <FieldGroup label={t('playlists.season')} help={t('playlists.seasonHelp')}>
      <div className="flex flex-wrap items-center gap-1.5 text-sm text-dim">
        {(['from', 'to'] as const).map((which) => {
          const { month, day } = ends[which]
          return (
            <span key={which} className="flex items-center gap-1.5">
              {t(`playlists.seasonEnds.${which}`)}
              <Select
                aria-label={t(`playlists.seasonDay.${which}`)}
                value={day}
                onChange={(next) => set(which, { day: next })}
                placeholder={day === '' ? t('playlists.day') : undefined}
                options={upTo(month === '' ? 31 : daysOfMonth(Number(month))).map((one) => ({
                  value: one,
                  label: String(Number(one)),
                }))}
                className="w-18"
              />
              <Select
                aria-label={t(`playlists.seasonMonth.${which}`)}
                value={month}
                onChange={(next) => set(which, { month: next })}
                placeholder={month === '' ? t('playlists.month') : undefined}
                options={upTo(12).map((one) => ({
                  value: one,
                  label: formatMonthName(Number(one)),
                }))}
                className="w-24"
              />
            </span>
          )
        })}
      </div>
    </FieldGroup>
  )
}
