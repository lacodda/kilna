import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { mergeEntries } from '@/lib/api/boards'
import type { Note, NoteKind } from '@/lib/api/types'
import { entryHeadline, entryOf } from '@/lib/boards'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Dialog } from '@/components/AppDialog'
import { EntryPicker } from '@/components/EntryPicker'
import { Button } from '@/components/ui/button'

interface Props {
  note: Note
  library: NoteKind
  onClose: () => void
  /** The entry is gone into another, whose id this is. */
  onDone: (intoId: string) => void
}

/**
 * Two entries about one work of culture made one (v0.244): this one goes into
 * the one picked, as a word of the register goes into another. Its cards name
 * the other on every board, and what the other did not say is taken from it.
 */
export function MergeEntryDialog({ note, library, onClose, onDone }: Props) {
  const { t } = useTranslation()
  const [into, setInto] = useState<Note | null>(null)
  const entry = entryOf(note)
  const merge = useAppMutation({
    mutationFn: (intoId: string) => mergeEntries(note.id, intoId),
    failure: 'library.mergeFailed',
    refresh: [...refresh.note, keys.works],
    onSuccess: (kept) => {
      say.ok(
        t('library.mergeDone', {
          entry: entryHeadline(entry),
          into: entryHeadline(entryOf(kept)),
        }),
      )
      onDone(kept.id)
    },
  })

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      title={t('library.mergeTitle', { entry: entryHeadline(entry) })}
      description={t('library.mergeBody')}
      footer={
        <Button
          variant="primary"
          disabled={into === null || merge.isPending}
          onClick={() => {
            if (into !== null) merge.mutate(into.id)
          }}
        >
          <span className="max-w-72 truncate">
            {into === null
              ? t('library.mergePick')
              : t('library.mergeDo', { into: entryHeadline(entryOf(into)) })}
          </span>
        </Button>
      }
    >
      <EntryPicker library={library} near={entry} picked={into} onPick={setInto} />
    </Dialog>
  )
}
