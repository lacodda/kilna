import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { open, save } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { Clapperboard, FolderOpen } from 'lucide-react'
import type { Destination, Endings, FileSubject, PluginReply } from '@/lib/api/types'
import { runPluginOnFiles } from '@/lib/api/plugins'
import { nameOf } from '@/lib/media'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { PickWorkDialog } from '@/components/PickWorkDialog'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import {
  defaultsOf,
  GAIN_RANGE,
  storedOf,
  type Timeline,
} from '@/features/work/tabs/build/timeline'
import { useRendererState } from '@/features/work/tabs/build/useBuild'
import { gainToTarget, RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'
import { VideoEditor } from '@/features/work/tabs/build/VideoEditor'
import { asVideo, partOf, sortDropped, stemOf } from '@/features/tools/files'
import { PluginOff } from '@/components/PluginOff'

/** Where the video goes, as chosen on the screen. */
type Mode = 'work' | 'file'

interface Draft {
  picture: string | null
  track: string | null
  line: Timeline
  mode: Mode
  work: { id: string; title: string } | null
  file: string | null
}

const EMPTY: Draft = { picture: null, track: null, line: {}, mode: 'file', work: null, file: null }

/** What was set here, kept while the window is open: a look at another
 *  screen does not throw the picture, the track and the timeline away. It
 *  is kept nowhere else - a simple video from files is a one-off. */
let session: Draft = EMPTY

/**
 * A simple video from files on disk (v0.176, FR-15): a picture or a loop and
 * a track that need belong to no work, the same two tracks the Build tab
 * edits, and a render into a work - the video becomes one of its files - or
 * into any file. The simple-video plugin renders it as it renders a work's.
 */
export function SimpleVideoTool() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const client = useQueryClient()
  const config = useProfile().config
  const { renderer, known } = useRendererState()
  const endings = useQuery(queries.buildEndings()).data
  const [draft, setDraft] = useState<Draft>(session)
  const [picking, setPicking] = useState(false)
  const zone = useRef<HTMLDivElement>(null)

  useEffect(() => {
    session = draft
  }, [draft])

  const set = (patch: Partial<Draft>) => setDraft((now) => ({ ...now, ...patch }))
  const change = (patch: Timeline) =>
    setDraft((now) => ({ ...now, line: { ...now.line, ...patch } }))

  const take = (paths: readonly string[]) => {
    if (endings === undefined) return
    const sorted = sortDropped(paths, endings)
    setDraft((now) => ({
      ...now,
      picture: sorted.picture ?? now.picture,
      track: sorted.track ?? now.track,
    }))
    if (sorted.rest.length > 0) {
      say.warn(t('tools.simpleVideo.notTaken', { names: sorted.rest.join(', ') }))
    }
  }
  const over = useDesktopDrop(zone, take, { enabled: endings !== undefined })

  const into: Destination | null =
    draft.mode === 'work'
      ? draft.work === null
        ? null
        : { kind: 'work', id: draft.work.id }
      : draft.file === null
        ? null
        : { kind: 'file', path: draft.file }

  const { running, follow, stop, failed } = usePluginRun()
  const run = useAppMutation({
    mutationFn: async (command: 'render' | 'analyze_audio') => {
      if (renderer === undefined) throw new Error(t('build.noRenderer'))
      const files: FileSubject = {
        picture: draft.picture,
        track: draft.track,
        meta: { simple_video: storedOf(draft.line) },
        // A measure makes nothing, and puts nothing anywhere.
        into: command === 'render' ? into : null,
      }
      return follow((id) => runPluginOnFiles(renderer.executable, command, files, id))
    },
    refresh: refresh.work,
    onError: (cause) => failed(cause, t('plugins.stopped')),
    onSuccess: (reply: PluginReply, command) => {
      const said = reply.message?.trim() ?? ''
      if (command === 'analyze_audio') {
        if (said !== '') say.info(said)
        const gain = gainToTarget(reply.meta)
        if (gain !== null) {
          change({ gain_db: Math.min(GAIN_RANGE.max, Math.max(GAIN_RANGE.min, gain)) })
        }
        return
      }
      const message = said === '' ? t('tools.simpleVideo.rendered') : said
      if (into?.kind === 'work') {
        for (const key of refresh.finishedFile(into.id)) {
          void client.invalidateQueries({ queryKey: key })
        }
        say.withAction(message, t('tools.simpleVideo.openWork'), () => {
          void navigate(`/works/${into.id}/files`)
        })
        return
      }
      const made = reply.files[0] ?? (into?.kind === 'file' ? into.path : null)
      if (made === null) say.info(message)
      else
        say.withAction(message, t('tools.simpleVideo.showFile'), () => {
          revealItemInDir(made).catch((cause: unknown) => say.failed(cause))
        })
    },
  })

  if (!known) return null
  if (renderer === undefined) return <PluginOff said={t('build.noRenderer')} />

  const choosePicture = async (list: Endings) => {
    const chosen = await open({
      multiple: false,
      title: t('tools.simpleVideo.choosePicture'),
      filters: [
        { name: t('tools.simpleVideo.pictures'), extensions: [...list.stills, ...list.loops] },
      ],
    })
    if (typeof chosen === 'string') set({ picture: chosen })
  }
  const chooseTrack = async (list: Endings) => {
    const chosen = await open({
      multiple: false,
      title: t('tools.simpleVideo.chooseTrack'),
      filters: [{ name: t('tools.simpleVideo.tracks'), extensions: [...list.tracks] }],
    })
    if (typeof chosen === 'string') set({ track: chosen })
  }
  const chooseFile = async () => {
    const chosen = await save({
      title: t('tools.simpleVideo.chooseFile'),
      defaultPath: `${draft.track === null ? 'video' : stemOf(draft.track)}.mp4`,
      filters: [{ name: t('tools.simpleVideo.video'), extensions: ['mp4'] }],
    })
    if (chosen !== null) set({ file: asVideo(chosen) })
  }

  // Only a work that goes out itself takes a simple video - the kinds the
  // Build tab stands on - and never a short, which is cut from its clip.
  const kinds = config.work_kinds
    .filter((kind) => (kind.release_kinds ?? []).length > 0 && kind.excerpt !== true)
    .map((kind) => kind.key)

  const choose = (label: string, onPress: () => void) => (
    <Button size="sm" variant="ghost" onClick={onPress}>
      <FolderOpen aria-hidden />
      {label}
    </Button>
  )

  return (
    <div
      ref={zone}
      className={cn(
        'flex flex-col gap-3 rounded-lg',
        over && 'bg-accent-soft outline-2 -outline-offset-2 outline-accent outline-dashed',
      )}
    >
      <p className="max-w-prose text-sm text-dim">{t('tools.simpleVideo.intro')}</p>

      <VideoEditor
        sources={{
          picture: draft.picture,
          looped:
            draft.picture !== null &&
            endings !== undefined &&
            partOf(draft.picture, endings) === 'loop',
          pictureName: draft.picture === null ? null : nameOf(draft.picture),
          track: draft.track,
          trackName: draft.track === null ? null : nameOf(draft.track),
        }}
        line={draft.line}
        defaults={defaultsOf(renderer.settings)}
        onChange={change}
        noPicture={t('tools.simpleVideo.noPicture')}
        noTrack={t('tools.simpleVideo.noTrack')}
        pictureAction={
          endings !== undefined &&
          choose(t('tools.simpleVideo.choosePicture'), () => void choosePicture(endings))
        }
        trackAction={
          endings !== undefined &&
          choose(t('tools.simpleVideo.chooseTrack'), () => void chooseTrack(endings))
        }
        busy={run.isPending}
        onMeasure={() => run.mutate('analyze_audio')}
      />

      <section
        aria-label={t('tools.simpleVideo.into')}
        className="flex flex-wrap items-center gap-2 rounded-lg border border-line p-3"
      >
        <b className="text-sm font-semibold">{t('tools.simpleVideo.into')}</b>
        <SegmentedControl
          aria-label={t('tools.simpleVideo.into')}
          value={draft.mode}
          onValueChange={(next) => set({ mode: next as Mode })}
        >
          <Segment value="file">{t('tools.simpleVideo.intoFile')}</Segment>
          <Segment value="work">{t('tools.simpleVideo.intoWork')}</Segment>
        </SegmentedControl>
        {draft.mode === 'work' ? (
          <Button size="sm" variant="ghost" onClick={() => setPicking(true)}>
            {draft.work === null ? t('tools.simpleVideo.chooseWork') : draft.work.title}
          </Button>
        ) : (
          <Button size="sm" variant="ghost" onClick={() => void chooseFile()}>
            <FolderOpen aria-hidden />
            {draft.file === null ? t('tools.simpleVideo.chooseFile') : nameOf(draft.file)}
          </Button>
        )}
        {draft.mode === 'file' && draft.file !== null && (
          <span className="min-w-0 truncate font-mono text-xs text-faint" title={draft.file}>
            {draft.file}
          </span>
        )}
      </section>

      <div className="flex flex-wrap items-center gap-2">
        {running !== null ? (
          <RunBar running={running} label={t('build.rendering')} onStop={stop} />
        ) : (
          <Button
            variant="primary"
            disabled={
              run.isPending || draft.picture === null || draft.track === null || into === null
            }
            onClick={() => run.mutate('render')}
          >
            <Clapperboard aria-hidden />
            {t('build.render')}
          </Button>
        )}
        {running === null && into === null && (
          <span className="text-xs text-faint">{t('tools.simpleVideo.needsInto')}</span>
        )}
      </div>

      <PickWorkDialog
        open={picking}
        onOpenChange={setPicking}
        title={t('tools.simpleVideo.chooseWork')}
        kinds={kinds}
        onPick={(work) => set({ work: { id: work.work_id, title: work.title } })}
      />
    </div>
  )
}
