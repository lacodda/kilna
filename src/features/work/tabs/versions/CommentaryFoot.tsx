import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { MessageSquare } from 'lucide-react'
import type { Version, VersionRole, VersionSummary } from '@/lib/api/types'
import { isDraft } from '@/lib/commentary'
import { formatDay } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { useAssistant } from '@/lib/useAssistant'
import { Button } from '@/components/ui/button'
import { MergeButton } from '@/features/work/tabs/versions/MergeDialog'
import { textMetrics } from '@/features/work/tabs/versions/metrics'

/** The two versions a comparison is about: the open one, and the other. */
interface Pair {
  a: VersionSummary
  b: VersionSummary
}

export const versionPair = ({ a, b }: Pair) => `v${String(a.revision)} / v${String(b.revision)}`

interface Props {
  workId: string
  roles: VersionRole[]
  versions: readonly VersionSummary[]
  comment: Version
  /** Null for a review of one version. */
  pair: Pair | null
  onMade: (version: Version) => void
}

/**
 * What can be done about a review, under it (v1.38): the two versions of a
 * comparison put together as it says, and the chat it was said in opened, to
 * go on asking there.
 */
export function CommentaryFoot({ workId, roles, versions, comment, pair, onMade }: Props) {
  const { t } = useTranslation()
  const assistant = useAssistant()
  const a = useQuery({ ...queries.version(pair?.a.id ?? ''), enabled: pair !== null }).data
  const b = useQuery({ ...queries.version(pair?.b.id ?? ''), enabled: pair !== null }).data
  // The chat may have been deleted since, and one of another space is not here.
  const said = comment.meta.chat
  const chats = useQuery({ ...queries.chats(workId), enabled: typeof said === 'string' }).data
  const chat = chats?.find((one) => one.id === said)
  const both = pair !== null && a != null && b != null
  if (!both && chat === undefined) return null

  const lane = versions.filter((version) => version.role === pair?.a.role)
  const side = (version: Version) => ({
    id: version.id,
    label: `v${String(version.revision)}`,
    about: formatDay(version.created_at),
    body: version.body,
  })
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-t border-line px-2.5 py-2">
      {both && (
        <MergeButton
          workId={workId}
          role={a.role}
          a={side(a)}
          b={side(b)}
          next={`v${String(Math.max(...lane.map((one) => one.revision)) + 1)}`}
          current={isDraft(roles, a.role)}
          face={textMetrics(false, roles.find((one) => one.key === a.role)?.sung === true)}
          review={comment.body}
          onSaved={onMade}
        />
      )}
      {chat !== undefined && (
        <Button variant="ghost" size="sm" onClick={() => assistant.open(chat.id)}>
          <MessageSquare aria-hidden />
          {t('versions.discuss')}
        </Button>
      )}
    </div>
  )
}
