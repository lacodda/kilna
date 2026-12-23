import { MovementPick } from '@/features/work/tabs/frame/MovementPick'
import { FrameResult } from '@/features/work/tabs/frame/FrameResult'
import { BrickPick } from '@/features/cover/BrickPick'
import { LAYERS } from '@/lib/layers'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { useOneOpen } from '@/lib/folded'
import { cn } from '@/lib/utils'
import { Switch } from '@/components/ui/switch'
import type { CoverBricks } from '@/lib/api/types'
import { fixFrame, frameFraming } from '@/lib/coverFix'
import { cropKey, layoutKey } from '@/lib/subjectWords'
import { styleName } from '@/lib/styleBrick'
import { GroundPick } from '@/features/cover/Staging'
import { AccentPick } from '@/features/work/tabs/cover/AccentPick'
import { BackgroundPick } from '@/features/work/tabs/cover/BackgroundPick'
import { CoverProblems } from '@/features/work/tabs/cover/CoverNotes'
import type { ContractFix } from '@/lib/api/types'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import type { FramePrompts, Frame as WorkFrame, FrameView, Work } from '@/lib/api/types'
import { updateWork } from '@/lib/api/works'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { onCopyFailure } from '@/lib/copyFailure'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { CopyButton } from '@/components/ui/copy-button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { SkeletonList } from '@/components/ui/skeleton'
import { Frame, Pane } from '@/components/ui/frame'
import { Panel } from '@/components/ui/panel'
import { Scroll } from '@/components/Scroll'
import { Loaded } from '@/components/Loaded'
import { DetailSwitches } from '@/features/cover/DetailSwitches'
import { FramingPicker } from '@/features/cover/FramingPicker'
import { SchemeView } from '@/features/cover/SchemeView'
import { PromptBar } from '@/features/cover/PromptBar'
import { DraftText, OneOpenSection, Section } from '@/features/cover/Section'
import { ReleaseMetaStatus } from '@/features/work/ReleaseMetaStatus'
import { useCoverEdit } from '@/features/work/tabs/cover/useCoverEdit'

interface Props {
  work: Work
}

/** The lengths a loop is offered in, in seconds: the mockup's four. */
const LENGTHS = [4, 6, 8, 10]

/** The frame's three prompts, in the order they are pasted into a generator. */
const PROMPTS = ['still', 'loop', 'negative'] as const satisfies readonly (keyof FramePrompts)[]

/**
 * The picture a work plays under for its whole length (v0.86, ADR 0046): a
 * still, and a loop made from it.
 *
 * Since v0.88 the still is built from the work's cover without its words
 * by default - the same idea, hero, style, ground and mark, no title and no
 * dressing - in a layout of its own when the cover's does not suit a
 * picture with nothing written on it. A still written whole, as every frame
 * was before, stays the person's ("own scene"). The loop's settings are as
 * they were: how long one turn runs, whether the camera holds, whether the
 * last frame meets the first.
 *
 * Laid out as the mockup's s-frame: what is chosen on the left, what is
 * copied on the right. The prompts and the scheme are written on the Rust
 * side (`frame_view`), so what is copied here is what an agent gets too.
 */
export function FrameTab({ work }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const cover = useCoverEdit(work)
  const view = useQuery(queries.frameView(work.id))

  const save = useAppMutation({
    mutationFn: (frame: WorkFrame) => updateWork(work.id, { frame }),
    failure: 'frame.saveFailed',
    refresh: [keys.work(work.id), keys.pictures],
    onSuccess: (updated) => client.setQueryData(keys.work(work.id), updated),
  })

  /**
   * Change a part of the frame and send the whole of it, made over the frame
   * in the cache - two switches pressed in a row both land - and written back
   * before the save goes. A refusal reads the work again.
   */
  const change = (patch: Partial<WorkFrame>) => {
    const held = client.getQueryData<Work | null>(keys.work(work.id))
    const next = { ...(held?.frame ?? work.frame), ...patch }
    if (held != null) client.setQueryData<Work>(keys.work(work.id), { ...held, frame: next })
    save.mutate(next, {
      onError: () => void client.invalidateQueries({ queryKey: keys.work(work.id) }),
    })
  }
  const { frame } = work
  const { config } = useProfile()
  const layerTypes = LAYERS.flatMap((key) => {
    const type = styleTypesOf(config).find((one) => one.key === key)
    return type === undefined || (type.retired !== undefined && type.retired !== null)
      ? []
      : [{ key: type.key, label: sayLabel(type.label) }]
  })
  const built = view.data?.from_cover ?? frame.built ?? frame.still.trim() === ''
  // Names for the folded sections' one-line summaries (v0.174).
  const bricks = useQuery(queries.styleBricksMatching(null, ''))
  const nameOf = (id: string | null | undefined) => {
    if (id == null) return undefined
    const brick = (bricks.data ?? []).find((one) => one.id === id)
    return brick === undefined ? undefined : styleName(brick)
  }
  const said = (...parts: (string | null | undefined)[]) =>
    parts.filter((part): part is string => part != null && part.trim() !== '').join(' · ')

  const framing = frameFraming(frame, work.cover)
  const subject =
    frame.subject ??
    (work.cover.heroes.length > 0 ? 'person' : (work.cover.staging.subject ?? 'object'))
  // The accent and the ground the still is drawn with: each the frame's own
  // once it is changed here, the cover's until then (v0.174, FR-07).
  const ownBricks = frame.bricks ?? null
  const drawnBricks = ownBricks ?? work.cover.bricks
  const accent = frame.accent === undefined ? work.cover.accent : frame.accent
  const background = drawnBricks.background
  const ground = frame.ground ?? work.cover.staging.ground
  const backgroundOwn =
    ownBricks !== null &&
    JSON.stringify(ownBricks.background) !== JSON.stringify(work.cover.bricks.background)
  const groundOwn =
    frame.accent !== undefined ||
    frame.ground !== undefined ||
    frame.disc !== undefined ||
    backgroundOwn
  const groundName =
    background === null
      ? null
      : typeof background === 'string'
        ? nameOf(background)
        : background.name.trim() || background.color

  return (
    <Frame>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2.5">
        <ReleaseMetaStatus work={work} />
        <div className="flex min-h-0 min-w-0 flex-1 gap-2.5">
          <div className="flex min-h-0 w-98 shrink-0 flex-col">
            <Pane label={t('card.tab.frame')} bodyClassName="flex flex-col px-3 pb-1">
              <OneOpenSection group="frame" first={built ? 'frame.framing' : 'frame.still'}>
                <Section
                  id="frame.source"
                  title={t('frame.source.title')}
                  summary={built ? t('frame.source.cover') : t('frame.source.own')}
                >
                  <SegmentedControl
                    aria-label={t('frame.source.title')}
                    value={built ? 'cover' : 'own'}
                    onValueChange={(next) => change({ built: next === 'cover' })}
                  >
                    <Segment value="cover">{t('frame.source.cover')}</Segment>
                    <Segment value="own">{t('frame.source.own')}</Segment>
                  </SegmentedControl>
                  <span className="text-xs text-faint">
                    {built ? t('frame.source.coverHint') : t('frame.source.ownHint')}
                  </span>
                </Section>

                {built ? (
                  <>
                    {/* Three states (v0.174, ADR 0093): the cover's layout, one
                      of its own, or none at all where the cover has one. */}
                    <Section
                      id="frame.framing"
                      title={t('frame.framing.title')}
                      hint={
                        frame.framing === null
                          ? t('frame.framing.asCover')
                          : frame.framing === 'none'
                            ? t('frame.framing.none')
                            : t('frame.framing.own')
                      }
                      summary={said(
                        framing === null
                          ? t('cover.framing.none')
                          : t(layoutKey(framing.layout, subject)),
                        framing === null || subject === 'none'
                          ? null
                          : t(cropKey(framing.crop, subject)),
                      )}
                      actions={
                        frame.framing !== null && (
                          <Button
                            variant="link"
                            className="text-xs"
                            onClick={() => change({ framing: null })}
                          >
                            {t('frame.framing.backToCover')}
                          </Button>
                        )
                      }
                    >
                      <FramingPicker
                        framing={framing}
                        layouts={view.data?.layouts ?? []}
                        lettering={false}
                        subject={subject}
                        onSubject={(subject) =>
                          change(fixFrame(frame, work.cover, { kind: 'subject', subject }))
                        }
                        onClear={() =>
                          change({ framing: work.cover.framing === null ? null : 'none' })
                        }
                        onChange={(framing) => change({ framing })}
                      />
                      {frame.framing === 'none' && (
                        <span className="text-xs text-faint">{t('frame.framing.noneHint')}</span>
                      )}
                    </Section>
                    {/* The frame's own bricks over the cover's (v0.136): off,
                      it is drawn in the cover's; on, it starts from a copy
                      of them and goes its own way. */}
                    <Section
                      id="frame.bricks"
                      title={t('frame.bricks.title')}
                      hint={
                        ownBricks === null ? t('frame.framing.asCover') : t('frame.framing.own')
                      }
                      summary={said(
                        nameOf(drawnBricks.style),
                        ...layerTypes.map((place) =>
                          nameOf(
                            drawnBricks[place.key as Exclude<keyof CoverBricks, 'background'>],
                          ),
                        ),
                      )}
                    >
                      <Switch
                        checked={ownBricks !== null}
                        onCheckedChange={(own) =>
                          change({ bricks: own ? { ...work.cover.bricks } : undefined })
                        }
                      >
                        {t('frame.bricks.own')}
                      </Switch>
                      {ownBricks !== null &&
                        [{ key: 'style', label: t('cover.style.title') }, ...layerTypes].map(
                          (place) => (
                            <div key={place.key} className="flex flex-col gap-1">
                              <BrickPick
                                named
                                label={place.label}
                                form="picture"
                                typeKey={place.key === 'style' ? undefined : place.key}
                                brickId={
                                  ownBricks[
                                    place.key as Exclude<keyof CoverBricks, 'background'>
                                  ] ?? null
                                }
                                houseStyles={[]}
                                onChange={(id) =>
                                  change({ bricks: { ...ownBricks, [place.key]: id } })
                                }
                              />
                            </div>
                          ),
                        )}
                    </Section>
                    {/* Its own accent and ground (v0.174): the data and the
                      backend had them since v0.134; the window offers them. A
                      ground of its own makes the bricks its own: they are
                      kept as one set. */}
                    <Section
                      id="frame.ground"
                      title={t('frame.ground.title')}
                      hint={t('frame.ground.hint')}
                      summary={said(
                        groundName,
                        accent === null
                          ? t('frame.ground.accentNone')
                          : accent.name.trim() || accent.color,
                      )}
                      actions={
                        groundOwn && (
                          <Button
                            variant="link"
                            className="text-xs"
                            onClick={() =>
                              change({
                                accent: undefined,
                                ground: undefined,
                                disc: undefined,
                                ...(ownBricks === null
                                  ? {}
                                  : {
                                      bricks: {
                                        ...ownBricks,
                                        background: work.cover.bricks.background,
                                      },
                                    }),
                              })
                            }
                          >
                            {t('frame.framing.backToCover')}
                          </Button>
                        )
                      }
                    >
                      <span className="caption">
                        {backgroundOwn || frame.ground !== undefined
                          ? t('frame.ground.groundOwn')
                          : t('frame.ground.groundAsCover')}
                      </span>
                      <BackgroundPick
                        background={background}
                        palette={view.data?.palette ?? []}
                        onChange={(next) =>
                          change({ bricks: { ...drawnBricks, background: next } })
                        }
                      />
                      {background !== null && (
                        <GroundPick ground={ground} onChange={(ground) => change({ ground })} />
                      )}
                      <span className="caption">
                        {frame.accent === undefined
                          ? t('frame.ground.accentAsCover')
                          : frame.accent === null
                            ? t('frame.ground.accentNone')
                            : t('frame.ground.accentOwn')}
                      </span>
                      <AccentPick
                        accent={accent}
                        palette={view.data?.palette ?? []}
                        onChange={(accent) => change({ accent })}
                      />
                      {/* A disc is the accent's: with none there is none. */}
                      {accent !== null && (
                        <Switch
                          checked={frame.disc ?? work.cover.staging.disc}
                          onCheckedChange={(disc) => change({ disc })}
                        >
                          {t('cover.accent.disc')}
                        </Switch>
                      )}
                    </Section>
                    <Section
                      id="frame.ownWords"
                      title={t('frame.ownWords')}
                      hint={t('frame.ownWordsHint')}
                      summary={frame.still}
                    >
                      <DraftText
                        label={t('frame.ownWords')}
                        value={frame.still}
                        rows={2}
                        mono
                        onCommit={(still) => change({ still })}
                      />
                    </Section>
                    <Section
                      id="frame.details"
                      title={t('cover.details.title')}
                      hint={t('frame.detailsHint')}
                      summary={t('cover.details.on', {
                        count: (view.data?.details ?? []).filter((detail) => detail.on).length,
                      })}
                    >
                      <DetailSwitches
                        details={view.data?.details ?? []}
                        onToggle={(id, on) =>
                          cover.change((c) => ({ ...c, details: { ...c.details, [id]: on } }))
                        }
                      />
                    </Section>
                  </>
                ) : (
                  <Section
                    id="frame.still"
                    title={t('frame.still')}
                    hint={t('frame.stillHint')}
                    summary={frame.still}
                  >
                    <DraftText
                      label={t('frame.still')}
                      value={frame.still}
                      rows={5}
                      mono
                      onCommit={(still) => change({ still })}
                    />
                  </Section>
                )}

                <Section
                  id="frame.loop"
                  title={t('frame.loop')}
                  hint={t('frame.loopHint')}
                  summary={said(
                    ...(frame.motion_bricks ?? []).map(nameOf),
                    frame.motion,
                    t('frame.seconds', { seconds: frame.seconds }),
                  )}
                >
                  <DraftText
                    label={t('frame.motion')}
                    value={frame.motion}
                    rows={2}
                    mono
                    placeholder={t('frame.motionPlaceholder')}
                    onCommit={(motion) => change({ motion })}
                  />
                  {/* Movements of the dictionary first, the own words after
                    them (v0.136): up to five, read by their contracts. */}
                  <MovementPick
                    chosen={frame.motion_bricks ?? []}
                    stillCamera={frame.still_camera}
                    onChange={(motion_bricks) => change({ motion_bricks })}
                  />
                  <div className="flex flex-wrap items-center gap-2.5">
                    <span className="caption">{t('frame.length')}</span>
                    <SegmentedControl
                      aria-label={t('frame.length')}
                      value={String(frame.seconds)}
                      onValueChange={(next) => change({ seconds: Number(next) })}
                    >
                      {lengthsWith(frame.seconds).map((seconds) => (
                        <Segment key={seconds} value={String(seconds)}>
                          {t('frame.seconds', { seconds })}
                        </Segment>
                      ))}
                    </SegmentedControl>
                  </div>
                  <Checkbox
                    checked={frame.still_camera}
                    onCheckedChange={(still_camera) => change({ still_camera })}
                  >
                    {t('frame.stillCamera')}
                  </Checkbox>
                  <Checkbox
                    checked={frame.seamless}
                    onCheckedChange={(seamless) => change({ seamless })}
                  >
                    {t('frame.seamless')}
                  </Checkbox>
                </Section>

                <Section
                  id="frame.negative"
                  summary={frame.negative}
                  title={built ? t('frame.negativeOwn') : t('frame.negative')}
                  hint={t('frame.negativeHint')}
                >
                  <DraftText
                    label={t('frame.negative')}
                    value={frame.negative}
                    rows={2}
                    mono
                    onCommit={(negative) => change({ negative })}
                  />
                </Section>
              </OneOpenSection>
            </Pane>
          </div>

          <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2">
            <Loaded query={view} skeleton={<SkeletonList rows={3} secondary={false} />} plain fill>
              {(data) => (
                <FrameMade
                  work={work}
                  view={data}
                  onFix={(fix) => change(fixFrame(work.frame, work.cover, fix))}
                />
              )}
            </Loaded>
          </div>
        </div>
      </div>
    </Frame>
  )
}

/**
 * What the frame makes (v0.234), laid out as the cover's: the prompt as one
 * line that stands, and under it, in one scroll, the scheme of a built still
 * and what came back - with the three blocks of the prompt over them when it
 * is asked for.
 */
function FrameMade({
  work,
  view,
  onFix,
}: {
  work: Work
  view: FrameView
  onFix: (fix: ContractFix) => void
}) {
  const { t } = useTranslation()
  const [openPart, setOpenPart] = useOneOpen('frame.made', null)
  const shown = openPart === 'prompt'
  const { still, loop, negative } = view.prompts
  const whole = [still, loop, negative === '' ? '' : `NEGATIVE: ${negative}`]
    .filter((part) => part.trim() !== '')
    .join('\n\n---\n\n')
  return (
    <>
      <PromptBar
        whole={whole}
        // The loop is a message of its own: it goes in with the still.
        apart={[{ label: t('frame.prompt.loop'), text: loop }]}
        shown={shown}
        onShown={(next) => setOpenPart(next ? 'prompt' : null)}
      />
      <Scroll
        label={t('frame.dock')}
        className="min-h-0 min-w-0 flex-1"
        contentClassName="@container flex flex-col gap-2.5 p-0.5"
      >
        <CoverProblems problems={view.problems} onFix={onFix} />
        {shown && <FramePromptBlocks prompts={view.prompts} />}
        <div className={cn('grid items-start gap-2.5', view.from_cover && '@4xl:grid-cols-2')}>
          {view.from_cover && (
            <Panel className="flex flex-col gap-2 p-2.5">
              <div className="flex flex-wrap items-baseline gap-2">
                <b className="text-sm font-semibold">{t('frame.shape', { format: view.format })}</b>
                <span className="text-2xs text-faint">{t('frame.shapeHint')}</span>
              </div>
              <div className="flex h-[clamp(9rem,28vh,17rem)] items-center justify-center rounded-md bg-soft p-2.5">
                {view.scheme === null ? (
                  <p className="max-w-80 text-center text-sm text-faint">{t('frame.noScheme')}</p>
                ) : (
                  <SchemeView scheme={view.scheme} label={t('cover.schemeLabel')} fit />
                )}
              </div>
            </Panel>
          )}
          <FrameResult work={work} />
        </div>
      </Scroll>
    </>
  )
}

/** The three prompts of a frame, each copied on its own. */
function FramePromptBlocks({ prompts }: { prompts: FramePrompts }) {
  const { t } = useTranslation()
  return (
    <Panel role="group" aria-label={t('frame.prompts')} className="flex min-w-0 flex-col gap-3 p-3">
      {PROMPTS.map((part) => {
        const name = t(`frame.prompt.${part}`)
        const text = prompts[part]
        const empty = text.trim() === ''
        return (
          // `group`: the copy button shows while the pointer is over the
          // block it copies, and whenever the keyboard is on it.
          <section key={part} aria-label={name} className="group flex min-w-0 flex-col gap-1.5">
            <header className="flex min-h-5 items-center gap-2">
              <span className="caption">{name}</span>
              <span className="font-mono text-2xs text-faint">{part}</span>
              <CopyButton
                value={text}
                label={t('frame.copy', { part: name })}
                copiedLabel={t('frame.copied')}
                title={t('frame.copy', { part: name })}
                disabled={empty}
                className="ml-auto"
                onCopy={onCopyFailure(t)}
              />
            </header>
            {empty ? (
              <p className="text-xs text-faint">{t('frame.nothing')}</p>
            ) : (
              <pre className="selectable rounded-md border border-line bg-soft px-2.5 py-2 font-mono text-xs leading-relaxed break-words whitespace-pre-wrap text-dim">
                {text}
              </pre>
            )}
          </section>
        )
      })}
    </Panel>
  )
}

/** The lengths offered, with the stored one among them when it is another
 *  number: a loop written as five seconds elsewhere is shown as five, not as
 *  no choice at all. */
function lengthsWith(seconds: number): number[] {
  return LENGTHS.includes(seconds) ? LENGTHS : [...LENGTHS, seconds].sort((a, b) => a - b)
}
