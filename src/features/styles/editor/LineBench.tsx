import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { Dices, Dna, GitCompare, LayoutGrid, RotateCcw, Save, Sparkles } from 'lucide-react'
import { startTask } from '@/lib/api/assistant'
import type { Composition, LinePick } from '@/lib/api/types'
import { createVersion, setMainVersion } from '@/lib/api/versions'
import { isDraft } from '@/lib/commentary'
import { offeredBricks } from '@/lib/phrases'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { draftOf, editStyleOf, keepLine, useStyleEditor } from '@/lib/styleEditor'
import {
  against,
  filedBlocks,
  moved,
  phraseKey,
  pickOf,
  rolled,
  sameLine,
  toggled,
} from '@/lib/styleLine'
import { say } from '@/lib/toast'
import {
  say as sayLabel,
  styleTypesOf,
  useProfile,
  useVocabulary,
  useWorkKind,
} from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Select } from '@/components/AppSelect'
import { Loaded } from '@/components/Loaded'
import { Scroll } from '@/components/Scroll'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { CopyButton } from '@/components/ui/copy-button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { SkeletonList } from '@/components/ui/skeleton'
import { AddPhraseDialog } from '@/features/styles/AddPhraseDialog'
import { BlockDetail } from '@/features/styles/editor/BlockDetail'
import { BlockGrid } from '@/features/styles/editor/BlockGrid'
import { DnaPanel } from '@/features/styles/editor/DnaPanel'
import { LineChips } from '@/features/styles/editor/LineChips'
import { LineWarnings } from '@/features/styles/editor/LineWarnings'

/** The profile's action that reads a saved style with a producer's eye. */
const REVIEW = 'style-review'

type Tab = 'build' | 'dna'

/**
 * A style built phrase by phrase (v1.31, ADR 0187): the line at the top, in
 * the order the generator weighs it; under it the blocks it is picked from,
 * and the channel's own phrases - beside each other where there is room, one
 * at a time where there is not.
 *
 * What it opens is a version, and what it saves is the next one: the version
 * read is never written over, so every style a song was made with stays.
 */
export function LineEditor({ workId, composition }: { workId: string; composition: Composition }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const kind = useWorkKind(workId)
  const roles = useVocabulary(workId).version_roles
  const types = styleTypesOf(config)
  const state = useStyleEditor()
  const work = useQuery(queries.work(workId))

  const versions = useQuery(queries.versions(workId))
  const lane = (versions.data ?? []).filter((one) => one.role === composition.role)
  // The version the role reads as: the main one, or the newest where none is.
  const standing = lane.find((one) => one.is_main || one.is_current) ?? lane[0] ?? null
  const version = lane.find((one) => one.id === state.version) ?? standing
  const read = useQuery({
    ...queries.styleLine(composition.key, version?.id ?? ''),
    enabled: version !== null,
  })

  const base = useMemo(() => (read.data ?? []).map(pickOf), [read.data])
  const name = draftOf(workId, version?.id ?? null)
  const line = state.drafts[name] ?? base
  const dirty = !sameLine(line, base)
  const ready = versions.isSuccess && (version === null || read.isSuccess)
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
  const [main, setMain] = useState(true)
  const [adding, setAdding] = useState<LinePick | null>(null)
  const change = against(line, base)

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

  const number = Math.max(0, ...lane.map((one) => one.revision)) + 1
  const draftRole = isDraft(roles, composition.role)
  const save = useAppMutation({
    mutationFn: async ({ text, blocks }: { text: string; blocks: Record<string, string> }) => {
      const made = await createVersion(workId, {
        role: composition.role,
        body: text,
        make_current: draftRole && main,
        parent_version_id: version?.id,
        ...(Object.keys(blocks).length === 0 ? {} : { meta: { blocks } }),
      })
      if (!draftRole) {
        if (main) await setMainVersion(workId, made.id)
        // Where none was chosen the newest stands for the role: one saved to
        // be tried would take that place without a word.
        else if (standing !== null && !standing.is_main) await setMainVersion(workId, standing.id)
      }
      return made
    },
    failure: 'styleEditor.failed',
    refresh: refresh.version(workId),
    onSuccess: (made) => {
      put(base)
      editStyleOf(workId, made.id)
      setChosen(null)
      say.ok(t('styleEditor.saved', { number: made.revision }))
    },
  })

  const review = config.prompts.find(
    (one) => one.key === REVIEW && (one.kinds ?? []).some((of) => of === kind),
  )
  const ask = useAppMutation({
    mutationFn: ({ action, versionId }: { action: string; versionId: string }) =>
      startTask(workId, action, { versionId }),
    refresh: [keys.activeTasks, keys.allChats],
    onSuccess: (started) => say.info(t('assistant.taskStarted', { title: started.title })),
  })

  const typeOf = (key: string | undefined) => types.find((one) => one.key === key)
  const named = (key: string | undefined) => {
    const type = typeOf(key)
    return type === undefined ? (key ?? '') : sayLabel(type.label)
  }
  const over =
    written?.limit !== undefined && written.length > written.limit
      ? written.length - written.limit
      : 0

  // A version that would not be read is said, not shown as an empty line.
  if (read.isError) {
    return (
      <Loaded query={read} plain>
        {() => null}
      </Loaded>
    )
  }
  return (
    <Loaded query={versions} plain fill skeleton={<SkeletonList rows={6} />}>
      {() => (
        <section
          aria-label={t('styleEditor.open')}
          className="@container flex min-h-0 flex-1 flex-col gap-3"
        >
          <header className="flex shrink-0 flex-wrap items-center gap-2">
            <h3 className="min-w-0 flex-1 basis-32 truncate font-semibold" title={work.data?.title}>
              {work.data?.title}
            </h3>
            {version === null ? (
              <span className="text-xs text-dim">{t('styleEditor.newVersion')}</span>
            ) : (
              <Select
                aria-label={t('styleEditor.version')}
                className="w-36"
                value={version.id}
                onChange={(id) => {
                  setChosen(null)
                  setReplaced(null)
                  editStyleOf(workId, id)
                }}
                options={lane.map((one) => ({
                  value: one.id,
                  label: `v${one.revision}${one.id === standing?.id ? ` · ${t('styleEditor.main')}` : ''}`,
                }))}
              />
            )}
            <Button
              variant={comparing ? 'soft' : 'icon'}
              size="icon-sm"
              aria-pressed={comparing}
              aria-label={t('styleEditor.compare')}
              title={t('styleEditor.compare')}
              disabled={version === null}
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
              {review !== undefined && (
                <Button
                  variant="icon"
                  size="icon-sm"
                  aria-label={t('styleEditor.review')}
                  title={
                    dirty || version === null
                      ? t('styleEditor.reviewSaveFirst')
                      : t('styleEditor.review')
                  }
                  disabled={dirty || version === null || ask.isPending}
                  onClick={() => {
                    if (version !== null) ask.mutate({ action: review.key, versionId: version.id })
                  }}
                >
                  <Sparkles aria-hidden />
                </Button>
              )}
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
              meaningOf={(id) =>
                sayLabel(bricks.data?.find((brick) => brick.id === id)?.explanation)
              }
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

            {comparing && version !== null && (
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
              />
            )}
          </section>

          <SegmentedControl
            aria-label={t('styleEditor.tabs')}
            className="shrink-0 self-start @4xl:hidden"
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
              className={cn('min-w-0 flex-1 @4xl:flex', tab !== 'build' && 'hidden')}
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
              className={cn('min-w-0 flex-1 @4xl:flex', tab !== 'dna' && 'hidden')}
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
            <Button
              variant="primary"
              disabled={
                !dirty ||
                line.length === 0 ||
                written === undefined ||
                writing.isPlaceholderData ||
                save.isPending
              }
              onClick={() => {
                if (written !== undefined)
                  save.mutate({ text: written.text, blocks: filedBlocks(written.phrases) })
              }}
            >
              <Save aria-hidden />
              {t('styleEditor.save', { number })}
            </Button>
            <Checkbox checked={main} onCheckedChange={(on) => setMain(on)}>
              {t('styleEditor.makeMain')}
            </Checkbox>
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
      )}
    </Loaded>
  )
}
