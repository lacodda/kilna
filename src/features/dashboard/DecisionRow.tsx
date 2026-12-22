import { useTranslation } from 'react-i18next'
import { X } from 'lucide-react'
import type { Decision } from '@/lib/dashboard'
import { coverStyle } from '@/lib/cover'
import { formatNumber } from '@/lib/format'
import { stageAt } from '@/lib/stages'
import { useCovers } from '@/lib/useCovers'
import { sayNeed } from '@/lib/readiness'
import { useProfile } from '@/lib/useProfile'
import { QuietMenu } from '@/components/QuietMenu'
import { StageDial } from '@/components/StageDial'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { ListRow } from '@/components/ui/list-row'
import { when } from '@/features/dashboard/when'

interface Props {
  decision: Decision
  onSelect: (workId: string, tab?: string) => void
  /** Put a complaint away. Only a decision drawn from a finding has one to put. */
  onDismiss?: () => void
  dismissing?: boolean
}

/**
 * Something only the person can settle: the work, why it is here in one
 * sentence, and the one button that goes and does it, named for the move
 * (open, score, re-score, schedule) and landing on the tab it is made on.
 *
 * A row of a list. It was a card until v0.239, under a band of its cover's
 * colour, and twenty-eight of them stood four screens tall over the week.
 */
export function DecisionRow({ decision, onSelect, onDismiss, dismissing = false }: Props) {
  const { t } = useTranslation()
  const covers = useCovers(32)
  const profile = useProfile()

  const reason = (() => {
    if (decision.kind === 'release') {
      const gaps = decision.gaps.map((gap) =>
        sayNeed(gap, profile.config, decision.slot.release, t),
      )
      return t('dashboard.reason.missing', { gaps: gaps.join(', ') })
    }
    // Both findings a row is drawn from are about scored work, so the score
    // is there to quote; the short complaint stands in should it ever not be.
    if (decision.total === null) return t(`findings.kindShort.${decision.finding.kind}`)
    const total = formatNumber(decision.total)
    return decision.move === 'rescore'
      ? t('dashboard.reason.rescore', { total })
      : t('dashboard.reason.schedule', { total })
  })()

  return (
    <ListRow
      render={<li />}
      className="hover:bg-soft"
      data-goes={`/works/${decision.workId}`}
      start={
        <span
          aria-hidden
          className="size-8 shrink-0 rounded-sm"
          style={coverStyle(decision.workId, covers.get(decision.workId))}
        />
      }
      // The whole of it on hover: a release can lack more than a line holds.
      description={<span title={reason}>{reason}</span>}
      end={
        <>
          {decision.kind === 'release' && (
            <>
              {/* How finished the work behind it is, beside how close the
                  date is: the reason says what the release lacks, the dial
                  says how far the work has come. */}
              <StageDial stage={stageAt(profile.config, decision.slot.release.work_stage)} />
              <Badge
                variant={
                  decision.slot.daysLeft < 0 ? 'bad' : decision.slot.daysLeft <= 2 ? 'warn' : 'soft'
                }
              >
                {when(t, decision.slot.daysLeft)}
              </Badge>
            </>
          )}
          {/* The accent is for what has a date or a score going stale under
              it; a work waiting for a slot can wait a day, and its button
              says so by being quieter. */}
          <Button
            size="xs"
            variant={decision.move === 'schedule' ? 'ghost' : 'soft'}
            onClick={() => onSelect(decision.workId, decision.tab)}
          >
            {t(`dashboard.move.${decision.move}`)}
          </Button>
          {/* A finding is put away; a release leaves this list when it is
              ready or moved, or when what it lacks is not to be spoken of
              (v0.268). */}
          {decision.kind === 'release' ? (
            <QuietMenu gaps={decision.gaps} owner={decision.slot.release} />
          ) : (
            <Button
              variant="icon"
              size="icon-xs"
              aria-label={t('findings.dismiss')}
              title={t('findings.dismissHint')}
              disabled={dismissing}
              onClick={onDismiss}
            >
              <X aria-hidden />
            </Button>
          )}
        </>
      }
    >
      {/* The name goes where the button goes (v0.204): it is what a row is
          read by and what a hand reaches for first. */}
      <h3 className="flex min-w-0 text-sm font-semibold">
        <Button
          variant="link"
          className="max-w-full min-w-0 justify-start font-semibold text-text"
          title={decision.title}
          onClick={() => onSelect(decision.workId, decision.tab)}
        >
          <span className="truncate">{decision.title}</span>
        </Button>
      </h3>
    </ListRow>
  )
}
