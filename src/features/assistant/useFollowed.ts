import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { currentIn } from '@/lib/overview'
import { queries } from '@/lib/query/queries'

interface Followed {
  /** Whether it is known: "nothing before it" said while the versions load
   *  would be false. */
  ready: boolean
  /** The words it would follow and what to call them; null when nothing
   *  stands in the role. */
  against: { label: string; body: string } | null
}

/**
 * The version a text would follow in `role`, by the rule the write itself
 * follows (ADR 0055): the first of `from` that is a version of the work in
 * that role - the one the agent says it rewrote, then the one the chat was
 * started on - otherwise the one that stands for the role.
 */
export function useFollowed(
  workId: string,
  role: string,
  from: readonly (string | null | undefined)[],
  enabled = true,
): Followed {
  const { t } = useTranslation()
  const versions = useQuery({ ...queries.versions(workId), enabled })
  const own = (versions.data ?? []).filter((version) => version.role === role)
  const followed =
    from.map((id) => own.find((version) => version.id === id)).find((found) => found != null) ??
    currentIn(own, role)
  const read = useQuery({
    ...queries.version(followed?.id ?? ''),
    enabled: enabled && followed !== undefined,
  })

  if (followed === undefined) return { ready: versions.isSuccess, against: null }
  if (read.data == null) return { ready: false, against: null }
  return {
    ready: true,
    against: {
      label: [t('assistant.diffRevision', { revision: followed.revision }), followed.label ?? '']
        .filter((part) => part !== '')
        .join(' · '),
      body: read.data.body,
    },
  }
}
