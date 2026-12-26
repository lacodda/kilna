import { createContext, useCallback, useContext, useEffect, useRef, type ReactNode } from 'react'
import { listen } from '@tauri-apps/api/event'
import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import type {
  Activity,
  Batch,
  CloudStatus,
  Run,
  RunEmission,
  TaskQueue,
  Transfer,
} from '@/lib/api/types'
import { CLOUD_CHANGED, CLOUD_PICTURED, CLOUD_PROGRESS, type CloudProgress } from '@/lib/api/cloud'
import { PICTURES_CHANGED } from '@/lib/api/pictures'
import { COPIES_CHANGED } from '@/lib/api/upkeep'
import { MEDIA_MOVED } from '@/lib/api/assets'
import { NOTICES_CHANGED } from '@/lib/api/notices'
import { TELEGRAM_CHANGED } from '@/lib/api/telegram'
import { keys } from '@/lib/query/keys'
import { withEvent } from '@/lib/runs'
import { movesTaskList } from '@/lib/tasks'

type Listener = (emission: RunEmission) => void

const RunEvents = createContext<((listener: Listener) => () => void) | null>(null)

/**
 * What the cache learns from one event of a run, wherever the window is.
 *
 * Every event lands on its run in the chat's list, so a run reads the same
 * whether its events arrived live or were replayed from storage. A run
 * starting or ending moves the lists of what is running, queued and waiting;
 * a run ending wrote an answer, so the chat's transcript and the chat lists'
 * captions and prices moved with it.
 */
function settle(client: QueryClient, emission: RunEmission) {
  client.setQueryData<Run[]>(keys.runs(emission.chat_id), (previous) =>
    previous?.map((run) => (run.id === emission.run_id ? withEvent(run, emission.event) : run)),
  )
  if (movesTaskList(emission)) {
    for (const key of [keys.activeRuns, keys.activeTasks, keys.taskQueue, keys.waitingChats]) {
      void client.invalidateQueries({ queryKey: key })
    }
  }
  if (emission.event.kind === 'finished' || emission.event.kind === 'failed') {
    void client.invalidateQueries({ queryKey: keys.transcript(emission.chat_id) })
    void client.invalidateQueries({ queryKey: keys.allChats })
    // A run that ended was priced, finished or failed (v0.107).
    void client.invalidateQueries({ queryKey: keys.spend })
  }
}

/**
 * The one ear on the assistant's runs.
 *
 * The backend says what a run is doing on `assistant:run`, what the queue
 * holds on `assistant:queue`, how busy the whole application is on
 * `app:activity`, and the batches going on `app:batches` (v0.178). Until
 * v0.77 seven components listened for
 * themselves, each refreshing its own corner of the cache - the same event
 * handled seven ways, and a screen that forgot to listen showed a stale list.
 * Now the cache is kept here, once, for every screen; a component that must
 * *do* something when a run ends - say so, open an answer - asks
 * `useRunEvent` instead of listening.
 */
export function RunEventsBridge({ children }: { children: ReactNode }) {
  const client = useQueryClient()
  const listeners = useRef(new Set<Listener>())

  useEffect(() => {
    const runs = listen<RunEmission>('assistant:run', ({ payload }) => {
      settle(client, payload)
      for (const listener of listeners.current) listener(payload)
    })
    const queue = listen<TaskQueue>('assistant:queue', ({ payload }) => {
      client.setQueryData(keys.taskQueue, payload)
    })
    // How busy the application is, every time it changes (v0.107): before a
    // run's end is heard, since the registry lets the run go first.
    const busy = listen<Activity>('app:activity', ({ payload }) => {
      client.setQueryData(keys.activity, payload)
    })
    // Every batch going, whole, whenever one begins, moves or ends (v0.178).
    const batches = listen<Batch[]>('app:batches', ({ payload }) => {
      client.setQueryData(keys.batches, payload)
    })
    // A text scored by itself had its score kept (FR-01): nobody pressed
    // anything, so nothing else tells the screens to read the scores again.
    const scored = listen<string>('assistant:scored-alone', () => {
      for (const key of [keys.scores, keys.catalogue, keys.works]) {
        void client.invalidateQueries({ queryKey: key })
      }
    })
    // A file went to the space's cloud or came back (v0.193): the queue
    // moved, and the work it is of lost a file from its folder or gained
    // one. Which work is not said, and a transfer ends a few times a
    // minute at most: every work's files are read again.
    const cloud = listen(CLOUD_CHANGED, () => {
      void client.invalidateQueries({ queryKey: keys.cloudTransfers })
      void client.invalidateQueries({ queryKey: ['assets'] })
    })
    // A picture was written as WebP, or its original brought back or let
    // go (v0.260): the switch's progress, the trash, and the files of the
    // work it is of - which work is not said; a picture settles every few
    // seconds at most.
    const pictures = listen(PICTURES_CHANGED, () => {
      void client.invalidateQueries({ queryKey: keys.webp, exact: true })
      void client.invalidateQueries({ queryKey: keys.heldOriginals })
      void client.invalidateQueries({ queryKey: ['assets'] })
    })
    // The cloud gave the picture of a file only it holds (v0.221): a work's
    // tiles are read again, and nothing else - the pictures of an archive
    // come one every second or two for an hour.
    const pictured = listen(CLOUD_PICTURED, () => {
      void client.invalidateQueries({
        predicate: ({ queryKey }) =>
          queryKey[0] === 'assets' && queryKey[1] === 'folder' && queryKey[3] === 'cloud',
      })
    })
    // A copy of the space went to its cloud, or moved, or left the disk
    // (v0.222): the list of copies is read again, and the room they take.
    const copies = listen(COPIES_CHANGED, () => {
      void client.invalidateQueries({ queryKey: keys.spaceCopies, exact: true })
      void client.invalidateQueries({ queryKey: keys.storage })
    })
    // A thing's folder in the space's files followed its new name (v0.258,
    // ADR 0153): the paths of its files changed under every list that shows
    // them - a work's, a card's, a style's. A rename is rare: they are all
    // read again.
    const moved = listen(MEDIA_MOVED, () => {
      for (const key of [
        ['assets'],
        keys.canon,
        keys.styles,
        keys.notes,
        keys.pictures,
        keys.releases,
      ]) {
        void client.invalidateQueries({ queryKey: key })
      }
    })
    // What asks to be looked at changed, in this space or another (v1.11):
    // an agent beside the window proposed, a comment came in, a file failed.
    // The chats go with the bell - a proposal arrives in one.
    const notices = listen<boolean>(NOTICES_CHANGED, ({ payload: written }) => {
      // A proposal accepted from the phone may have moved anything, as one
      // accepted here does.
      if (written) {
        void client.invalidateQueries()
        return
      }
      for (const key of [keys.journal, keys.pendingProposals, keys.allChats, keys.transcripts]) {
        void client.invalidateQueries({ queryKey: key })
      }
    })
    const telegram = listen(TELEGRAM_CHANGED, () => {
      void client.invalidateQueries({ queryKey: keys.telegram })
    })
    // How far the file in hand is, kept on its transfer.
    const carrying = listen<CloudProgress>(CLOUD_PROGRESS, ({ payload }) => {
      client.setQueryData<Transfer[]>(keys.cloudTransfers, (previous) =>
        previous?.map((one) => (one.id === payload.id ? { ...one, share: payload.share } : one)),
      )
      // And on the title bar's count, which names the file in hand.
      client.setQueryData<CloudStatus>(keys.cloudStatus, (previous) =>
        previous?.running === undefined
          ? previous
          : { ...previous, running: { ...previous.running, share: payload.share } },
      )
    })
    return () => {
      void cloud.then((unlisten) => unlisten())
      void moved.then((unlisten) => unlisten())
      void notices.then((unlisten) => unlisten())
      void telegram.then((unlisten) => unlisten())
      void pictured.then((unlisten) => unlisten())
      void pictures.then((unlisten) => unlisten())
      void copies.then((unlisten) => unlisten())
      void carrying.then((unlisten) => unlisten())
      void runs.then((unlisten) => unlisten())
      void queue.then((unlisten) => unlisten())
      void busy.then((unlisten) => unlisten())
      void batches.then((unlisten) => unlisten())
      void scored.then((unlisten) => unlisten())
    }
  }, [client])

  const subscribe = useCallback((listener: Listener) => {
    listeners.current.add(listener)
    return () => {
      listeners.current.delete(listener)
    }
  }, [])

  return <RunEvents value={subscribe}>{children}</RunEvents>
}

/**
 * Hear every event of every run, after the cache has taken it in. The handler
 * may change between renders; the latest one is called.
 */
export function useRunEvent(listener: Listener): void {
  const subscribe = useContext(RunEvents)
  const latest = useRef(listener)
  useEffect(() => {
    latest.current = listener
  })
  useEffect(() => subscribe?.((emission) => latest.current(emission)), [subscribe])
}
