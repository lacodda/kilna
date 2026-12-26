import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { open as openFiles } from '@tauri-apps/plugin-dialog'
import {
  BookPlus,
  Copy,
  Ellipsis,
  FilePlus2,
  Flag,
  GitBranch,
  Lightbulb,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  TriangleAlert,
  Wrench,
} from 'lucide-react'
import { attachAsset } from '@/lib/api/assets'
import { judgeTrial, pasteTrialTake, updateTrial } from '@/lib/api/trials'
import type {
  Composition,
  Judged,
  TrialBoard,
  TrialCard,
  TrialPatch,
  TrialVerdict,
} from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { mediaKindOf, SOUNDS } from '@/lib/media'
import { soundsIn } from '@/lib/pastedSound'
import { openTrialEditor } from '@/lib/styleEditor'
import { say } from '@/lib/toast'
import { useTextCheck } from '@/lib/useTextCheck'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { MarkedTextarea, type Mark } from '@/components/ui/marked-text'
import { Menu, MenuPopup, MenuSeparator, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { InlineField } from '@/components/ui/inline-field'
import { Textarea } from '@/components/ui/textarea'
import { Pane } from '@/components/ui/frame'
import type { About } from '@/lib/player'
import { AudioPlayer } from '@/components/AudioPlayer'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import { PhraseStrip } from '@/features/work/tabs/versions/PhraseStrip'
import { PHRASE_MARK, replaceUnknown } from '@/lib/phrases'
import type { LabRun } from '@/features/work/tabs/trials/useLabTask'
import { PluginBar } from '@/features/work/PluginBar'
import { useAboutWork } from '@/features/work/player'
import { TakeList } from '@/features/work/Takes'

interface Props {
  board: TrialBoard
  card: TrialCard
  /** The composition a trial is read and written by, when the lab has one. */
  composition: Composition | null
  /** A run writing a variation or the fix of this trial, if one is going. */
  run: LabRun | undefined
  /** Whether the profile has an action that proposes trials. */
  assisted: boolean
  onVary: () => void
  onAround: () => void
  onFix: () => void
  onStop: (key: string) => void
  onDelete: () => void
  onIntoWork: () => void
  onIntoDictionary: (phrase: string) => void
  onMakeWork: () => void
}

/**
 * The open trial (v0.95, ADR 0061): what it moves, its text read against the
 * dictionary as it is written, who to listen to, the takes it was heard by,
 * what came out, the verdict - and, once kept, where it goes.
 *
 * Everything is saved as it is left: the text and what came out a moment
 * after the typing stops, the short fields when the box is left.
 */
export function TrialDetail({
  board,
  card,
  composition,
  run,
  assisted,
  onVary,
  onAround,
  onFix,
  onStop,
  onDelete,
  onIntoWork,
  onIntoDictionary,
  onMakeWork,
}: Props) {
  const { t } = useTranslation()
  const { trial } = card
  // A text is read where it stands: nothing is run anywhere, so there is
  // nobody to listen to and no take to add (v1.40, ADR 0214). A trial that
  // has takes from before keeps showing them.
  const heard = board.judged === 'heard'
  const context = heard ? undefined : 'read'
  const withTakes = heard || card.takes.length > 0 || card.offered.length > 0
  const refresh = [keys.trialBoard(trial.work_id)]
  const about = useAboutWork(trial.work_id, 'trials')

  const patch = useAppMutation({
    mutationFn: (changes: TrialPatch) => updateTrial(trial.id, changes),
    failure: 'trials.saveFailed',
    refresh,
  })
  const judge = useAppMutation({
    mutationFn: (verdict: TrialVerdict | null) => judgeTrial(trial.id, verdict),
    failure: 'trials.judgeFailed',
    refresh,
  })
  const takes = useAppMutation({
    mutationFn: async (paths: string[]) => {
      for (const path of paths) await attachAsset(path, { trial_id: trial.id })
    },
    failure: 'trials.takeFailed',
    refresh,
  })

  const paste = useAppMutation({
    mutationFn: async (sounds: File[]) => {
      for (const sound of sounds) await pasteTrialTake(trial.id, sound)
    },
    failure: 'trials.takeFailed',
    refresh,
  })
  const pasteMutate = paste.mutate

  // Takes let go on the open trial are its takes (v0.243): the generator's
  // download lies in a folder that is open beside kilna.
  const zone = useRef<HTMLDivElement>(null)
  const over = useDesktopDrop(
    zone,
    (paths) => {
      const sounds = paths.filter((path) => mediaKindOf(path) === 'sound')
      const others = paths.length - sounds.length
      if (others > 0) say.warn(t('trials.notSounds', { count: others }))
      if (sounds.length > 0) takes.mutate(sounds)
    },
    { enabled: heard },
  )
  // So is a sound pasted while the trial is open, wherever the caret stands:
  // a box of text has no use for a file.
  useEffect(() => {
    if (!heard) return undefined
    const onPaste = (event: ClipboardEvent) => {
      const sounds = soundsIn(event)
      if (sounds.length === 0) return
      event.preventDefault()
      pasteMutate(sounds)
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
  }, [heard, pasteMutate])

  const addTakes = async () => {
    const chosen = await openFiles({
      multiple: true,
      title: t('trials.addTakes'),
      filters: [{ name: t('trials.sounds'), extensions: [...SOUNDS] }],
    })
    const paths = chosen === null ? [] : Array.isArray(chosen) ? chosen : [chosen]
    if (paths.length > 0) takes.mutate(paths.filter((path) => typeof path === 'string'))
  }

  const copy = () => {
    navigator.clipboard.writeText(trial.body).then(
      () => say.ok(t('trials.copied')),
      (cause: unknown) => say.failedTo(t('trials.copyFailed'), cause),
    )
  }

  const kept = trial.verdict === 'keep'
  const harvestable = kept && board.harvest_role !== null && board.harvest_kinds.length > 0

  return (
    <div
      ref={zone}
      data-dropping={over ? '' : undefined}
      className="flex min-h-0 min-w-0 flex-1 flex-col rounded-lg -outline-offset-2 data-dropping:outline-2 data-dropping:outline-accent data-dropping:outline-dashed"
    >
      <Pane
        label={t('trials.open')}
        bodyClassName="flex flex-col gap-3 px-3.5 py-3"
        head={
          <>
            <InlineField
              label={t('trials.angle')}
              labelHidden
              placeholder={t('trials.anglePlaceholder')}
              className="min-w-40 flex-1"
              value={trial.angle}
              // The promise, so a save that fails keeps what was typed for another
              // try rather than putting the old words back.
              onCommit={(angle) => patch.mutateAsync({ angle: angle ?? '' }).then(() => {})}
            />
            <SegmentedControl
              aria-label={t('trials.verdict.label')}
              value={trial.verdict ?? 'open'}
              onValueChange={(next) =>
                judge.mutate(next === 'open' ? null : (next as TrialVerdict))
              }
            >
              <Segment value="keep">{t('trials.verdict.keep')}</Segment>
              <Segment value="open">{t('trials.verdict.open')}</Segment>
              <Segment value="drop">{t('trials.verdict.drop')}</Segment>
            </SegmentedControl>
            <Button
              size="icon-sm"
              variant={trial.run_first ? 'soft' : 'ghost'}
              aria-pressed={trial.run_first}
              aria-label={t('trials.runFirst')}
              title={t('trials.runFirstHint')}
              onClick={() => patch.mutate({ run_first: !trial.run_first })}
            >
              <Flag aria-hidden className={cn(trial.run_first && 'text-accent')} />
            </Button>
            {composition !== null && (
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t('styleEditor.open')}
                title={t('styleEditor.open')}
                onClick={() => openTrialEditor(trial.work_id, trial.id)}
              >
                <SlidersHorizontal aria-hidden />
              </Button>
            )}
            <Button
              size="sm"
              variant="soft"
              onClick={copy}
              title={t('trials.copyHint', { context })}
            >
              <Copy aria-hidden />
              {t('trials.copy')}
            </Button>
            <Menu>
              <MenuTrigger
                render={<Button size="icon-sm" variant="ghost" aria-label={t('trials.more')} />}
              >
                <Ellipsis aria-hidden />
              </MenuTrigger>
              <MenuPopup align="end">
                <MenuAction icon={GitBranch} onClick={onVary}>
                  {t('trials.vary')}
                </MenuAction>
                {assisted && (
                  <MenuAction icon={Sparkles} onClick={onAround} disabled={run !== undefined}>
                    {t('trials.around')}
                  </MenuAction>
                )}
                {assisted && (
                  <MenuAction
                    icon={Wrench}
                    onClick={onFix}
                    disabled={run !== undefined || trial.outcome.trim() === ''}
                  >
                    {t('trials.fix')}
                  </MenuAction>
                )}
                <MenuSeparator />
                <MenuAction icon={Trash2} tone="danger" onClick={onDelete}>
                  {t('trials.delete')}
                </MenuAction>
              </MenuPopup>
            </Menu>
          </>
        }
      >
        {run !== undefined && (
          <p className="flex items-center gap-2 text-xs text-dim" role="status">
            <span
              aria-hidden
              className="size-2 animate-pulse rounded-full bg-accent forced-datum"
            />
            {run.key.includes(':fix:') ? t('trials.fixing') : t('trials.varying')}
            <Button size="xs" variant="ghost" onClick={() => onStop(run.key)}>
              {t('trials.stop')}
            </Button>
          </p>
        )}

        {card.lost_anchors.length > 0 && (
          <p className="flex items-start gap-2 rounded-md bg-warn-soft px-2.5 py-1.5 text-xs text-warn">
            <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />
            <span>
              {t('trials.lost')}{' '}
              {card.lost_anchors.map((anchor) => (
                <code key={anchor} className="mr-1.5 font-mono">
                  {anchor}
                </code>
              ))}
            </span>
          </p>
        )}

        <TrialText
          key={trial.id}
          workId={trial.work_id}
          role={board.harvest_role}
          body={trial.body}
          composition={composition}
          judged={board.judged}
          onSave={(body) => patch.mutate({ body })}
        />

        {(heard || trial.reference !== '') && (
          <InlineField
            label={t('trials.reference')}
            placeholder={t('trials.referencePlaceholder')}
            value={trial.reference}
            onCommit={(reference) =>
              patch.mutateAsync({ reference: reference ?? '' }).then(() => {})
            }
          />
        )}
        {card.source !== null && (
          <p className="text-xs text-dim">
            {t('trials.reworks')}{' '}
            <Link to={`/works/${card.source.work_id}/versions?version=${card.source.version_id}`}>
              {card.source.title} · r{card.source.revision}
              {card.source.label !== null && ` · ${card.source.label}`}
            </Link>
          </p>
        )}

        {withTakes && (
          <section aria-label={t('trials.takesTitle')} className="flex flex-col gap-1.5">
            <div className="flex items-center gap-2">
              <span className="caption">{t('trials.takesTitle')}</span>
              <Button
                size="xs"
                variant="ghost"
                disabled={takes.isPending || paste.isPending}
                onClick={() => void addTakes()}
              >
                <FilePlus2 aria-hidden />
                {t('trials.addTakes')}
              </Button>
            </div>
            {card.takes.length > 0 ? (
              <Takes card={card} about={about} />
            ) : (
              card.offered.length === 0 && (
                <p className="text-xs text-faint">{t('trials.noTakes')}</p>
              )
            )}
            {/* What a generator makes of the trial's text (v0.231): its takes
              wait here, each with the link it is heard at, until one is
              fetched in or let go. */}
            <PluginBar target="trial" id={trial.id} />
            {card.offered.length > 0 && (
              <div className="flex flex-col gap-1.5">
                <span className="caption">{t('takes.onTrial')}</span>
                <TakeList takes={card.offered} about={about} length={null} refresh={refresh} />
              </div>
            )}
          </section>
        )}

        <Outcome
          key={`outcome-${trial.id}`}
          outcome={trial.outcome}
          judged={board.judged}
          onSave={(outcome) => patch.mutate({ outcome })}
        />

        {kept && (
          <section aria-label={t('trials.harvestTitle')} className="flex flex-col gap-1.5">
            <span className="caption">{t('trials.harvestTitle')}</span>
            <div className="flex flex-wrap gap-1.5">
              {harvestable && (
                <Button size="sm" variant="primary" onClick={onIntoWork}>
                  <Lightbulb aria-hidden />
                  {t('trials.intoWork')}
                </Button>
              )}
              {composition !== null && (
                <Button size="sm" variant="soft" onClick={() => onIntoDictionary(trial.body)}>
                  <BookPlus aria-hidden />
                  {t('trials.intoDictionary')}
                </Button>
              )}
              {harvestable && (
                <Button size="sm" variant="ghost" onClick={onMakeWork}>
                  {t('trials.makeWork')}
                </Button>
              )}
            </div>
            {card.harvest.length > 0 && (
              <ul className="flex flex-col gap-0.5 text-xs">
                {card.harvest.map((went) =>
                  went.kind === 'version' ? (
                    <li key={went.version_id}>
                      →{' '}
                      <Link to={`/works/${went.work_id}/versions?version=${went.version_id}`}>
                        {went.title} · r{went.revision}
                        {went.label !== null && ` · ${went.label}`}
                      </Link>
                    </li>
                  ) : (
                    <li key={went.brick_id}>
                      → <Link to={`/styles?brick=${went.brick_id}`}>{went.name}</Link>
                    </li>
                  ),
                )}
              </ul>
            )}
          </section>
        )}
      </Pane>
    </div>
  )
}

/** How long the typing has to stop before a text is saved. */
const SETTLE = 700

/**
 * The text of a trial, read against the dictionary as it is typed (v0.94's
 * reading, ADR 0060): a phrase it knows marked, a tag it does not dotted, and
 * under the text what each known phrase means and the unknown ones one press
 * from the dictionary. Saved a moment after the typing stops, and when left.
 */
function TrialText({
  workId,
  role,
  body,
  composition,
  judged,
  onSave,
}: {
  workId: string
  role: string | null
  body: string
  composition: Composition | null
  judged: Judged
  onSave: (body: string) => void
}) {
  const { t } = useTranslation()
  const [text, setText] = useState(body)
  const saved = useRef(body)
  const focused = useRef(false)

  // The stored text moved under a box nobody is typing in - a variation
  // written by the assistant, an undo: the box takes it.
  useEffect(() => {
    if (!focused.current && body !== saved.current) {
      saved.current = body
      setText(body)
    }
  }, [body])

  useEffect(() => {
    if (text === saved.current) return undefined
    const timer = window.setTimeout(() => {
      saved.current = text
      onSave(text)
    }, SETTLE)
    return () => window.clearTimeout(timer)
  }, [text, onSave])

  const { check, current } = useTextCheck(
    composition === null || role === null ? null : text,
    false,
    role === null ? null : { workId, role },
  )
  const marks: Mark[] =
    check === undefined || !current
      ? []
      : check.marks.flatMap((mark) => {
          if (mark.phrase !== undefined) {
            return [
              {
                start: mark.start,
                end: mark.end,
                className: `${PHRASE_MARK} phrase-${String(mark.phrase)}`,
              },
            ]
          }
          if (mark.unknown !== undefined) {
            return [{ start: mark.start, end: mark.end, className: 'phrase-unknown' }]
          }
          return []
        })

  return (
    <div className="selectable flex flex-col overflow-hidden ring-in rounded-md border border-line bg-bg">
      <MarkedTextarea
        aria-label={t('trials.body')}
        placeholder={t('trials.bodyPlaceholder', {
          context: judged === 'read' ? 'read' : undefined,
        })}
        value={text}
        onChange={setText}
        onFocus={() => {
          focused.current = true
        }}
        onBlur={() => {
          focused.current = false
          if (text !== saved.current) {
            saved.current = text
            onSave(text)
          }
        }}
        marks={marks}
        className={cn(
          'block min-h-16 w-full px-3 py-2 text-sm leading-relaxed whitespace-pre-wrap break-words',
          judged === 'heard' && 'font-mono',
        )}
      />
      {composition !== null && check !== undefined && (
        <PhraseStrip
          check={check}
          composition={composition}
          onReplace={(unknown, phrase) => {
            if (current) setText(replaceUnknown(text, check, unknown, phrase).text)
          }}
        />
      )}
    </div>
  )
}

/** What came out once the trial was heard or read, saved as it is written. */
function Outcome({
  outcome,
  judged,
  onSave,
}: {
  outcome: string
  judged: Judged
  onSave: (outcome: string) => void
}) {
  const { t } = useTranslation()
  const [text, setText] = useState(outcome)
  const saved = useRef(outcome)
  useEffect(() => {
    if (text === saved.current) return undefined
    const timer = window.setTimeout(() => {
      saved.current = text
      onSave(text)
    }, SETTLE)
    return () => window.clearTimeout(timer)
  }, [text, onSave])
  return (
    <label className="flex flex-col gap-1">
      <span className="caption">{t('trials.outcome')}</span>
      <Textarea
        rows={2}
        autoResize
        maxRows={10}
        value={text}
        placeholder={t('trials.outcomePlaceholder', {
          context: judged === 'read' ? 'read' : undefined,
        })}
        onChange={(event) => setText(event.target.value)}
        onBlur={() => {
          if (text !== saved.current) {
            saved.current = text
            onSave(text)
          }
        }}
      />
    </label>
  )
}

/** The takes of a trial, one player for all of them. */
function Takes({ card, about }: { card: TrialCard; about: About }) {
  const { t } = useTranslation()
  const tracks = card.takes.map((take, index) => ({
    path: take.path,
    name: take.label ?? take.original_name ?? t('trials.take', { n: index + 1 }),
    where: t('trials.attached'),
  }))
  const [selected, setSelected] = useState(tracks[0]?.path ?? '')
  // A take that has just been added is the one to hear: it opens in the
  // player, or nothing there would say that it landed.
  const [known, setKnown] = useState(tracks.length)
  if (tracks.length !== known) {
    setKnown(tracks.length)
    if (tracks.length > known) setSelected(tracks.at(-1)!.path)
  }
  return <AudioPlayer tracks={tracks} selected={selected} onSelect={setSelected} about={about} />
}
