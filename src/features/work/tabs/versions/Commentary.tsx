import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import type { Version, VersionRole, VersionSummary } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { useBodyEditing } from '@/lib/useBodyEditing'
import { labelOf, useWorkKind } from '@/lib/useProfile'
import { useKindChoice } from '@/lib/lasting'
import { isString } from '@/lib/spaceStore'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { BodyPane, type Reading } from '@/features/work/tabs/versions/BodyPane'
import { CommentaryFoot, versionPair } from '@/features/work/tabs/versions/CommentaryFoot'
import { Stage } from '@/components/Stage'

interface Props {
  workId: string
  roles: VersionRole[]
  /** What was written about the open revision; see `commentaryOn`. */
  comments: VersionSummary[]
  /** The open revision's number, for the bar. */
  revision: number
  /** Every version of the work, for the two a comparison is about. */
  versions: readonly VersionSummary[]
  /** A version put together out of what a comparison said. */
  onMade: (version: Version) => void
  staged: boolean
  onStage: (staged: boolean) => void
  onClose: () => void
}

/**
 * What was written about the open revision, beside it.
 *
 * Reading a review away from the lines it discusses is reading half of it,
 * so it stands to the right of the text, the same height, each scrolling on
 * its own - never under it, where the two shared one column's height and
 * neither had enough (the audit of 24.09). One segment per kind: a look at
 * the axes and a critique of the lines answer different questions. The
 * commentary is a version of its own role, with its own sitting, so it is
 * edited here the way the text is edited beside it.
 *
 * Its state lives here rather than in the pane, so putting it on the stage -
 * a portal, where the pane mounts anew - keeps the kind picked and the way it
 * is being read.
 */
export function Commentary({
  workId,
  roles,
  comments,
  revision,
  versions,
  onMade,
  staged,
  onStage,
  onClose,
}: Props) {
  const { t } = useTranslation()
  const [pickedId, setPickedId] = useState<string | null>(null)
  const [reading, setReading] = useState<Reading>('view')
  // The kind of commentary the last work of this kind was read with - the
  // critique, the analysis (v0.196) - when this revision has one.
  const [keptRole, keepRole] = useKindChoice('versions.commentary', useWorkKind(workId), isString)

  // A revision minted by typing is opened when the list shows it, as the
  // panel's own text is (`VersionPanel`): picked before that, it was a pick
  // the list had not heard of, and another review stood in the box meanwhile.
  const [made, setMade] = useState<string | null>(null)
  if (made !== null && comments.some((c) => c.id === made)) {
    setMade(null)
    setPickedId(made)
  }

  const openId =
    pickedId !== null && comments.some((c) => c.id === pickedId)
      ? pickedId
      : (comments.find((c) => c.role === keptRole)?.id ?? comments[0]?.id ?? null)

  const comment = useQuery({
    ...queries.version(openId ?? ''),
    enabled: openId !== null,
    placeholderData: keepPreviousData,
  })

  // Handed a version only once it is the one asked for: the placeholder is
  // the previous one, and adopting its text would overwrite what was typed.
  const editing = useBodyEditing({
    workId,
    role: comment.data?.role ?? '',
    open: comment.data?.id === openId ? comment.data : undefined,
    onMinted: setMade,
    failure: t('toast.versionSaveFailed'),
    current: false,
  })

  const role = comment.data?.role ?? comments[0]?.role ?? ''
  const pairOf = (entry: VersionSummary | undefined) => {
    const a = versions.find((version) => version.id === entry?.about_version_id)
    const b = versions.find((version) => version.id === entry?.against_version_id)
    return a === undefined || b === undefined ? null : { a, b }
  }
  const pair = pairOf(comments.find((entry) => entry.id === openId))

  const pane = (
    <BodyPane
      label={t('versions.commentary')}
      who={
        <>
          {comments.length > 1 ? (
            <SegmentedControl
              aria-label={t('versions.commentary')}
              value={openId ?? undefined}
              onValueChange={(id) => {
                setMade(null)
                setPickedId(id)
                setReading('view')
                const picked = comments.find((c) => c.id === id)
                if (picked !== undefined) keepRole(picked.role)
              }}
            >
              {comments.map((entry) => (
                <Segment key={entry.id} value={entry.id}>
                  {labelOf(roles, entry.role)}
                  {pairOf(entry) !== null && ` · ${versionPair(pairOf(entry)!)}`}
                </Segment>
              ))}
            </SegmentedControl>
          ) : (
            <span className="truncate font-mono text-xs text-faint">{labelOf(roles, role)}</span>
          )}
          <span className="truncate font-mono text-xs text-faint">
            {pair === null ? t('versions.revision', { number: revision }) : versionPair(pair)}
          </span>
        </>
      }
      markdown={roles.find((r) => r.key === role)?.body === 'markdown'}
      body={comment.data?.body ?? null}
      reading={reading}
      onReading={setReading}
      editing={editing}
      staged={staged}
      onStage={onStage}
      onClose={onClose}
      foot={
        reading === 'view' && comment.data?.id === openId && comment.data !== null ? (
          <CommentaryFoot
            workId={workId}
            roles={roles}
            versions={versions}
            comment={comment.data}
            pair={pair}
            onMade={onMade}
          />
        ) : null
      }
    />
  )

  return staged ? <Stage onClose={() => onStage(false)}>{pane}</Stage> : pane
}
