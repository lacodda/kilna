import { useTranslation } from 'react-i18next'
import { Plus, X } from 'lucide-react'
import type { ReleaseGoal, ProfileConfig, Rhythm, UsualHour } from '@/lib/api/types'
import type { Weekday } from '@/lib/api/generated/Weekday'
import { WEEKDAYS, clashes, goalChoices, goalKey, goalOf } from '@/lib/rhythm'
import { say } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { TimeField } from '@/components/ui/time-field'
import { NumberField } from '@/components/ui/number-field'

/**
 * How often releases go out, at what hours by kind and day (v0.182), and what
 * a month (v0.111) and a week (v1.36) should hold.
 *
 * The pace is one number and says nothing of what goes out at it; the goals
 * under it say what a month or a week is held to - so many of a tier, so many of a kind
 * of work - and the dashboard says which one is not met. They
 * belong to the rhythm and stand only while there is one: a profile with no
 * pace sets no goals for it.
 */
export function RhythmEditor({
  config,
  onChange,
}: {
  config: Pick<ProfileConfig, 'rhythm' | 'work_kinds'>
  onChange: (rhythm: Rhythm | null) => void
}) {
  const { t } = useTranslation()
  const rhythm = config.rhythm
  return (
    <>
      <FieldGroup label={t('editor.rhythm')} help={t('editor.rhythmHint')}>
        <div className="flex items-center gap-2">
          {/* Wide enough for its unit in every language: "дней между
              выпусками" took the number's room at w-44 (v0.150 live run). */}
          <NumberField
            className="w-72"
            min={1}
            step={1}
            value={rhythm?.every_days ?? null}
            unit={t('editor.rhythmDaysUnit')}
            aria-label={t('editor.rhythmDays')}
            onValueChange={(days) => {
              // Clearing the field removes the rhythm entirely — "no pace"
              // is a valid answer, and the layout button explains it.
              // The rest of the rhythm stays as it is: a new spacing is not a
              // new rhythm.
              onChange(
                days === null
                  ? null
                  : {
                      ...(rhythm ?? { monthly: [] }),
                      every_days: Math.max(1, Math.trunc(days)),
                    },
              )
            }}
          />
        </div>
      </FieldGroup>

      {rhythm != null && <UsualHours config={config} rhythm={rhythm} onChange={onChange} />}

      {/* A grid of weekdays (v0.150, FR-20): the days of the week a release
          goes out on, a month's target, what a month of too many or too few
          does, and the channel's time zone. */}
      {rhythm != null && (
        <FieldGroup label={t('editor.rhythmWeekdays')} help={t('editor.rhythmWeekdaysHint')}>
          <div className="flex flex-col items-start gap-2">
            <ChipGroup
              multiple
              aria-label={t('editor.rhythmWeekdays')}
              value={rhythm.weekdays ?? []}
              onValueChange={(next) =>
                onChange({
                  ...rhythm,
                  weekdays: WEEKDAYS.filter((day) => next.includes(day)),
                })
              }
            >
              {WEEKDAYS.map((day) => (
                <Chip key={day} value={day}>
                  {t(`editor.weekday.${day}`)}
                </Chip>
              ))}
            </ChipGroup>
            {(rhythm.weekdays ?? []).length > 0 && (
              <div className="flex flex-wrap items-center gap-2">
                <NumberField
                  className="w-40"
                  min={1}
                  step={1}
                  value={rhythm.monthly_target ?? null}
                  unit={t('editor.rhythmTargetUnit')}
                  aria-label={t('editor.rhythmTarget')}
                  onValueChange={(count) =>
                    onChange({
                      ...rhythm,
                      monthly_target: count === null ? undefined : Math.max(1, Math.trunc(count)),
                    })
                  }
                />
                <Select
                  className="w-56"
                  value={rhythm.overflow ?? 'keep_all'}
                  aria-label={t('editor.rhythmOverflow')}
                  onChange={(next) =>
                    onChange({ ...rhythm, overflow: next as NonNullable<Rhythm['overflow']> })
                  }
                  options={[
                    { value: 'keep_all', label: t('editor.rhythmOverflowKeep') },
                    { value: 'skip_weakest', label: t('editor.rhythmOverflowSkip') },
                  ]}
                />
                <Select
                  className="w-60"
                  value={rhythm.shortage ?? 'keep_grid'}
                  aria-label={t('editor.rhythmShortage')}
                  onChange={(next) =>
                    onChange({ ...rhythm, shortage: next as NonNullable<Rhythm['shortage']> })
                  }
                  options={[
                    { value: 'keep_grid', label: t('editor.rhythmShortageKeep') },
                    { value: 'add_floating_peak', label: t('editor.rhythmShortageFloat') },
                  ]}
                />
              </div>
            )}
            <label className="flex items-center gap-2 text-sm">
              {t('editor.rhythmZone')}
              <Input
                className="w-56"
                value={rhythm.timezone ?? ''}
                placeholder="Europe/Berlin"
                aria-label={t('editor.rhythmZone')}
                onChange={(event) =>
                  onChange({
                    ...rhythm,
                    timezone:
                      event.target.value.trim() === '' ? undefined : event.target.value.trim(),
                  })
                }
              />
            </label>
          </div>
        </FieldGroup>
      )}

      {/* The two windows of a planned slot (v0.169, FR-11): how early it
          reminds, and how near its day something made from its work must be
          booked to close it. In the profile's file alone until now. */}
      {rhythm != null && (
        <FieldGroup label={t('editor.rhythmPlans')} help={t('editor.rhythmPlansHint')}>
          <div className="flex flex-wrap items-center gap-2">
            <NumberField
              className="w-72"
              min={1}
              step={1}
              value={rhythm.plan_lead_days ?? 7}
              unit={t('editor.rhythmPlanLeadUnit')}
              aria-label={t('editor.rhythmPlanLead')}
              onValueChange={(days) =>
                onChange({
                  ...rhythm,
                  plan_lead_days: days === null ? undefined : Math.max(1, Math.trunc(days)),
                })
              }
            />
            <NumberField
              className="w-72"
              min={0}
              step={1}
              value={rhythm.plan_match_window_days ?? 7}
              unit={t('editor.rhythmPlanWindowUnit')}
              aria-label={t('editor.rhythmPlanWindow')}
              onValueChange={(days) =>
                onChange({
                  ...rhythm,
                  plan_match_window_days: days === null ? undefined : Math.max(0, Math.trunc(days)),
                })
              }
            />
          </div>
        </FieldGroup>
      )}

      {rhythm != null && (
        <>
          <Goals
            config={config}
            span="month"
            goals={rhythm.monthly}
            onChange={(monthly) => onChange({ ...rhythm, monthly })}
          />
          <Goals
            config={config}
            span="week"
            goals={rhythm.weekly ?? []}
            onChange={(weekly) =>
              onChange({ ...rhythm, weekly: weekly.length === 0 ? undefined : weekly })
            }
          />
        </>
      )}
    </>
  )
}

/** What a month (v0.111) or a week (v1.36) is held to: one row a goal - a
 *  tier or a kind of work, and how many releases of it. */
function Goals({
  config,
  span,
  goals,
  onChange,
}: {
  config: Pick<ProfileConfig, 'work_kinds'>
  span: 'month' | 'week'
  goals: ReleaseGoal[]
  onChange: (goals: ReleaseGoal[]) => void
}) {
  const { t } = useTranslation()
  const choices = goalChoices(config)
  const said = (choice: { what: 'tier' | 'kind'; label: string }) =>
    t(choice.what === 'tier' ? 'editor.rhythmGoalTier' : 'editor.rhythmGoalKind', {
      label: choice.label,
    })
  // What no goal counts yet: a span has one goal for each thing counted.
  const taken = new Set(goals.map(goalKey))
  const free = choices.filter((choice) => !taken.has(choice.key))
  const week = span === 'week'
  return (
    <FieldGroup
      label={t(week ? 'editor.rhythmWeekly' : 'editor.rhythmMonthly')}
      help={t(week ? 'editor.rhythmWeeklyHint' : 'editor.rhythmMonthlyHint')}
    >
      <div className="flex flex-col items-start gap-1.5">
        {goals.map((goal, index) => {
          const key = goalKey(goal)
          return (
            <div key={key} className="flex items-center gap-2">
              <Select
                className="w-56"
                value={key}
                aria-label={t('editor.rhythmGoalOf')}
                onChange={(next) =>
                  onChange(
                    goals.map((held, at) => (at === index ? goalOf(next, held.count) : held)),
                  )
                }
                // Its own, and what no other goal counts: two goals of
                // one thing is not a profile the backend keeps.
                options={choices
                  .filter((choice) => choice.key === key || !taken.has(choice.key))
                  .map((choice) => ({ value: choice.key, label: said(choice) }))}
              />
              <NumberField
                className="w-36"
                min={1}
                step={1}
                value={goal.count}
                unit={t(week ? 'editor.rhythmGoalUnitWeek' : 'editor.rhythmGoalUnit')}
                aria-label={t(week ? 'editor.rhythmGoalCountWeek' : 'editor.rhythmGoalCount')}
                onValueChange={(count) =>
                  onChange(
                    goals.map((held, at) =>
                      at === index ? goalOf(key, Math.max(1, Math.trunc(count ?? 1))) : held,
                    ),
                  )
                }
              />
              <Button
                variant="icon"
                size="icon-sm"
                title={t('editor.rhythmGoalRemove')}
                aria-label={t('editor.rhythmGoalRemove')}
                onClick={() => onChange(goals.filter((_, at) => at !== index))}
              >
                <X aria-hidden />
              </Button>
            </div>
          )
        })}
        <Button
          size="sm"
          variant="ghost"
          disabled={free.length === 0}
          onClick={() => {
            const first = free[0]
            if (first !== undefined) onChange([...goals, goalOf(first.key, 1)])
          }}
        >
          <Plus aria-hidden />
          {t('editor.rhythmGoalAdd')}
        </Button>
      </div>
    </FieldGroup>
  )
}

/** A rule as the document keeps it: a kind and days only when said - no kind
 *  is every kind, no days every day. */
function ruleOf(kind: string, days: Weekday[], time: string): UsualHour {
  return { ...(kind === '' ? {} : { kind }), ...(days.length === 0 ? {} : { days }), time }
}

/**
 * The usual hours (v0.182): one row a rule - a kind of work or any, days of
 * the week or every day, and the hour. A release that names no hour of its own
 * goes out at the most fitting rule's; two rules that would both be the most
 * fitting for one release are said here, beside the second, before the
 * backend refuses the profile for them.
 */
function UsualHours({
  config,
  rhythm,
  onChange,
}: {
  config: Pick<ProfileConfig, 'work_kinds'>
  rhythm: Rhythm
  onChange: (rhythm: Rhythm) => void
}) {
  const { t } = useTranslation()
  const hours = rhythm.hours ?? []
  const setHours = (next: UsualHour[]) =>
    onChange({ ...rhythm, hours: next.length === 0 ? undefined : next })
  const setRule = (index: number, rule: UsualHour) =>
    setHours(hours.map((held, at) => (at === index ? rule : held)))
  const kinds = [
    { value: '', label: t('editor.rhythmHourAnyKind') },
    ...config.work_kinds.map((kind) => ({ value: kind.key, label: say(kind.label) })),
  ]
  // A new rule is for the first kind that has no hour of its own yet, so it
  // does not start out clashing with one already there.
  const unclaimed = config.work_kinds.find(
    (kind) => !hours.some((rule) => rule.kind === kind.key && (rule.days ?? []).length === 0),
  )

  return (
    <FieldGroup label={t('editor.rhythmHours')} help={t('editor.rhythmHoursHint')}>
      <div className="flex flex-col items-start gap-2">
        {hours.map((rule, index) => {
          const clash = hours.slice(0, index).findIndex((earlier) => clashes(earlier, rule))
          return (
            // The position is the rule's name: two rules may say the same
            // kind and days while one is being changed.
            <div key={index} className="flex flex-col gap-1">
              <div className="flex flex-wrap items-center gap-2">
                <Select
                  className="w-48"
                  value={rule.kind ?? ''}
                  aria-label={t('editor.rhythmHourKind')}
                  onChange={(kind) => setRule(index, ruleOf(kind, rule.days ?? [], rule.time))}
                  options={kinds}
                />
                <ChipGroup
                  multiple
                  aria-label={t('editor.rhythmHourDays')}
                  value={rule.days ?? []}
                  onValueChange={(next) =>
                    setRule(
                      index,
                      ruleOf(
                        rule.kind ?? '',
                        WEEKDAYS.filter((day) => next.includes(day)),
                        rule.time,
                      ),
                    )
                  }
                >
                  {WEEKDAYS.map((day) => (
                    <Chip key={day} value={day}>
                      {t(`editor.weekday.${day}`)}
                    </Chip>
                  ))}
                </ChipGroup>
                {/* The line's own time field (v0.166), not the browser's: it
                    reads a time the way it is typed - "9", "930", "9:30" -
                    and tells it once, when the box is left. An emptied box
                    keeps the hour: a rule is its hour, and it goes by the
                    cross beside it. */}
                <TimeField
                  className="w-28"
                  value={rule.time}
                  aria-label={t('editor.rhythmHourTime')}
                  onValueChange={(time) => {
                    if (time !== null) setRule(index, { ...rule, time })
                  }}
                />
                <Button
                  variant="icon"
                  size="icon-sm"
                  title={t('editor.rhythmHourRemove')}
                  aria-label={t('editor.rhythmHourRemove')}
                  onClick={() => setHours(hours.filter((_, at) => at !== index))}
                >
                  <X aria-hidden />
                </Button>
              </div>
              {clash >= 0 && (
                <p role="alert" className="text-sm text-bad">
                  {t('editor.rhythmHourClash', { n: clash + 1 })}
                </p>
              )}
            </div>
          )
        })}
        <Button
          size="sm"
          variant="ghost"
          onClick={() =>
            setHours([
              ...hours,
              unclaimed === undefined ? { time: '12:00' } : { kind: unclaimed.key, time: '12:00' },
            ])
          }
        >
          <Plus aria-hidden />
          {t('editor.rhythmHourAdd')}
        </Button>
      </div>
    </FieldGroup>
  )
}
