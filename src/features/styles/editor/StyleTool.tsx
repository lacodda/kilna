import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { useLocation } from 'react-router'
import type { Composition, ProfileConfig } from '@/lib/api/types'
import { openWorkId } from '@/lib/route'
import { editStyleOf, useStyleEditor } from '@/lib/styleEditor'
import { useProfile, useWorkKind } from '@/lib/useProfile'
import { EmptyState } from '@/components/ui/empty-state'
import { LineEditor } from '@/features/styles/editor/LineEditor'

/** The composition a work of `kind` is written a style by, if any is. */
const composedFor = (config: ProfileConfig, kind: string | undefined): Composition | undefined =>
  kind === undefined ? undefined : config.compose?.find((one) => one.kinds.includes(kind))

/**
 * The style editor as a tool of the dock (v1.31, ADR 0187): the style of the
 * work that is open, beside whatever screen is. It follows the work - the
 * next song opened is the next style - and stays on the last one where the
 * screen shows no work, or one that has no style.
 */
export function StyleTool() {
  const { t } = useTranslation()
  const { config } = useProfile()
  const { work: kept } = useStyleEditor()
  const open = openWorkId(useLocation().pathname)
  const openKind = useWorkKind(open)
  const keptKind = useWorkKind(kept ?? undefined)

  const follows = open !== undefined && composedFor(config, openKind) !== undefined
  // The version picked by hand belongs to the work it was picked in.
  useEffect(() => {
    if (follows && open !== kept) editStyleOf(open)
  }, [follows, open, kept])

  const work = follows ? open : kept
  const composition = composedFor(config, follows ? openKind : keptKind)
  if (work === null || composition === undefined) {
    return (
      <EmptyState
        title={t('styleEditor.none')}
        body={t('styleEditor.noneHint')}
        className="m-auto"
      />
    )
  }
  return <LineEditor key={work} workId={work} composition={composition} />
}
