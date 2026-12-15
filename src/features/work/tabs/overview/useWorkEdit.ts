import { useTranslation } from 'react-i18next'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import type { Meta, Work, WorkPatch } from '@/lib/api/types'
import { updateWork } from '@/lib/api/works'
import { announceEdited } from '@/lib/edited'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { say } from '@/lib/toast'

/**
 * A change to the work made on its overview: a field, the status, the kind.
 *
 * Optimistic, because the header above shows the same values and should not
 * lag behind the field just left; a refusal puts back what was there and the
 * toast says why it moved.
 *
 * A field is written alone: `{ meta: { bpm: 92 } }`, and `null` to empty one.
 * The backend merges fields by key since v0.82, so an edit of the tempo can no
 * longer carry a stale copy of the key signature back over a change made to it
 * a moment ago - by a plugin, by an undo - and undoing it takes back the tempo
 * alone. Until v0.82 the overview sent every field to change one.
 */
export function useWorkEdit(work: Work) {
  const { t } = useTranslation()
  const client = useQueryClient()

  const patch = useMutation({
    mutationFn: (changes: WorkPatch) => updateWork(work.id, changes),
    onMutate: async (changes) => {
      await client.cancelQueries({ queryKey: keys.work(work.id) })
      const previous = client.getQueryData<Work | null>(keys.work(work.id))

      if (previous != null) {
        const { meta: fields, ...rest } = changes
        // A patch's fields are `T | null` on the wire (ADR 0003) because
        // `Option<T>` reads that way regardless of whether clearing the field
        // means anything; for an optimistic preview, `null` and "not sent"
        // are the same thing - the real answer replaces this in `onSuccess`.
        const settled = Object.fromEntries(
          Object.entries(rest).filter(([, value]) => value !== undefined && value !== null),
        ) as Partial<Work>
        client.setQueryData<Work>(keys.work(work.id), {
          ...previous,
          ...settled,
          meta:
            fields === undefined || fields === null ? previous.meta : merged(previous.meta, fields),
        })
      }
      return { previous }
    },
    onError: (cause, _changes, context) => {
      if (context?.previous !== undefined) {
        client.setQueryData(keys.work(work.id), context.previous)
      }
      say.failedTo(t('toast.workSaveFailed'), cause)
    },
    onSuccess: (updated) => {
      client.setQueryData(keys.work(work.id), updated)
      announceEdited({
        client,
        message: t('toast.workEdited'),
        refresh: [...refresh.words, keys.journal],
      })
    },
  })

  /** Write one field, and answer once it is written - a field that waits
   *  on it keeps what was typed when it fails. Nothing, an empty word or
   *  `undefined`, empties it. */
  const saveField = (key: string, value: Meta[string]): Promise<void> => {
    const empty = value === '' || value === undefined || value === null
    return patch.mutateAsync({ meta: { [key]: empty ? null : value } }).then(() => {})
  }

  /** The same, for a hand that does not wait: its failure is the toast's. */
  const setField = (key: string, value: Meta[string]) => {
    saveField(key, value).catch(() => undefined)
  }

  return { patch, saveField, setField }
}

/** The fields after a patch, the way the backend merges them. */
function merged(meta: Meta, fields: Meta): Meta {
  const next: Meta = { ...meta }
  for (const [key, value] of Object.entries(fields)) {
    if (value === null) delete next[key]
    else next[key] = value
  }
  return next
}
