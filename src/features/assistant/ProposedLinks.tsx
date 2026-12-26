import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Check, Link2, X } from 'lucide-react'
import { answerLink } from '@/lib/api/assistant'
import type { Applied, WordsProposal } from '@/lib/api/types'
import { sayReason } from '@/lib/errors'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useApplyProposal } from '@/lib/useApplyProposal'
import type { ProposedLink } from '@/lib/words'
import { Button } from '@/components/ui/button'
import { ProposalCard } from '@/features/assistant/ProposalCard'

interface Props {
  messageId: string
  proposal: WordsProposal
  /** Every link of the package: it proposes nothing else (`linksIn`). */
  links: readonly ProposedLink[]
  /** What was said of them one by one, by key. */
  said: Record<string, string | null>
  applied: Applied | null
  dismissed: boolean
  /** The way to the register, once something was linked. */
  onOpen: (termId: string) => void
}

/**
 * Links between meanings of the register and works (v1.39, ADR 0208): each is a
 * yes or a no of its own, by the line that says it, and one press answers it.
 * The button under them links the ones nothing was said of yet.
 */
export function ProposedLinks({
  messageId,
  proposal,
  links,
  said,
  applied,
  dismissed,
  onOpen,
}: Props) {
  const { t } = useTranslation()
  const answer = useAppMutation({
    mutationFn: ({ item, yes }: { item: string; yes: boolean }) => answerLink(messageId, item, yes),
    refresh: [...refresh.term, keys.transcripts, keys.pendingProposals],
  })
  const rest = useApplyProposal({
    messageId,
    message: t('words.linked'),
    gesture: true,
    refresh: [...refresh.term, keys.pendingProposals],
  })
  const busy = answer.isPending || rest.isPending

  const chosen = applied?.chosen
  const fateOf = ({ item, whole }: ProposedLink): boolean | null => {
    if (said[item] !== undefined) return said[item] !== null
    if (dismissed) return false
    if (applied === null) return null
    return chosen == null || chosen.includes(item) || chosen.includes(whole)
  }
  const waiting = links.filter((link) => fateOf(link) === null).length
  const kept = links.filter((link) => fateOf(link) === true).length
  const first = applied?.terms?.[0]

  return (
    <ProposalCard
      messageId={messageId}
      title={t('assistant.proposedLinks')}
      warnings={(proposal.package.dropped ?? []).map(sayReason)}
      applied={applied}
      dismissed={dismissed}
      applyLabel={
        waiting === links.length
          ? t('words.linkAll', { count: waiting })
          : t('words.linkRest', { count: waiting })
      }
      applying={busy}
      onApply={() => rest.mutate(undefined)}
      appliedLabel={t('words.linkedMark', { count: kept })}
      afterApplied={
        first !== undefined && (
          <Button size="xs" variant="ghost" onClick={() => onOpen(first)}>
            {t('words.open')}
          </Button>
        )
      }
    >
      <ul className="flex flex-col">
        {links.map((link) => (
          <Row
            key={link.item}
            link={link}
            fate={fateOf(link)}
            busy={busy}
            onAnswer={(yes) => answer.mutate({ item: link.item, yes })}
          />
        ))}
      </ul>
      {applied === null && !dismissed && <p>{t('words.linkMeans')}</p>}
    </ProposalCard>
  )
}

/** A meaning, the work it is said to be in, and the line that says it. */
function Row({
  link: { word, work },
  fate,
  busy,
  onAnswer,
}: {
  link: ProposedLink
  /** Linked, turned down, or not answered yet. */
  fate: boolean | null
  busy: boolean
  onAnswer: (yes: boolean) => void
}) {
  const { t } = useTranslation()
  const names = { word: word.word, title: work.title }
  return (
    <li className="flex items-center gap-2 border-b border-line py-2 last:border-b-0">
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="text-sm">
          <b className="font-semibold text-text">{word.word}</b>
          <Stands word={word.word} known={word.known === true} />
          <span aria-hidden> → </span>
          <b className="font-semibold text-text">{work.title}</b>
        </span>
        {work.line !== undefined && (
          <span className="selectable font-mono text-xs">{work.line}</span>
        )}
        {word.note !== undefined && word.note !== '' && (
          <span className="text-faint">{word.note}</span>
        )}
      </span>
      {fate === null ? (
        <>
          <Button
            size="xs"
            disabled={busy}
            aria-label={t('words.linkOne', names)}
            onClick={() => onAnswer(true)}
          >
            <Link2 aria-hidden />
            {t('words.link')}
          </Button>
          <Button
            size="icon-xs"
            variant="ghost"
            disabled={busy}
            title={t('words.notIt')}
            aria-label={t('words.notItOne', names)}
            onClick={() => onAnswer(false)}
          >
            <X aria-hidden />
          </Button>
        </>
      ) : (
        <span className="flex shrink-0 items-center gap-1 text-xs text-dim">
          {fate ? (
            <Check aria-hidden className="size-3.5" />
          ) : (
            <X aria-hidden className="size-3.5" />
          )}
          {t(fate ? 'words.linkedOne' : 'words.notIt')}
        </span>
      )}
    </li>
  )
}

/** In how many works the register counts it now, or that it does not have it. */
function Stands({ word, known }: { word: string; known: boolean }) {
  const { t } = useTranslation()
  const terms = useQuery(queries.terms())
  const found = terms.data?.find(
    (term) => term.word.toLocaleLowerCase() === word.toLocaleLowerCase(),
  )
  if (found !== undefined) return <> · {t('words.inWorks', { count: found.uses })}</>
  return known || terms.data === undefined ? null : <> · {t('words.newToRegister')}</>
}
