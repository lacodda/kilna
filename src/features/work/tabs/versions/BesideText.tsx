import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import type { VersionRole, VersionSummary } from '@/lib/api/types'
import { spokesmanOf } from '@/lib/besides'
import { isDraft } from '@/lib/commentary'
import { queries } from '@/lib/query/queries'
import { useBodyEditing } from '@/lib/useBodyEditing'
import { labelOf } from '@/lib/useProfile'
import { Stage } from '@/components/Stage'
import { BodyPane, type Reading } from '@/features/work/tabs/versions/BodyPane'
import { WhichVersion } from '@/features/work/tabs/versions/WhichVersion'

interface Props {
  workId: string
  roles: VersionRole[]
  role: VersionRole
  versions: readonly VersionSummary[]
  staged: boolean
  onStage: (staged: boolean) => void
  onClose: () => void
}

/**
 * A text of another role beside the one being read (v1.38): the style prompt
 * by the lyric it is for, the outline by the chapter. The version that speaks
 * for its role, and one typed here since. It has its own sitting, so a word
 * changed in the prompt while the lyric is read is saved the way it would be
 * in its own lane.
 */
export function BesideText({ workId, roles, role, versions, staged, onStage, onClose }: Props) {
  const { t } = useTranslation()
  const [reading, setReading] = useState<Reading>('view')
  // A revision minted by typing here, once the list knows it.
  const [made, setMade] = useState<string | null>(null)
  const shown = versions.find((one) => one.id === made) ?? spokesmanOf(versions, role.key)
  const version = useQuery({
    ...queries.version(shown?.id ?? ''),
    enabled: shown !== null,
    placeholderData: keepPreviousData,
  })
  const editing = useBodyEditing({
    workId,
    role: role.key,
    open: version.data?.id === shown?.id ? version.data : undefined,
    onMinted: setMade,
    failure: t('toast.versionSaveFailed'),
    current: isDraft(roles, role.key),
  })
  if (shown === null) return null

  const name = labelOf(roles, role.key)
  const pane = (
    <BodyPane
      label={`${name} · v${String(shown.revision)}`}
      who={
        <WhichVersion
          role={name}
          revision={shown.revision}
          about={[shown.is_main ? t('versions.main') : null]}
        />
      }
      markdown={role.body === 'markdown'}
      sung={role.sung === true}
      body={version.data?.body ?? null}
      reading={reading}
      onReading={setReading}
      editing={editing}
      staged={staged}
      onStage={onStage}
      onClose={onClose}
    />
  )
  return staged ? <Stage onClose={() => onStage(false)}>{pane}</Stage> : pane
}
