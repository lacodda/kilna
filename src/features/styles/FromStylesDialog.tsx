import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { BookPlus, Eye } from 'lucide-react'
import type { Composition, FoundPhrase } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { EmptyState } from '@/components/ui/empty-state'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { SkeletonList } from '@/components/ui/skeleton'
import { Dialog } from '@/components/AppDialog'
import { Loaded } from '@/components/Loaded'
import { RowTick } from '@/components/RowTick'
import { AddPhraseDialog } from '@/features/styles/AddPhraseDialog'
import { TaskPreviewDialog } from '@/features/assistant/TaskPreviewDialog'
import { useAssistant } from '@/lib/useAssistant'
import { useProfile } from '@/lib/useProfile'
import { useTicks } from '@/lib/useTicks'
import { useExplainPhrases } from '@/features/styles/useExplainPhrases'
import { usePhrasesAside } from '@/features/styles/usePhrasesAside'
import { isButton } from '@/lib/actions'

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  composition: Composition
}

/** How many "The first..." ticks: as many as one answer explains well. */
const FIRST = 20

/** The fewest works a phrase is in to be listed, as the filter offers them. */
const WIDE = [1, 2, 3, 5] as const

/** A list longer than this opens on the phrases said more than once. */
const LONG = 40

/** The phrases still to be sorted out, or the ones set aside. */
type Shelf = 'new' | 'aside'

/**
 * The owner's own dictionary, read out of their own texts (v0.94): every tag
 * the texts of the composition's role say that the dictionary does not know,
 * most widely written first, each with how many works and versions say it.
 * The ticked ones go to "Explain" in one task, whose answer is bricks kept
 * one click each; one can be kept by hand straight from here.
 *
 * Years of texts say thousands of tags once (v0.241): a long list opens on
 * those in two works or more, and the ones that are no phrase to keep are
 * set aside - out of this list and of every text - until brought back from
 * the shelf beside it.
 *
 * Read afresh on every opening: the texts are what it reads.
 */
export function FromStylesDialog({ open, onOpenChange, composition }: Props) {
  const { t } = useTranslation()
  const found = useQuery(queries.phrasesFromTexts(composition.key))
  const explain = useExplainPhrases(composition.key)
  const { setAside, bringBack, pending } = usePhrasesAside(composition.key)
  const [shelf, setShelf] = useState<Shelf>('new')
  // Null until it is chosen: how long the list is says where it opens.
  const [chosenWide, setWide] = useState<number | null>(null)
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set())
  const [adding, setAdding] = useState<string | null>(null)
  const [previewing, setPreviewing] = useState(false)
  const assistant = useAssistant()
  const action = useProfile()
    .config.prompts.filter(isButton)
    .find((prompt) => prompt.scope === 'phrases')

  const all = found.data ?? []
  const fresh = all.filter((one) => !one.aside)
  const aside = all.filter((one) => one.aside)
  const often = fresh.some((one) => one.works > 1)
  const wide = chosenWide ?? (fresh.length > LONG && often ? 2 : 1)
  const shown = shelf === 'aside' ? aside : fresh.filter((one) => one.works >= wide)
  const ticks = useTicks(
    shown.map((one) => one.phrase),
    ticked,
    setTicked,
  )
  const chosen = shown.filter((one) => ticked.has(one.phrase))
  const turnTo = (next: string) => {
    setShelf(next === 'aside' ? 'aside' : 'new')
    ticks.clear()
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('phrases.fromTextsTitle', { name: sayLabel(composition.label) })}
      description={t('phrases.fromTextsBody')}
      size="lg"
      footer={
        all.length === 0 ? undefined : shelf === 'aside' ? (
          <Button
            variant="primary"
            disabled={chosen.length === 0 || pending}
            onClick={() => {
              bringBack(chosen.map((one) => one.phrase))
              ticks.clear()
            }}
          >
            {t('phrases.bringBackN', { count: chosen.length })}
          </Button>
        ) : (
          <>
            <Button
              disabled={chosen.length === 0 || pending}
              onClick={() => {
                setAside(chosen.map((one) => one.phrase))
                ticks.clear()
              }}
            >
              {t('phrases.setAsideN', { count: chosen.length })}
            </Button>
            {explain.label !== undefined && (
              <>
                <Button
                  variant="icon"
                  size="icon-sm"
                  title={t('assistant.previewTask', { label: explain.label })}
                  aria-label={t('assistant.previewTask', { label: explain.label })}
                  disabled={chosen.length === 0}
                  onClick={() => setPreviewing(true)}
                >
                  <Eye aria-hidden />
                </Button>
                <Button
                  variant="primary"
                  disabled={chosen.length === 0 || explain.pending}
                  onClick={() => {
                    explain.explain(
                      chosen.map((one) => ({ phrase: one.phrase, count: one.versions })),
                    )
                    onOpenChange(false)
                  }}
                >
                  {t('phrases.explainN', { label: explain.label, count: chosen.length })}
                </Button>
              </>
            )}
          </>
        )
      }
    >
      <Loaded
        query={found}
        skeleton={<SkeletonList rows={6} />}
        isEmpty={(list) => list.length === 0}
        emptyState={<EmptyState plain title={t('phrases.fromTextsNone')} className="py-2" />}
        plain
      >
        {() => (
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <SegmentedControl aria-label={t('phrases.list')} value={shelf} onValueChange={turnTo}>
                <Segment value="new">{t('phrases.toSort', { count: fresh.length })}</Segment>
                <Segment value="aside">{t('phrases.asideList', { count: aside.length })}</Segment>
              </SegmentedControl>
              {shelf === 'new' && (
                <span className="flex items-center gap-2 text-xs text-dim">
                  {t('phrases.inWorks')}
                  <SegmentedControl
                    aria-label={t('phrases.inWorks')}
                    value={String(wide)}
                    onValueChange={(next) => setWide(Number(next))}
                  >
                    {WIDE.map((count) => (
                      <Segment key={count} value={String(count)}>
                        {count === 1 ? t('phrases.anyWorks') : t('phrases.worksFrom', { count })}
                      </Segment>
                    ))}
                  </SegmentedControl>
                </span>
              )}
            </div>
            {shown.length === 0 ? (
              <EmptyState
                plain
                title={t(shelf === 'aside' ? 'phrases.asideNone' : 'phrases.noneWide')}
                className="py-2"
              />
            ) : (
              <>
                {/* Every phrase at once, or none (v0.132): the mixed state
                    says some are ticked. */}
                <span className="flex items-center gap-2 text-xs text-dim">
                  <Checkbox
                    checked={ticks.all}
                    indeterminate={chosen.length > 0 && !ticks.all}
                    onCheckedChange={ticks.toggleAll}
                    aria-label={t('phrases.pickAll')}
                  />
                  {t('phrases.picked', { count: chosen.length, total: shown.length })}
                  {shelf === 'new' && shown.length > FIRST && (
                    <Button
                      variant="ghost"
                      size="xs"
                      onClick={() =>
                        setTicked(new Set(shown.slice(0, FIRST).map((one) => one.phrase)))
                      }
                    >
                      {t('phrases.takeFirst', { count: FIRST })}
                    </Button>
                  )}
                </span>
                <ul className="flex max-h-[50vh] flex-col gap-1 overflow-y-auto pr-1 text-xs">
                  {shown.map((one) => (
                    <FoundRow
                      key={one.phrase}
                      found={one}
                      ticked={ticked.has(one.phrase)}
                      onToggle={(extend) => ticks.toggle(one.phrase, extend)}
                      onAdd={shelf === 'new' ? () => setAdding(one.phrase) : undefined}
                    />
                  ))}
                </ul>
              </>
            )}
          </div>
        )}
      </Loaded>
      {previewing && action !== undefined && (
        <TaskPreviewDialog
          open
          onOpenChange={setPreviewing}
          target={{
            on: 'phrases',
            composition: composition.key,
            phrases: chosen.map((one) => ({ phrase: one.phrase, count: one.versions })),
          }}
          action={action}
          onStarted={(started) => {
            setPreviewing(false)
            onOpenChange(false)
            assistant.open(started.chatId)
          }}
        />
      )}
      {adding !== null && (
        <AddPhraseDialog
          open
          onOpenChange={(next) => {
            if (!next) setAdding(null)
          }}
          composition={composition}
          phrase={adding}
        />
      )}
    </Dialog>
  )
}

/** One phrase of the list: how widely it is written, where, and the phrase
 *  of the dictionary it is close to. */
function FoundRow({
  found,
  ticked,
  onToggle,
  onAdd,
}: {
  found: FoundPhrase
  ticked: boolean
  onToggle: (extend: boolean) => void
  onAdd: (() => void) | undefined
}) {
  const { t } = useTranslation()
  return (
    <li className="flex items-center gap-2">
      <RowTick
        label={t('phrases.pick', { phrase: found.phrase })}
        checked={ticked}
        onToggle={onToggle}
      />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-sm text-text">
          <span className="font-mono">{found.phrase}</span>
          {found.like !== undefined && (
            <span className="ml-2 text-xs text-faint">
              {t('phrases.like', { phrase: found.like.phrase })}
            </span>
          )}
        </span>
        <span className="truncate text-faint">
          {t('phrases.writtenIn', { works: found.works, versions: found.versions })}
          {found.seen_in.length > 0 && ` · ${found.seen_in.join(', ')}`}
        </span>
      </span>
      {onAdd !== undefined && (
        <Button
          variant="icon"
          size="icon-sm"
          title={t('phrases.addByHand')}
          aria-label={t('phrases.addByHandOf', { phrase: found.phrase })}
          onClick={onAdd}
        >
          <BookPlus aria-hidden />
        </Button>
      )}
    </li>
  )
}
