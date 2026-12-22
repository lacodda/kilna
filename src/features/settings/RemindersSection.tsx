import { useTranslation } from 'react-i18next'
import { isQuiet, needKey, needsOfKind, sayNeed } from '@/lib/readiness'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { useQuiet } from '@/lib/useQuiet'
import { Checkbox } from '@/components/ui/checkbox'
import { FieldGroup } from '@/components/ui/field'

/**
 * What the space does not remind of (v0.268, ADR 0162): each kind of work with
 * everything its releases ask for, ticked where nothing is to be said.
 *
 * Written the moment a box moves, as the bell's and the calendar's own button
 * writes it - not into the profile's draft: it is the same answer given in
 * another place, and one waiting for Save would disagree with the other.
 */
export function RemindersSection() {
  const { t } = useTranslation()
  const { config } = useProfile()
  const silence = useQuiet()
  const kinds = config.work_kinds
    .map((kind) => ({ kind, needs: needsOfKind(kind) }))
    .filter(({ needs }) => needs.length > 0)

  return (
    <FieldGroup label={t('quiet.title')} help={t('quiet.help')}>
      {kinds.length === 0 && <p className="text-sm text-dim">{t('quiet.nothing')}</p>}
      <div className="flex flex-col gap-3">
        {kinds.map(({ kind, needs }) => (
          <div
            key={kind.key}
            role="group"
            aria-label={sayLabel(kind.label)}
            className="flex flex-col gap-2 rounded-xl border border-line p-3"
          >
            <span className="text-sm font-medium">{sayLabel(kind.label)}</span>
            <div className="flex flex-wrap gap-x-4 gap-y-1.5">
              {needs.map(({ need, doors }) => {
                const owner = { work_kind: kind.key, kind: doors[0]?.key ?? '' }
                return (
                  <span
                    key={needKey(need)}
                    title={
                      doors.length === 0
                        ? undefined
                        : t('quiet.askedBy', {
                            doors: doors.map((door) => sayLabel(door.label)).join(', '),
                          })
                    }
                  >
                    <Checkbox
                      checked={isQuiet(config, kind.key, need)}
                      disabled={silence.isPending}
                      onCheckedChange={(quiet) => silence.mutate({ need, owner, quiet })}
                    >
                      {sayNeed(need, config, owner, t, 'name')}
                    </Checkbox>
                  </span>
                )
              })}
            </div>
          </div>
        ))}
      </div>
    </FieldGroup>
  )
}
