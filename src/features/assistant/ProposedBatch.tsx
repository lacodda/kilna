import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import type { Applied, BatchProposal, BatchedProposal } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { gistOf } from '@/lib/gist'
import { cn } from '@/lib/utils'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { Checkbox } from '@/components/ui/checkbox'
import { ProposalCard } from '@/features/assistant/ProposalCard'

interface Props {
  messageId: string
  proposal: BatchProposal
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
}

/** The key an apply names the `index`-th item by. */
const itemOf = (index: number) => `item:${String(index)}`

/** The items of one work, in the order the agent gave them, each with its
 * place in the batch. */
interface Group {
  key: string
  title: string | undefined
  entries: { index: number; item: BatchedProposal }[]
}

/**
 * Many proposals an agent made in one pass, over many works (v0.184, ADR
 * 0104): one card instead of a card in a chat per work.
 *
 * Read by work - each work with its items under it, a box to leave out an
 * item or the whole work - and counted by kind across the top, so fifty
 * works read as fifty short lists rather than two hundred lines. What is kept
 * is one gesture: the toast offers to take all of it back, and so does
 * Ctrl+Z.
 */
export function ProposedBatch({ messageId, proposal, applied, dismissed }: Props) {
  const { t } = useTranslation()
  const all = proposal.items.map((_, index) => itemOf(index))
  const [chosen, setChosen] = useState<string[]>(all)
  const answered = applied !== null || dismissed

  const keep = useApplyProposal({
    messageId,
    message: t('assistant.batchKept', { count: chosen.length }),
    // A batch may touch any screen - a note here, a version there, a work
    // made - so everything is read again.
    refresh: [[]],
    gesture: true,
  })

  const groups = groupsOf(proposal.items)
  const kinds = countKinds(proposal.items)
  const works = groups.filter((group) => group.key !== '').length
  const kept = new Set(applied?.batch_items ?? [])

  const set = (items: readonly string[], on: boolean) =>
    setChosen(
      on
        ? all.filter((one) => chosen.includes(one) || items.includes(one))
        : chosen.filter((one) => !items.includes(one)),
    )

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.proposedBatch')}
      figure={answered ? undefined : String(chosen.length)}
      applied={applied}
      dismissed={dismissed}
      applyLabel={
        chosen.length === all.length
          ? t('assistant.keepBatchAll')
          : t('assistant.keepBatch', { n: chosen.length })
      }
      applying={keep.isPending || chosen.length === 0}
      // Whole when every box is ticked, as notes and words are kept.
      onApply={() => keep.mutate(chosen.length === all.length ? undefined : { items: chosen })}
      appliedLabel={t('assistant.batchKeptMark', { count: kept.size })}
    >
      <p className="text-text">
        {kinds.map(([kind, count]) => `${kindLabel(t, kind)} ×${String(count)}`).join(' · ')}
      </p>
      <p>{t('assistant.batchWorks', { count: works })}</p>
      <ul className="flex max-h-80 flex-col gap-2 overflow-y-auto pr-1">
        {groups.map((group) => {
          const items = group.entries.map(({ index }) => itemOf(index))
          const title = group.title ?? t('assistant.batchNoWork')
          return (
            <li key={group.key} className="flex flex-col gap-1">
              <span className="flex items-center gap-2">
                {!answered && (
                  <Checkbox
                    checked={items.every((one) => chosen.includes(one))}
                    onCheckedChange={(on) => {
                      set(items, on)
                    }}
                    aria-label={t('assistant.keepBatchWork', { title })}
                  />
                )}
                <b className="text-sm font-semibold text-text">{title}</b>
              </span>
              <ul className="flex flex-col gap-1 pl-6">
                {group.entries.map(({ index, item }) => {
                  const key = itemOf(index)
                  const left = applied !== null && !kept.has(index)
                  return (
                    <li key={key} className="flex items-start gap-2">
                      {!answered && (
                        <Checkbox
                          checked={chosen.includes(key)}
                          onCheckedChange={(on) => {
                            set([key], on)
                          }}
                          aria-label={t('assistant.keepBatchItem', {
                            n: index + 1,
                            kind: kindLabel(t, kindOf(item)),
                          })}
                          className="mt-0.5"
                        />
                      )}
                      <span
                        className={cn(
                          'flex min-w-0 flex-1 flex-col gap-0.5',
                          left && 'text-faint line-through',
                        )}
                      >
                        <span className="flex items-baseline gap-1.5">
                          <span className="font-mono text-2xs text-faint">{index + 1}</span>
                          <span className="font-semibold">{kindLabel(t, kindOf(item))}</span>
                        </span>
                        {gistOf(item.body) !== '' && (
                          <span className="selectable line-clamp-2 whitespace-pre-wrap">
                            {gistOf(item.body)}
                          </span>
                        )}
                        {item.proposal.kind === 'discard' && item.proposal.out_on !== undefined && (
                          <span className="text-warn">
                            {t('assistant.discard.isOut', {
                              day: formatDay(item.proposal.out_on),
                            })}
                          </span>
                        )}
                        {item.note !== undefined && <span className="text-faint">{item.note}</span>}
                      </span>
                    </li>
                  )
                })}
              </ul>
            </li>
          )
        })}
      </ul>
    </ProposalCard>
  )
}

/** The items by the work they are on, each work where its first item stands;
 * the items on no work together, under the key ''. */
function groupsOf(items: readonly BatchedProposal[]): Group[] {
  const groups = new Map<string, Group>()
  items.forEach((item, index) => {
    const key = item.work_id ?? ''
    const group = groups.get(key) ?? { key, title: item.work_title, entries: [] }
    group.entries.push({ index, item })
    groups.set(key, group)
  })
  return [...groups.values()]
}

/** How many items of each kind, in the order the kinds first appear. */
function countKinds(items: readonly BatchedProposal[]): [string, number][] {
  const counts = new Map<string, number>()
  for (const item of items) {
    const kind = kindOf(item)
    counts.set(kind, (counts.get(kind) ?? 0) + 1)
  }
  return [...counts.entries()]
}

/** The kind an item is counted and named as: a package that only changes
 * its work's properties is a change, not a package (v0.185). */
function kindOf(item: BatchedProposal): string {
  const proposal = item.proposal
  if (proposal.kind !== 'work') return proposal.kind
  const onlyChanges =
    (proposal.properties?.length ?? 0) > 0 &&
    (proposal.versions?.length ?? 0) === 0 &&
    (proposal.notes?.length ?? 0) === 0 &&
    proposal.score == null &&
    Object.keys(proposal.fields ?? {}).length === 0
  return onlyChanges ? 'properties' : 'work'
}

/** What a kind of proposal is called on the card. */
function kindLabel(t: TFunction, kind: string): string {
  return t(`assistant.batchKind.${kind}`, { defaultValue: t('assistant.batchKind.other') })
}
