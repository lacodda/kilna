import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { ChevronDown, ChevronRight } from 'lucide-react'
import { startTask } from '@/lib/api/assistant'
import type { Dismissal } from '@/lib/api/types'
import { byReason } from '@/lib/dashboard'
import { answeredOn, type Finding, type FindingKind } from '@/lib/findings'
import { useFoldedAll } from '@/lib/folded'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { labelOf, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { PutAway } from '@/features/dashboard/PutAway'
import { Widget } from '@/features/dashboard/Widget'
import { useTaskStarted } from '@/lib/useChatLabel'

interface Props {
  /** What stands and is said nowhere else on the screen (`lib/dashboard` `aside`). */
  findings: readonly Finding[]
  /** What the person has put away, for the way back. */
  putAway: readonly Dismissal[]
  onSelect: (workId: string, tab?: string) => void
  onDismiss: (finding: Finding) => void
  onRestore: (row: Dismissal) => void
  dismissing: boolean
}

/**
 * What the workspace noticed that is not a decision: standing complaints, each
 * with a way to the work, the profile action that answers it when there is
 * one, and "Heard it".
 *
 * "Heard it" is a word on a button now. It used to be a cross at the end of a
 * dashed pill, which read as "delete" - and a finding is not deleted, it is
 * put away until its complaint changes.
 *
 * Read-only about the workspace, as since v0.28: the only thing a finding can
 * start is a profile action, which lands in a chat like every other task.
 *
 * One group per reason, with its count, most pressing first (v0.197): a
 * hundred and fifty findings in one column, fourteen thousand pixels of it,
 * were read as none. A reason with a day to it - coming or gone - stands
 * open, the rest folded until opened; what was opened or folded is
 * remembered on the machine, with the other folds.
 */
export function FindingsWidget({
  findings,
  putAway,
  onSelect,
  onDismiss,
  onRestore,
  dismissing,
}: Props) {
  const { t } = useTranslation()
  const taskStarted = useTaskStarted()
  const navigate = useNavigate()
  const profile = useProfile()
  const [folds, setFolds] = useFoldedAll()
  const groups = byReason(findings)
  const isOpen = (kind: FindingKind, dated: boolean) =>
    folds.has(`findings-open:${kind}`) || (dated && !folds.has(`findings:${kind}`))
  const openGroup = (kind: FindingKind, open: boolean) => {
    setFolds([open ? `findings:${kind}` : `findings-open:${kind}`], false)
    setFolds([open ? `findings-open:${kind}` : `findings:${kind}`], true)
  }

  const start = useAppMutation({
    mutationFn: ({ workId, action }: { workId: string; action: string }) =>
      startTask(workId, action),
    refresh: [keys.activeTasks, keys.taskQueue, keys.allChats],
    onSuccess: (started) => {
      say.info(taskStarted(started))
    },
  })

  return (
    <Widget
      title={t('findings.title')}
      scroll={t('findings.title')}
      attention={findings.length > 0}
      aside={
        <span className="shrink-0 text-xs text-faint" title={t('findings.readOnly')}>
          {t('findings.readOnlyShort')}
        </span>
      }
    >
      {findings.length === 0 ? (
        <p className="text-sm text-faint">{t('findings.none')}</p>
      ) : (
        <div className="flex flex-col gap-1">
          {groups.map((group) => {
            const open = isOpen(group.kind, group.dated)
            const name = t(`findings.group.${group.kind}`)
            return (
              <section key={group.kind} aria-label={name}>
                <Button
                  variant="ghost"
                  size="xs"
                  aria-expanded={open}
                  onClick={() => openGroup(group.kind, !open)}
                  className="w-full justify-start gap-1.5 px-1 text-xs font-medium text-dim"
                >
                  {open ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />}
                  <span className="truncate">{name}</span>
                  <span className="ml-auto font-mono text-faint">{group.findings.length}</span>
                </Button>
                {open && (
                  <ul className="flex flex-col pl-5">
                    {group.findings.map((finding) => (
                      <li
                        key={`${finding.kind}:${finding.workId}:${finding.complaint}`}
                        // Marked on the way back from its work (v0.194).
                        data-goes={finding.workId === '' ? undefined : `/works/${finding.workId}`}
                        className="flex min-w-0 flex-col items-start gap-1.5 border-b border-line py-2 first:pt-0 last:border-b-0"
                      >
                        {/* The complaint is the way to the work it names, so it is
                          pressed like a link; it reads as a sentence, and wraps. */}
                        {finding.workId === '' && finding.to === undefined ? (
                          <span className="text-left text-sm text-text">
                            {t(`findings.kind.${finding.kind}`, {
                              title: finding.title,
                              ...finding.params,
                            })}
                          </span>
                        ) : (
                          <Button
                            variant="link"
                            onClick={() => {
                              if (finding.to !== undefined) {
                                const { path, day } = finding.to
                                void navigate(path, day === undefined ? {} : { state: { day } })
                              } else {
                                onSelect(finding.workId, answeredOn(finding.kind))
                              }
                            }}
                            className="text-left text-sm whitespace-normal text-text"
                          >
                            {t(`findings.kind.${finding.kind}`, {
                              title: finding.title,
                              ...finding.params,
                            })}
                          </Button>
                        )}
                        <div className="flex flex-wrap items-center gap-1.5">
                          {finding.action !== undefined && (
                            <Button
                              size="xs"
                              variant="soft"
                              disabled={start.isPending}
                              title={t('findings.askHint')}
                              onClick={() => {
                                start.mutate({
                                  workId: finding.workId,
                                  action: finding.action as string,
                                })
                              }}
                            >
                              {labelOf(profile.config.prompts, finding.action)}
                            </Button>
                          )}
                          <Button
                            size="xs"
                            variant="ghost"
                            title={t('findings.dismissHint')}
                            disabled={dismissing}
                            onClick={() => onDismiss(finding)}
                          >
                            {t('findings.dismiss')}
                          </Button>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            )
          })}
        </div>
      )}

      {putAway.length > 0 && <PutAway rows={putAway} onRestore={onRestore} />}
    </Widget>
  )
}
