import { useMemo, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { Dices, Dna, GitCompare, LayoutGrid, RotateCcw } from 'lucide-react'
import type { Composition, LinePick, SaidField, WrittenLine } from '@/lib/api/types'
import { updateWork } from '@/lib/api/works'
import { offeredBricks } from '@/lib/phrases'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { keepLine, useStyleEditor } from '@/lib/styleEditor'
import { against, moved, phraseKey, rolled, sameLine, toggled } from '@/lib/styleLine'
import { say } from '@/lib/toast'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Loaded } from '@/components/Loaded'
import { Scroll } from '@/components/Scroll'
import { Button } from '@/components/ui/button'
import { CopyButton } from '@/components/ui/copy-button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { SkeletonList } from '@/components/ui/skeleton'
import { AddPhraseDialog } from '@/features/styles/AddPhraseDialog'
import { BlockDetail } from '@/features/styles/editor/BlockDetail'
import { BlockGrid } from '@/features/styles/editor/BlockGrid'
import { DnaPanel } from '@/features/styles/editor/DnaPanel'
import { LineChips } from '@/features/styles/editor/LineChips'
import { LineWarnings } from '@/features/styles/editor/LineWarnings'

type Tab = 'build' | 'dna'

/** The line as it stands, for whoever keeps it. */
export interface LineNow {
  line: LinePick[]
  /** The line written out; undefined while it is not this very line's. */
  written: WrittenLine | undefined
  /** Whether it is another line than the one it was opened as. */
  dirty: boolean
}

interface Props {
  workId: string
  composition: Composition
  title: string
  /** What an unsaved line is kept under. */
  name: string
  /** The line as saved. */
  base: LinePick[]
  /** Whether that has been read. */
  ready: boolean
  /** Which text it is, at the right of the title. */
  which: ReactNode
  /** Whether there is a saved line to hold this one against. */
  comparable: boolean
  /** What else can be done with the line, beside the dice. */
  tools?: (now: LineNow) => ReactNode
  /** How it is kept. */
  keep: (now: LineNow) => ReactNode
}

/**
 * The bench a style is built on phrase by phrase (v1.31, ADR 0187): the line
 * at the top, in the order the generator weighs it; under it the blocks it is
 * picked from, and the channel's own phrases - beside each other where there
 * is room, one at a time where there is not.
 *
 * It knows nothing of what the line is a text of: a version of a song's
 * style, or a trial of an experiment (v1.32), say so and keep it themselves.
 */
export function LineBench({
  workId,
  composition,
  title,
  name,
  base,
  ready,
  which,
  comparable,
  tools,
  keep,
}: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const types = styleTypesOf(config)
  const line = useStyleEditor().drafts[name] ?? base
  const dirty = !sameLine(line, base)
  // A line put in place of another whole, and the one it took the place of.
  // Said here and not in a toast, which would lie over the button that saves.
  const [replaced, setReplaced] = useState<{ said: string; before: LinePick[] } | null>(null)
  const put = (next: LinePick[]) => {
    setReplaced(null)
    keepLine(name, sameLine(next, base) ? null : next)
  }

  const writing = useQuery({
    ...queries.writtenLine(composition.key, workId, line),
    enabled: ready,
    placeholderData: keepPreviousData,
  })
  const written = writing.data
  const phrases = new Map((written?.phrases ?? []).map((one) => [phraseKey(one.text), one]))
  const blockOf = (pick: LinePick) => phrases.get(phraseKey(pick.text))?.type_key ?? pick.type_key

  const bricks = useQuery(queries.styleBricksMatching(null, ''))
  const house = useQuery(queries.houseStyles())
  const dna = useQuery(queries.channelDna(composition.key))
  const offered = useMemo(() => {
    const own = new Set(house.data ?? [])
    return new Map(
      composition.parts.map((part) => [
        part.type,
        offeredBricks(bricks.data ?? [], part.type, own, types),
      ]),
    )
  }, [bricks.data, house.data, composition, types])

  const [tab, setTab] = useState<Tab>('build')
  const [block, setBlock] = useState(composition.parts[0]?.type ?? '')
  const [chosen, setChosen] = useState<string | null>(null)
  const [comparing, setComparing] = useState(false)
  const [adding, setAdding] = useState<LinePick | null>(null)
  const change = against(line, base)

  // Another text: what was picked out of the last one, and the way back to it,
  // went with it.
  const [seen, setSeen] = useState(name)
  if (seen !== name) {
    setSeen(name)
    setChosen(null)
    setReplaced(null)
  }

  const toggle = (pick: LinePick) => {
    setChosen(null)
    put(toggled(line, pick))
  }
  /** Another line in place of this one, one press from back. */
  const replace = (next: LinePick[], said: string) => {
    setChosen(null)
    put(next)
    setReplaced({ said, before: line })
  }

  /** The field closes the line from now on, so the phrase leaves it. */
  const toField = useAppMutation({
    mutationFn: ({ field }: { phrase: string; field: SaidField }) =>
      updateWork(workId, { meta: { [field.field]: field.value } }),
    refresh: [...refresh.words, keys.work(workId), keys.styleLines],
    onSuccess: (_, { phrase }) =>
      put(line.filter((pick) => phraseKey(pick.text) !== phraseKey(phrase))),
  })

  const now: LineNow = { line, dirty, written: writing.isPlaceholderData ? undefined : written }

  const typeOf = (key: string | undefined) => types.find((one) => one.key === key)
  const named = (key: string | undefined) => {
    const type = typeOf(key)
    return type === undefined ? (key ?? '') : sayLabel(type.label)
  }
  const over =
    written?.limit !== undefined && written.length > written.limit
      ? written.length - written.limit
      : 0

  return (
    <section
      aria-label={t('styleEditor.open')}
      className="@container flex min-h-0 flex-1 flex-col gap-3"
    >
      <header className="flex shrink-0 flex-wrap items-center gap-2">
        <h3 className="min-w-0 flex-1 basis-32 truncate font-semibold" title={title}>
          {title}
        </h3>
        {which}
        <Button
          variant={comparing ? 'soft' : 'icon'}
          size="icon-sm"
          aria-pressed={comparing}
          aria-label={t('styleEditor.compare')}
          title={t('styleEditor.compare')}
          disabled={!comparable}
          onClick={() => setComparing(!comparing)}
        >
          <GitCompare aria-hidden />
        </Button>
      </header>

      <section
        aria-label={t('styleEditor.line')}
        className="flex shrink-0 flex-col gap-2 border-b border-line pb-3"
      >
        <div className="flex items-center gap-1.5">
          <h4 className="caption">{t('styleEditor.line')}</h4>
          <span className="truncate text-xs text-faint">{t('styleEditor.order')}</span>
          <span
            className={cn(
              'ml-auto shrink-0 text-xs tabular-nums',
              over > 0 ? 'text-bad' : 'text-dim',
            )}
          >
            {written === undefined
              ? ''
              : written.limit === undefined
                ? t('compose.length', { count: written.length })
                : t('compose.lengthOf', { count: written.length, limit: written.limit })}
          </span>
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={t('styleEditor.roll')}
            title={t('styleEditor.roll')}
            disabled={dna.data === undefined || bricks.data === undefined}
            onClick={() => {
              const ids = new Set([...offered.values()].flat().map((brick) => brick.id))
              const next = rolled(dna.data!, composition, ids)
              if (next.length === 0) say.info(t('styleEditor.rollNothing'))
              else replace(next, t('styleEditor.rolled'))
            }}
          >
            <Dices aria-hidden />
          </Button>
          {tools?.(now)}
          <CopyButton
            value={written?.text ?? ''}
            label={t('styleEditor.copy')}
            copiedLabel={t('assistant.copied')}
            className="opacity-100"
            disabled={line.length === 0 || writing.isPlaceholderData}
          />
        </div>

        <LineChips
          line={line}
          closing={written?.closing ?? []}
          chosen={chosen}
          blockOf={(pick) => named(blockOf(pick))}
          known={(pick) => phrases.get(phraseKey(pick.text))}
          meaningOf={(id) => sayLabel(bricks.data?.find((brick) => brick.id === id)?.explanation)}
          added={comparing ? change.added : []}
          onChoose={(pick) => {
            setChosen(pick === null ? null : phraseKey(pick.text))
            const its = pick === null ? undefined : blockOf(pick)
            if (its !== undefined) {
              setBlock(its)
              setTab('build')
            }
          }}
          onMove={(pick, by) => put(moved(line, pick.text, by))}
          onRemove={toggle}
        />

        {comparing && comparable && (
          <p className="text-xs text-dim">
            {change.added.length === 0 && change.removed.length === 0 ? (
              t('styleEditor.sameAsSaved')
            ) : (
              <>
                <span className="text-good">
                  {t('styleEditor.addedToo')} {change.added.length}
                </span>
                {' · '}
                <span className="text-bad">
                  {t('styleEditor.removedToo')} {change.removed.length}
                </span>{' '}
                <del>{change.removed.map((one) => one.text).join(', ')}</del>
              </>
            )}
          </p>
        )}

        {written !== undefined && line.length > 0 && (
          <LineWarnings
            written={written}
            over={over}
            nameOf={named}
            onAdd={(phrase) => setAdding({ text: phrase.text, type_key: phrase.type_key })}
            fieldName={(key) =>
              sayLabel(config.work_meta_fields.find((one) => one.key === key)?.label) || key
            }
            onField={(phrase, field) => toField.mutate({ phrase, field })}
            writing={toField.isPending}
          />
        )}
      </section>

      <SegmentedControl
        aria-label={t('styleEditor.tabs')}
        className="shrink-0 self-start @3xl:hidden"
        value={tab}
        onValueChange={(next) => setTab(next as Tab)}
      >
        <Segment value="build">
          <LayoutGrid aria-hidden />
          {t('styleEditor.build')}
        </Segment>
        <Segment value="dna">
          <Dna aria-hidden />
          {t('styleEditor.dna')}
        </Segment>
      </SegmentedControl>

      <div className="flex min-h-0 flex-1 gap-4">
        <Scroll
          label={t('styleEditor.build')}
          className={cn('min-w-0 flex-1 @3xl:flex', tab !== 'build' && 'hidden')}
          contentClassName="flex flex-col gap-3 pr-1"
        >
          <BlockGrid
            composition={composition}
            types={types}
            line={line}
            blockOf={blockOf}
            open={block}
            onOpen={setBlock}
          />
          <BlockDetail
            key={block}
            type={typeOf(block)}
            part={composition.parts.find((one) => one.type === block)}
            bricks={offered.get(block) ?? []}
            dna={dna.data?.phrases ?? []}
            line={line}
            onToggle={toggle}
          />
        </Scroll>
        <Scroll
          label={t('styleEditor.dna')}
          className={cn('min-w-0 flex-1 @3xl:flex', tab !== 'dna' && 'hidden')}
          contentClassName="flex flex-col gap-3 pr-1"
        >
          <Loaded query={dna} plain skeleton={<SkeletonList rows={4} />}>
            {(own) => (
              <DnaPanel
                composition={composition}
                types={types}
                dna={own}
                line={line}
                onToggle={toggle}
              />
            )}
          </Loaded>
        </Scroll>
      </div>

      {replaced !== null && (
        <p role="status" className="flex shrink-0 items-center gap-2 text-sm text-dim">
          {replaced.said}
          <Button variant="link" size="sm" onClick={() => put(replaced.before)}>
            {t('toast.undo')}
          </Button>
        </p>
      )}

      <footer className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-line pt-3">
        {keep(now)}
        {dirty && (
          <span className="ml-auto flex items-center gap-2">
            <span className="text-xs text-warn">{t('styleEditor.unsaved')}</span>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => replace(base, t('styleEditor.reverted'))}
            >
              <RotateCcw aria-hidden />
              {t('styleEditor.revert')}
            </Button>
          </span>
        )}
      </footer>

      {adding !== null && (
        <AddPhraseDialog
          open
          onOpenChange={(open) => {
            if (!open) setAdding(null)
          }}
          composition={composition}
          phrase={adding.text}
          typeOf={adding.type_key}
        />
      )}
    </section>
  )
}
