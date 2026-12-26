import { useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import type { Applied, WordsProposal } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useApplyProposal } from '@/lib/useApplyProposal'
import { linksIn, wordItems } from '@/lib/words'
import { Button } from '@/components/ui/button'
import { ProposalCard } from '@/features/assistant/ProposalCard'
import { ProposedLinks } from '@/features/assistant/ProposedLinks'
import { WordsPackageView } from '@/features/words/WordsPackageView'

interface Props {
  messageId: string
  proposal: WordsProposal
  /** What was said of its links one by one (v1.39); read from the message. */
  links: Record<string, string | null>
  /** Set once somebody applied it; read from the message. */
  applied: Applied | null
  /** Set once somebody turned it down; read from the message. */
  dismissed: boolean
}

/**
 * Words for the record an agent proposed (`propose_words`), or an action that
 * produces words answered with - the Studio's Meanings, which names the
 * meanings a song shares with the songs that went out (ADR 0052). Word by
 * word, each with what keeping it writes and a box to leave it out, like a
 * package for the canon: one wrong meaning must not cost the right ones.
 *
 * Kept, the mark says how many words the record took (`Outcome.terms`) and
 * how many phrases were kept (`Outcome.notes`), and the way on leads where
 * they went: the phrases when any were kept, the register otherwise.
 *
 * A package of links alone is answered link by link (`ProposedLinks`, v1.39).
 */
export function ProposedWords({ links: said, ...props }: Props) {
  const navigate = useNavigate()
  const links = linksIn(props.proposal.package)
  if (links === null) return <WordByWord {...props} />
  return (
    <ProposedLinks
      {...props}
      links={links}
      said={said}
      onOpen={(termId) => void navigate(`/register/${termId}`)}
    />
  )
}

function WordByWord({ messageId, proposal, applied, dismissed }: Omit<Props, 'links'>) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const pack = proposal.package
  const all = wordItems(pack)
  const [chosen, setChosen] = useState<string[]>(all)

  const keep = useApplyProposal({
    messageId,
    message: t('words.keptFromChat'),
    refresh: [...refresh.term, ...refresh.note, keys.pendingProposals],
  })

  const kept = pack.words.some((word) => word.phrase === true)
  const first = applied?.terms?.[0]
  const answered = applied !== null || dismissed

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.proposedWords')}
      // How many would be kept, while that is still the question; once kept,
      // the mark says how many the record took.
      figure={answered ? undefined : String(chosen.length)}
      applied={applied}
      dismissed={dismissed}
      applyLabel={
        chosen.length === all.length ? t('words.keepAll') : t('words.keep', { n: chosen.length })
      }
      applying={keep.isPending || chosen.length === 0}
      // Whole when every box is ticked: the backend keeps the package as it
      // read it, rather than a list that happens to name all of it.
      onApply={() => keep.mutate(chosen.length === all.length ? undefined : { items: chosen })}
      appliedLabel={t('words.keptMark', {
        count: (applied?.terms?.length ?? 0) + (applied?.notes?.length ?? 0),
      })}
      afterApplied={
        kept ? (
          <Button size="xs" variant="ghost" onClick={() => void navigate('/notes?kind=phrase')}>
            {t('words.openPhrases')}
          </Button>
        ) : first !== undefined ? (
          <Button size="xs" variant="ghost" onClick={() => void navigate(`/register/${first}`)}>
            {t('words.open')}
          </Button>
        ) : undefined
      }
    >
      <WordsPackageView pack={pack} chosen={chosen} onChosen={setChosen} answered={answered} />
    </ProposalCard>
  )
}
