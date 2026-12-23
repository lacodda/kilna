import { useEffect } from 'react'
import { useLocation } from 'react-router'
import { composedFor } from '@/lib/phrases'
import { openWorkId } from '@/lib/route'
import { editStyleOf, useStyleEditor } from '@/lib/styleEditor'
import { useProfile, useWorkKind } from '@/lib/useProfile'
import { NothingOpen, TrialEditor } from '@/features/styles/editor/TrialEditor'
import { VersionEditor } from '@/features/styles/editor/VersionEditor'

/**
 * The style editor as a tool of the dock (v1.31, ADR 0187): the style of the
 * work that is open, beside whatever screen is. It follows the work - the
 * next song opened is the next style - and stays on the last one where the
 * screen shows no work, or one that has no style. An experiment is opened
 * trial by trial, from its board (v1.32).
 */
export function StyleTool() {
  const { config } = useProfile()
  const { work: kept, trial } = useStyleEditor()
  const open = openWorkId(useLocation().pathname)
  const openKind = useWorkKind(open)
  const keptKind = useWorkKind(kept ?? undefined)

  const follows = open !== undefined && composedFor(config, openKind) !== undefined
  // The version picked by hand belongs to the work it was picked in.
  useEffect(() => {
    if (follows && open !== kept) editStyleOf(open)
  }, [follows, open, kept])

  if (!follows && kept !== null && trial !== null) {
    return <TrialEditor key={trial} workId={kept} trialId={trial} />
  }
  const work = follows ? open : kept
  const composition = composedFor(config, follows ? openKind : keptKind)
  if (work === null || composition === undefined) return <NothingOpen />
  return <VersionEditor key={work} workId={work} composition={composition} />
}
