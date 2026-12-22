import { useCallback, useMemo } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { CanonProposal } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'

/** How many facts for a card stand in proposals nobody has answered. */
export function proposedFor(proposals: readonly CanonProposal[], id: string): number {
  return proposals.reduce(
    (sum, { proposal }) =>
      proposal.kind === 'canon'
        ? sum + proposal.package.facts.filter((fact) => fact.card === id).length
        : sum,
    0,
  )
}

/**
 * What waits on a card for the person's word (v1.21): the facts kept as
 * drafts, and the ones still in proposals.
 */
export function useWaiting(): (id: string, drafts: number) => number {
  const data = useQuery(queries.canonProposals()).data
  const proposals = useMemo(() => data ?? [], [data])
  return useCallback((id, drafts) => drafts + proposedFor(proposals, id), [proposals])
}
