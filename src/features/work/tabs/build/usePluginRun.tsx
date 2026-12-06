import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Square } from 'lucide-react'
import { cancelPlugin, onPluginProgress } from '@/lib/api/plugins'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'

/** A run going on: its id, how far along it is, what the plugin says it does. */
export type Running = { run: string; share: number | null; message: string | null }

/**
 * A plugin's run followed from the window: its progress as the plugin writes
 * it, and a stop. The Build tab and the Tools screen render with it alike
 * (v0.176) - the run is the plugin's, the following of it is the window's.
 */
export function usePluginRun() {
  const [running, setRunning] = useState<Running | null>(null)
  const stopped = useRef(false)

  useEffect(() => {
    let stop: (() => void) | undefined
    let gone = false
    void onPluginProgress((step) => {
      setRunning((now) =>
        now?.run === step.run
          ? { ...now, share: step.progress ?? now.share, message: step.message ?? now.message }
          : now,
      )
    }).then((unlisten) => {
      if (gone) unlisten()
      else stop = unlisten
    })
    return () => {
      gone = true
      stop?.()
    }
  }, [])

  /** Start a run, named here so its progress and its stop find it. */
  const follow = async <T,>(start: (run: string) => Promise<T>): Promise<T> => {
    const run = crypto.randomUUID()
    stopped.current = false
    setRunning({ run, share: null, message: null })
    try {
      return await start(run)
    } finally {
      setRunning(null)
    }
  }

  const stop = () => {
    if (running === null) return
    stopped.current = true
    cancelPlugin(running.run).catch((cause: unknown) => say.failed(cause))
  }

  /** What a failed run is said as: stopped by hand, or the plugin's reason. */
  const failed = (cause: unknown, stoppedWord: string) => {
    if (stopped.current) say.info(stoppedWord)
    else say.failed(cause)
  }

  return { running, follow, stop, failed }
}

/** A run's bar: how far along, what the plugin says it does, and Stop. */
export function RunBar({
  running,
  label,
  onStop,
}: {
  running: Running
  label: string
  onStop: () => void
}) {
  const { t } = useTranslation()
  return (
    <>
      <Progress
        size="sm"
        className="min-w-40 flex-1"
        label={label}
        value={running.share === null ? null : running.share * 100}
      />
      {running.message !== null && (
        <span className="max-w-64 truncate text-xs text-dim">{running.message}</span>
      )}
      <Button size="sm" variant="ghost" onClick={onStop}>
        <Square aria-hidden />
        {t('plugins.stop')}
      </Button>
    </>
  )
}

/** The gain a measure says brings the track to the loudness set, read off
 *  the fields the plugin returned - `audio_loudness.gain_to_target`. */
export function gainToTarget(meta: Readonly<Record<string, unknown>>): number | null {
  const loudness = meta.audio_loudness
  if (loudness === null || typeof loudness !== 'object' || Array.isArray(loudness)) return null
  const gain = (loudness as Record<string, unknown>).gain_to_target
  return typeof gain === 'number' && Number.isFinite(gain) ? gain : null
}
