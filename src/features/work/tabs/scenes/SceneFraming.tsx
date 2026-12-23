import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { AlertTriangle } from 'lucide-react'
import type { CoverBricks, CoverSubject, Scene, ScenePatch, SceneStaging } from '@/lib/api/types'
import { problemWords } from '@/lib/coverPlace'
import { LAYERS } from '@/lib/layers'
import { queries } from '@/lib/query/queries'
import { onCopyFailure } from '@/lib/copyFailure'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { CopyButton } from '@/components/ui/copy-button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Switch } from '@/components/ui/switch'
import { BrickPick } from '@/features/cover/BrickPick'
import { FramingPicker } from '@/features/cover/FramingPicker'
import { SchemeView } from '@/features/cover/SchemeView'
import { Section } from '@/features/cover/Section'
import { GroundPick } from '@/features/cover/Staging'
import { BackgroundPick } from '@/features/work/tabs/cover/BackgroundPick'
import { MovementPick } from '@/features/work/tabs/frame/MovementPick'

interface Props {
  scene: Scene
  onPatch: (changes: ScenePatch) => void
}

/** A scene's bricks before it has any of its own: every place empty. */
const NO_BRICKS: CoverBricks = { style: null, typography: null, dressing: null, background: null }

/** What a scene's shot can be of, the first as its cast says. */
const SUBJECTS = ['cast', 'person', 'object', 'none'] as const

/**
 * A scene's built frame (v0.88): the cover constructor's frame without the
 * words - where the subject stands, how big, how much of it shows - and the
 * still written around the scene's picture block in the clip's style.
 *
 * Until a layout is picked the scene's blocks are copied as written, as they
 * always were; with one, the built still is what goes to the generator.
 *
 * Since v0.174 (FR-07 7.2) the scene stages its shot in the window, as only
 * an agent could before: what it is of - as its cast says, or a person, a
 * thing, nobody; its own disc and ground; its own bricks over the clip's
 * style; and its movements, which make the shot's loop.
 */
export function SceneFraming({ scene, onPatch }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const view = useQuery(queries.sceneFrameView(scene.id))
  const data = view.data
  const staging = scene.staging
  const stage = (patch: Partial<SceneStaging>) => onPatch({ staging: { ...staging, ...patch } })
  const subject: CoverSubject | undefined = data?.subject
  const bricks = scene.bricks ?? null
  const setBrick = (place: string, value: unknown) =>
    onPatch({ bricks: { ...(bricks ?? NO_BRICKS), [place]: value } })
  const layerTypes = LAYERS.flatMap((key) => {
    const type = styleTypesOf(config).find((one) => one.key === key)
    return type === undefined || (type.retired !== undefined && type.retired !== null)
      ? []
      : [{ key: type.key, label: sayLabel(type.label) }]
  })

  return (
    <section
      aria-label={t('scenes.framing.title')}
      className="@container flex flex-col gap-2.5 rounded-md border border-line bg-raise p-3"
    >
      <header className="flex flex-wrap items-center gap-2">
        <b className="text-sm font-semibold">{t('scenes.framing.title')}</b>
        <span className="text-2xs text-faint">{t('scenes.framing.hint')}</span>
        {scene.framing !== null && (
          <Button
            variant="link"
            className="ml-auto text-xs"
            onClick={() => onPatch({ framing: null })}
          >
            {t('scenes.framing.clear')}
          </Button>
        )}
      </header>
      {data?.block === null && (
        <p className="text-xs text-faint">{t('scenes.framing.noPictureBlock')}</p>
      )}
      <div className="grid gap-3 @min-[30rem]:grid-cols-[minmax(0,22rem)_minmax(0,1fr)]">
        <div className="flex min-w-0 flex-col gap-2.5">
          {/* What the shot is of, before the frame that places it: the
              frame's words follow it. */}
          <div className="flex flex-col gap-1">
            <span className="caption">{t('scenes.staging.subject')}</span>
            <SegmentedControl
              aria-label={t('scenes.staging.subject')}
              value={staging.subject ?? 'cast'}
              onValueChange={(next) =>
                stage({ subject: next === 'cast' ? null : (next as CoverSubject) })
              }
              className="h-auto flex-wrap"
            >
              {SUBJECTS.map((one) => (
                <Segment key={one} value={one} className="px-2 text-xs">
                  {one === 'cast'
                    ? t('scenes.staging.byCast', {
                        subject: t(`cover.subject.${data?.cast_subject ?? 'object'}`),
                      })
                    : t(`cover.subject.${one}`)}
                </Segment>
              ))}
            </SegmentedControl>
            <span className="text-2xs text-faint">{t('scenes.staging.subjectHint')}</span>
          </div>
          <FramingPicker
            framing={scene.framing}
            layouts={data?.layouts ?? []}
            lettering={false}
            subject={subject}
            onSubject={(next) => stage({ subject: next })}
            onChange={(framing) => onPatch({ framing })}
          />
          {data?.cover_accent === true && (
            <div className="flex flex-wrap items-center gap-2">
              <Switch
                checked={staging.disc ?? data.cover_disc}
                onCheckedChange={(disc) => stage({ disc })}
              >
                {t('cover.accent.disc')}
              </Switch>
              {staging.disc !== null && (
                <Button variant="link" className="text-xs" onClick={() => stage({ disc: null })}>
                  {t('scenes.staging.asCover')}
                </Button>
              )}
            </div>
          )}
        </div>
        {data !== undefined && data.scheme !== null && data.still !== null && (
          <div className="group flex min-w-0 flex-col gap-2">
            <div className="flex h-36 items-center justify-center rounded-md bg-soft p-2">
              <SchemeView scheme={data.scheme} label={t('cover.schemeLabel')} fit />
            </div>
            {data.problems.map((problem, index) => (
              <p key={index} className="flex items-start gap-1.5 text-xs text-warn">
                <AlertTriangle aria-hidden className="mt-0.5 size-3.5 shrink-0" />
                {problemWords(problem, styleTypesOf(config), t)}
              </p>
            ))}
            <Prompt
              label={t('scenes.framing.still')}
              copy={t('scenes.framing.copy')}
              text={data.still}
            />
            {data.loop !== null && (
              <Prompt
                label={t('scenes.framing.loop')}
                copy={t('scenes.framing.copyLoop')}
                text={data.loop}
              />
            )}
          </div>
        )}
      </div>

      {/* Its own bricks over the clip's style, and its own ground (v0.174):
          a place left empty is the clip's. */}
      <Section
        id="scene.bricks"
        title={t('scenes.staging.bricks')}
        hint={t('scenes.staging.bricksHint')}
        summary={bricks === null ? t('scenes.staging.clipsBricksShort') : t('frame.framing.own')}
        actions={
          bricks !== null && (
            <Button
              variant="link"
              className="text-xs"
              onClick={() => onPatch({ bricks: null, staging: { ...staging, ground: null } })}
            >
              {t('scenes.staging.clipsBricks')}
            </Button>
          )
        }
      >
        <div className="grid gap-2.5 sm:grid-cols-2">
          {[{ key: 'style', label: t('cover.style.title') }, ...layerTypes].map((place) => (
            <div key={place.key} className="flex min-w-0 flex-col gap-1">
              <span className="caption">{place.label}</span>
              <BrickPick
                label={place.label}
                form="picture"
                typeKey={place.key === 'style' ? undefined : place.key}
                brickId={bricks?.[place.key as Exclude<keyof CoverBricks, 'background'>] ?? null}
                houseStyles={[]}
                onChange={(id) => setBrick(place.key, id)}
              />
            </div>
          ))}
        </div>
        <span className="caption">{t('cover.ground.title')}</span>
        <BackgroundPick
          background={bricks?.background ?? null}
          palette={data?.palette ?? []}
          onChange={(background) => setBrick('background', background)}
        />
        {bricks?.background != null && (
          <GroundPick
            ground={staging.ground ?? 'palette'}
            onChange={(ground) => stage({ ground })}
          />
        )}
      </Section>

      {/* The shot's movements, in their order: they make its loop, as long
          as the shot (v0.134; in the window since v0.174). */}
      <div className="flex flex-col gap-1">
        <span className="caption">{t('scenes.staging.movements')}</span>
        <MovementPick
          chosen={scene.motion_bricks ?? []}
          stillCamera={false}
          onChange={(motion_bricks) => onPatch({ motion_bricks })}
        />
      </div>
    </section>
  )
}

/** A built prompt with its copy button, shown while the pointer is on it. */
function Prompt({ label, copy, text }: { label: string; copy: string; text: string }) {
  const { t } = useTranslation()
  return (
    <>
      <header className="flex items-center gap-2">
        <span className="caption">{label}</span>
        <CopyButton
          value={text}
          label={copy}
          copiedLabel={t('cover.copied')}
          title={copy}
          className="ml-auto"
          onCopy={onCopyFailure(t)}
        />
      </header>
      <pre className="selectable rounded-md border border-line bg-soft px-2.5 py-2 font-mono text-xs leading-relaxed break-words whitespace-pre-wrap text-dim">
        {text}
      </pre>
    </>
  )
}
