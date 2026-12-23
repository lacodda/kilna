import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { closePlayer, playTrack, readPlaying, seekTo, whenEnded } from '@/lib/player'
import { openQueue, readQueue, stepQueue, useQueue } from '@/lib/queue'
import { say } from '@/lib/toast'
import { playableOf } from '@/features/listen/playable'

/**
 * What makes the queue play (v1.34): finds the sound of the work whose turn it
 * is and hands it to the player, and goes on when a sound of the queue ends.
 * A sound started on its own ends in silence: it was a listen to that one
 * thing, and the queue waits where it was left.
 */
export function QueueRunner({ space }: { space: string | undefined }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const { turn } = useQueue()
  // The turn already answered: the queue is not started by being drawn.
  const answered = useRef(turn)
  // How many in a row had nothing to play: a queue of them would go round.
  const passed = useRef(0)

  useEffect(() => {
    if (space !== undefined) openQueue(space)
  }, [space])

  useEffect(
    () =>
      whenEnded((track) => {
        if (track.turn === undefined) return
        if (readQueue().repeat === 'one') {
          seekTo(0)
          playTrack(track)
          return
        }
        stepQueue(1)
      }),
    [],
  )

  useEffect(() => {
    if (answered.current === turn) return
    answered.current = turn
    const { items, at } = readQueue()
    const one = items.find((item) => item.key === at)
    if (one === undefined) return
    // Another turn asked for while this one was being found is the one meant.
    const late = () => readQueue().turn !== turn
    const pass = () => {
      passed.current += 1
      if (passed.current >= readQueue().items.length || !stepQueue(1)) {
        passed.current = 0
        if (readPlaying().track?.turn !== undefined) closePlayer()
      }
    }
    playableOf(client, one).then(
      (sound) => {
        if (late()) return
        if (sound === undefined) {
          say.warn(t('listen.silent', { title: one.title }))
          pass()
          return
        }
        passed.current = 0
        const about = { workId: one.workId, title: one.title, to: `/works/${one.workId}` }
        playTrack({ ...sound, about, turn: one.key }, 0)
      },
      (cause: unknown) => {
        if (late()) return
        say.failedTo(t('listen.failed'), cause)
        pass()
      },
    )
  }, [turn, client, t])

  return null
}
