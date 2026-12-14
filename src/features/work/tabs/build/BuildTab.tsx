import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Clapperboard } from 'lucide-react'
import type { PluginReply, Work } from '@/lib/api/types'
import { runPlugin } from '@/lib/api/plugins'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { Frame } from '@/components/ui/frame'
import { useWorkEdit } from '@/features/work/tabs/overview/useWorkEdit'
import {
  defaultsOf,
  GAIN_RANGE,
  storedOf,
  timelineOf,
  TIMELINE_KEY,
  type Timeline,
} from '@/features/work/tabs/build/timeline'
import { useRenderer } from '@/features/work/tabs/build/useBuild'
import { gainToTarget, RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'
import { VideoEditor } from '@/features/work/tabs/build/VideoEditor'
import { PluginOff } from '@/components/PluginOff'

/** How long after the last change a timeline is written: one entry of the
 *  history for a drag or a number typed, not one a step. */
const SETTLE_MS = 700

/**
 * The Build tab (v0.149, FR-15): a work's simple video as two tracks - the
 * picture, V1, and the sound, A1 - laid out by the editor, and the render
 * itself by the simple-video plugin, with its progress and a way to stop it.
 *
 * What is set is the work's `simple_video`, the shape the plugin renders by:
 * the preview and the file the plugin makes follow one plan. It is written as
 * an ordinary edit of the work's fields, so undo takes it back.
 */
export function BuildTab({ work }: { work: Work }) {
  const { t } = useTranslation()
  const renderer = useRenderer()
  const sources = useQuery(queries.buildSources(work.id))
  const { setField } = useWorkEdit(work)
  const defaults = defaultsOf(renderer?.settings ?? {})

  // The timeline as kept, and the one being set: a change waits a moment
  // before it is written, and an undo or another window's edit is taken in
  // while nothing is waiting.
  const kept = timelineOf(work.meta)
  const keptKey = JSON.stringify(storedOf(kept))
  const [line, setLine] = useState<Timeline>(kept)
  const [seen, setSeen] = useState(keptKey)
  const [pending, setPending] = useState(false)
  if (keptKey !== seen) {
    setSeen(keptKey)
    if (!pending) setLine(kept)
  }
  const change = (patch: Timeline) => {
    setLine((now) => ({ ...now, ...patch }))
    setPending(true)
  }
  useEffect(() => {
    if (!pending) return
    const timer = setTimeout(() => {
      setField(TIMELINE_KEY, storedOf(line))
      setPending(false)
    }, SETTLE_MS)
    return () => clearTimeout(timer)
  }, [line, pending, setField])

  const { running, follow, stop, failed } = usePluginRun()
  const run = useAppMutation({
    mutationFn: async (command: 'render' | 'analyze_audio') => {
      if (renderer === undefined) throw new Error(t('build.noRenderer'))
      return follow((id) => runPlugin(renderer.executable, command, 'work', work.id, id))
    },
    refresh: [...refresh.work, ...refresh.finishedFile(work.id)],
    onError: (cause) => failed(cause, t('plugins.stopped')),
    onSuccess: (reply: PluginReply, command) => {
      if (reply.message !== null && reply.message.trim() !== '') say.info(reply.message)
      if (command !== 'analyze_audio') return
      // The measure is kept in the work's fields, and handed back: its gain
      // to the target is the gain that brings the track there.
      const gain = gainToTarget(reply.meta)
      if (gain !== null) {
        change({ gain_db: Math.min(GAIN_RANGE.max, Math.max(GAIN_RANGE.min, gain)) })
      }
    },
  })

  if (renderer === undefined) {
    return (
      <Frame>
        <PluginOff said={t('build.noRenderer')} />
      </Frame>
    )
  }

  const picture = sources.data?.picture ?? null
  const track = sources.data?.track ?? null

  return (
    <Frame>
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto">
        <VideoEditor
          sources={{
            picture,
            looped: sources.data?.looped ?? false,
            track,
            trackName: sources.data?.track_name ?? null,
          }}
          line={line}
          defaults={defaults}
          onChange={change}
          noPicture={t('build.noPicture')}
          noTrack={t('build.noTrack')}
          busy={run.isPending}
          onMeasure={() => run.mutate('analyze_audio')}
        />

        <div className="flex flex-wrap items-center gap-2">
          {running !== null ? (
            <RunBar running={running} label={t('build.rendering')} onStop={stop} />
          ) : (
            <Button
              variant="primary"
              disabled={run.isPending || picture === null || track === null}
              onClick={() => {
                // What is waiting to be written goes with the render.
                if (pending) {
                  setField(TIMELINE_KEY, storedOf(line))
                  setPending(false)
                }
                run.mutate('render')
              }}
            >
              <Clapperboard aria-hidden />
              {t('build.render')}
            </Button>
          )}
          {pending && <span className="text-xs text-faint">{t('save.saving')}</span>}
        </div>
      </div>
    </Frame>
  )
}
