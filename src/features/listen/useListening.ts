import { useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { ListEnd, ListStart } from 'lucide-react'
import { readPlaying } from '@/lib/player'
import { enqueue, startAt, type Queued } from '@/lib/queue'
import { say } from '@/lib/toast'
import type { RowAction } from '@/components/RowMenu'
import { playableOf } from '@/features/listen/playable'

/**
 * Putting works in the player's queue, from wherever they stand (v1.34). A
 * work with nothing to play is not put there, and is said: a queue that falls
 * silent in an hour explains nothing.
 *
 * "Play next" with nothing in the player plays at once: next after silence is
 * now.
 */
export function useListening() {
  const { t } = useTranslation()
  const client = useQueryClient()

  return useMemo(() => {
    const put = async (works: readonly Queued[], where: 'next' | 'end') => {
      const heard: Queued[] = []
      const silent: Queued[] = []
      try {
        for (const one of works) {
          ;((await playableOf(client, one)) === undefined ? silent : heard).push(one)
        }
      } catch (cause) {
        say.failedTo(t('listen.failed'), cause)
        return
      }
      const [first] = heard
      if (first !== undefined) {
        const key = enqueue(heard, where)
        if (where === 'next' && readPlaying().track === null && key !== null) startAt(key)
        else {
          say.ok(
            heard.length === 1
              ? t(where === 'next' ? 'listen.putNext' : 'listen.putLast', { title: first.title })
              : t('listen.putMany', { count: heard.length }),
          )
        }
      }
      const [none] = silent
      if (none !== undefined) {
        say.warn(
          silent.length === 1
            ? t('listen.silent', { title: none.title })
            : t('listen.silentMany', { count: silent.length }),
        )
      }
    }
    return {
      put,
      /** The two entries of a menu. */
      actions: (one: Queued): RowAction[] => [
        {
          key: 'listenNext',
          icon: ListStart,
          label: t('listen.next'),
          onSelect: () => void put([one], 'next'),
        },
        {
          key: 'listenLater',
          icon: ListEnd,
          label: t('listen.later'),
          onSelect: () => void put([one], 'end'),
        },
      ],
    }
  }, [client, t])
}
