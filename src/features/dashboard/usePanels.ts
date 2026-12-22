import { useQueryClient } from '@tanstack/react-query'
import type { ProfileConfig, Workspace } from '@/lib/api/types'
import { updateProfileConfig } from '@/lib/api/workspace'
import { withPanels, type Column, type Panel } from '@/lib/panels'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useProfile } from '@/lib/useProfile'

/**
 * Lays the dashboard out: each change is written the moment it is made, as the
 * catalogue's columns are, and drawn before the write comes back.
 *
 * Made over the profile in the cache, so a second press while the first is on
 * its way is made over the first. A refusal reads the profile again.
 */
export function usePanels(): {
  lay: (column: Column, panels: readonly Panel[]) => void
  /** Back to the dashboard kilna ships, both columns. */
  reset: () => void
} {
  const client = useQueryClient()
  const profile = useProfile()
  const keep = useAppMutation({
    mutationFn: (change: (config: ProfileConfig) => ProfileConfig) => {
      const held = client.getQueryData<Workspace>(keys.workspace)?.profile
      const next = change(held?.id === profile.id ? held.config : profile.config)
      client.setQueryData<Workspace>(keys.workspace, (current) =>
        current?.profile?.id === profile.id
          ? { ...current, profile: { ...current.profile, config: next } }
          : current,
      )
      return updateProfileConfig(profile.id, next)
    },
    failure: 'toast.profileSaveFailed',
    refresh: refresh.profile,
  })
  return {
    lay: (column, panels) => keep.mutate((config) => withPanels(config, column, panels)),
    reset: () => keep.mutate((config) => ({ ...config, dashboard: undefined })),
  }
}
