import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { Applied, WorkProposal } from '@/lib/api/types'
import { sayReason } from '@/lib/errors'
import { fieldText } from '@/lib/fieldValue'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { say, useProfile, vocabularyOf } from '@/lib/useProfile'
import { ProposalCard } from '@/features/assistant/ProposalCard'
import { ProposalChecklist } from '@/features/assistant/ProposalChecklist'
import { ProposedProperties, propertyOf } from '@/features/assistant/ProposedProperties'

interface Props {
  /** The work the chat is on; absent when the package proposes a new one. */
  workId?: string
  messageId: string
  proposal: WorkProposal
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
}

/** Everything of a package but its properties, by the keys it is kept by. */
function restOf(proposal: WorkProposal): string[] {
  const each = (sort: string, things: readonly unknown[] | undefined) =>
    (things ?? []).map((_, index) => `${sort}:${index}`)
  return [
    ...Object.keys(proposal.fields ?? {}).map((key) => `field:${key}`),
    ...(proposal.vibe == null ? [] : ['vibe']),
    ...(proposal.score == null ? [] : ['score']),
    ...each('version', proposal.versions),
    ...each('note', proposal.notes),
    ...each('scene', proposal.scenes),
    ...each('release', proposal.releases),
    ...each('cut', proposal.cuts),
    ...each('idea', proposal.ideas),
    ...each('bank', proposal.bank),
    ...each('trial', proposal.trials),
    ...(proposal.boards ?? []).flatMap((board, at) => each(`board:${at}`, board.cards)),
  ]
}

/**
 * A whole work, or a package for one, next to the one button that applies
 * all of it.
 *
 * The message above holds everything the package would write, rendered so
 * it can be read first; this is the summary and the decision. A new work is
 * created with its fields, its versions, its score and its notes in one
 * click, and the mark then links to it — the chat is on nothing, and the
 * work is what was made.
 *
 * A package on a work may change its properties too (v0.185, ADR 0105): each
 * change as it is and as it would become, with a box to leave it out; the
 * rest of the package is kept whole. Whatever is kept is one gesture, which
 * the toast offers to take back.
 *
 * A new work may be made from another (v0.186, ADR 0106) - a short from its
 * clip, with the stretches it is cut from and the idea of its cover - and is
 * then made as the card's *Make … from this* makes it.
 */
export function ProposedWork({ workId, messageId, proposal, applied, dismissed }: Props) {
  const { t } = useTranslation()
  const profile = useProfile()
  const fresh = workId === undefined
  const kind = proposal.work_kind ?? ''
  const vocabulary = vocabularyOf(profile.config, kind)
  const kindLabelRaw = profile.config.work_kinds.find((k) => k.key === kind)?.label
  const kindLabel = kindLabelRaw === undefined ? kind : say(kindLabelRaw)

  const changes = proposal.properties ?? []
  const everyChange = changes.map((_, index) => propertyOf(index))
  const [chosen, setChosen] = useState<string[]>(everyChange)
  const answered = applied !== null || dismissed
  const keptChanges = applied === null ? null : new Set(applied.properties ?? [])

  const apply = useApplyProposal({
    messageId,
    message: t(fresh ? 'assistant.workCreated' : 'assistant.packageApplied'),
    // The package is kept in one unit (ADR 0104): one undo takes it back
    // whole, however much it wrote.
    gesture: true,
    refresh: fresh
      ? [
          ...refresh.release,
          keys.workspace,
          keys.notes,
          keys.scores,
          keys.scenes,
          keys.allChats,
          keys.canon,
          // Made from another and cut from it (v0.186).
          keys.links,
          keys.cuts,
        ]
      : [
          // A package may plan releases and take the bank's items (v0.179),
          // and change what the catalogue lists the work by (v0.185).
          ...refresh.release,
          keys.works,
          keys.workspace,
          keys.work(workId),
          keys.versions(workId),
          keys.scores,
          keys.notes,
          keys.scenes,
          keys.canon,
          keys.cuts,
          // And which of its pictures is the cover (v0.250).
          ...refresh.taken(workId),
        ],
  })

  const versions = proposal.versions ?? []
  const fields = Object.keys(proposal.fields ?? {})
  const notes = proposal.notes ?? []
  const parts: string[] = []
  if (proposal.from !== undefined) {
    parts.push(t('assistant.packageFrom', { title: proposal.from.work_title }))
  }
  if (versions.length > 0) {
    const roles = versions
      .map((v) => {
        const label = vocabulary.version_roles.find((r) => r.key === v.role)?.label
        return label === undefined ? v.role : say(label)
      })
      .join(', ')
    parts.push(t('assistant.packageVersions', { count: versions.length, roles }))
  }
  if (fields.length > 0) {
    const labels = fields
      .map((key) => {
        const field = profile.config.work_meta_fields.find((f) => f.key === key)
        if (field === undefined) return key
        // A choice says which answer, by its label: "Variant: Slowed" is the
        // whole of what the package would set, where "Variant" alone leaves
        // the one thing worth reading out.
        if (field.type !== 'choice') return say(field.label)
        const value = fieldText(field, proposal.fields?.[key])
        return value === null ? say(field.label) : `${say(field.label)}: ${value}`
      })
      .join(', ')
    parts.push(t('assistant.packageFields', { fields: labels }))
  }
  if (proposal.score !== undefined && proposal.score !== null) {
    parts.push(t('assistant.packageScore', { count: Object.keys(proposal.score.axes).length }))
  }
  if (notes.length > 0) parts.push(t('assistant.packageNotes', { count: notes.length }))
  const scenes = proposal.scenes ?? []
  if (scenes.length > 0) parts.push(t('assistant.packageScenes', { count: scenes.length }))
  // An experiment comes with its board: how many trials it lands with.
  const trials = proposal.trials ?? []
  if (trials.length > 0) parts.push(t('assistant.packageTrials', { count: trials.length }))
  // A short comes with the stretches it is cut from and its cover's idea.
  const cuts = proposal.cuts ?? []
  if (cuts.length > 0) parts.push(t('assistant.packageCuts', { count: cuts.length }))
  const ideas = proposal.ideas ?? []
  if (ideas.length > 0) parts.push(t('assistant.packageIdeas', { count: ideas.length }))
  // The bank's items it marks used (v0.179).
  const items = proposal.bank ?? []
  if (items.length > 0) {
    parts.push(t('assistant.packageBank', { items: items.map((one) => one.name).join(', ') }))
  }
  // A song may come with its research (v0.100): how many cards, board by board.
  for (const packaged of proposal.boards ?? []) {
    const board = profile.config.boards?.find((one) => one.key === packaged.board)
    parts.push(
      t('assistant.packageCards', {
        count: packaged.cards.length,
        board: board === undefined ? packaged.board : say(board.label),
      }),
    )
  }

  // What the work is filed under and nothing else (v1.39): said as that, and
  // not as a package.
  const only = !fresh && changes.length > 0 && parts.length === 0
  // A work made from another without a title of its own takes its kind's.
  const freshTitle = proposal.title ?? proposal.from?.made_title
  const unknownFields = proposal.unknown_fields ?? []
  const unknownAxes = proposal.score?.unknown ?? []
  const leftOut = proposal.properties_left_out ?? []
  const warnings = [
    ...(leftOut.length > 0
      ? [t('assistant.propertiesLeftOut', { reasons: leftOut.map(sayReason).join('; ') })]
      : []),
    ...(unknownFields.length > 0
      ? [t('assistant.packageUnknownFields', { fields: unknownFields.join(', ') })]
      : []),
    ...(unknownAxes.length > 0
      ? [t('assistant.scoreUnknown', { axes: unknownAxes.join(', ') })]
      : []),
  ]

  return (
    <ProposalCard
      messageId={messageId}
      title={t(
        fresh
          ? 'assistant.proposedWork'
          : only
            ? 'assistant.proposedChanges'
            : 'assistant.proposedPackage',
      )}
      warnings={warnings}
      applied={applied}
      dismissed={dismissed}
      applyLabel={
        chosen.length === everyChange.length
          ? t(
              fresh
                ? 'assistant.createWork'
                : only
                  ? 'assistant.applyChanges'
                  : 'assistant.applyPackage',
            )
          : t('assistant.applyPackagePart', { n: chosen.length, total: everyChange.length })
      }
      onApply={() => {
        // Whole when every change is ticked, as notes and batches are kept.
        // A part of it names everything that is kept (v1.16).
        apply.mutate(
          chosen.length === everyChange.length
            ? undefined
            : { items: [...chosen, ...restOf(proposal)] },
        )
      }}
      applying={apply.isPending}
      appliedLabel={t(fresh ? 'assistant.workCreatedMark' : 'assistant.packageAppliedMark')}
    >
      {fresh && freshTitle !== undefined && (
        <p>
          <b className="font-semibold text-text">{freshTitle}</b>
          {kindLabel !== '' && <> · {kindLabel}</>}
        </p>
      )}
      {changes.length > 0 && (
        <ProposedProperties
          changes={changes}
          config={profile.config}
          kind={proposal.work_kind ?? undefined}
          chosen={chosen}
          onToggle={(key, on) => {
            setChosen(
              on
                ? everyChange.filter((one) => chosen.includes(one) || one === key)
                : chosen.filter((one) => one !== key),
            )
          }}
          answered={answered}
          kept={keptChanges}
        />
      )}
      {parts.length > 0 && <p>{parts.join(' · ')}</p>}
      {/* Read against the space's rules before the button is pressed
          (v0.179), as a month's drafts are. */}
      {applied === null && !dismissed && <ProposalChecklist messageId={messageId} single />}
    </ProposalCard>
  )
}
