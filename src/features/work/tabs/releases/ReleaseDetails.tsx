import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { saveRelease } from '@/lib/api/releases'
import type { ScheduledRelease } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { afterChanges, changesOf, type ReleaseChanges, type ReleaseDraft } from '@/lib/releaseForm'
import { ReleaseForm, useReleaseDraft } from '@/components/ReleaseForm'
import { PluginBar } from '@/features/work/PluginBar'
import { ReleaseAssets } from '@/features/work/tabs/releases/ReleaseAssets'
import { ReleaseFields } from '@/features/work/tabs/releases/ReleaseFields'
import { ReleaseProposals } from '@/features/work/tabs/releases/ReleaseProposals'
import { PublishRelease } from '@/features/work/tabs/releases/PublishRelease'
import { RefreshReleaseNumbers } from '@/features/work/tabs/releases/RefreshReleaseNumbers'

interface Props {
  release: ScheduledRelease
  /** The query areas an edit of this release disturbs. */
  refreshed: readonly (readonly unknown[])[]
}

/**
 * A release's row, unrolled: its date, its link and its kind, what it goes
 * out as and what is proposed it should, and the files that go with it.
 *
 * In place, under the row, rather than in a dialog. Until v0.80 the date and
 * the link were a dialog away and the fields a box nested under the row, so
 * scheduling a release was three clicks and its text was read in a second
 * frame. Here everything about one release is in one block, and the form is
 * the calendar's own (`components/ReleaseForm`).
 *
 * The form saves as it goes, the way the rest of the card does: a kind or a
 * day saves when it is picked, the link when it is left. Each save is one
 * edit, offered back by the toast that says it was made.
 */
export function ReleaseDetails({ release, refreshed }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const [draft, setDraft] = useReleaseDraft(release)

  // The release as it will stand once what was asked for is saved (v0.166):
  // a second field left before the first save came back was compared with
  // the release from before it, and sent the first change again. A newer
  // release from the backend, or a save that failed, starts over from it.
  const [held, setHeld] = useState(release)
  const [seen, setSeen] = useState(release)
  if (seen !== release) {
    setSeen(release)
    setHeld(release)
  }

  const save = useAppMutation({
    mutationFn: (changes: ReleaseChanges) => saveRelease(release.id, changes),
    failure: 'toast.releaseSaveFailed',
    onError: () => setHeld(release),
    onSuccess: () =>
      announceEdited({ client, message: t('toast.releaseEdited'), refresh: refreshed }),
  })

  const settle = (next: ReleaseDraft) => {
    const changes = changesOf(held, next)
    if (changes === null) return
    setHeld(afterChanges(held, changes))
    save.mutate(changes)
  }

  return (
    // The mockup's fields sit at 31 pixels; the compact row is the scale's
    // nearest, and reaches every control in the block without a size each.
    <div
      data-density="compact"
      className="flex flex-col gap-4 border-t border-line bg-softer px-3.5 py-3"
    >
      {draft !== null && (
        <ReleaseForm
          release={release}
          value={draft}
          onChange={setDraft}
          onSettle={settle}
          layout="row"
        />
      )}
      {/* A plugin's commands on a release: a metric fetched, a publication
          made. What one returns lands in the fields just under them. */}
      <PluginBar target="release" id={release.id} />
      {/* Put out through the plugin its door names (v0.224). */}
      <PublishRelease release={release} />
      {/* Its numbers read again through that plugin, once it is out (v0.227). */}
      <RefreshReleaseNumbers release={release} />
      <ReleaseFields release={release} />
      {/* What the assistant or an agent proposes the fields say, under the
          fields it would change. */}
      <ReleaseProposals release={release} />
      <ReleaseAssets release={release} />
    </div>
  )
}
