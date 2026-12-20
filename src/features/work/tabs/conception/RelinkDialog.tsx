import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { relinkCard } from '@/lib/api/boards'
import type { BoardCard, Note, NoteKind, RelinkTo } from '@/lib/api/types'
import { entryHeadline, entryOf } from '@/lib/boards'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say as sayLabel } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Select } from '@/components/AppSelect'
import { EntryPicker } from '@/components/EntryPicker'
import { Button } from '@/components/ui/button'
import { Field } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

interface Props {
  card: BoardCard
  library: NoteKind
  onClose: () => void
}

/**
 * A card that names the wrong work of culture put on another (v0.244): one
 * the library has, or one written here. A new one is written as typed - the
 * name is what led to the wrong entry, so it is not looked for again.
 */
export function RelinkDialog({ card, library, onClose }: Props) {
  const { t } = useTranslation()
  const [from, setFrom] = useState<'library' | 'new'>('library')
  const [picked, setPicked] = useState<Note | null>(null)
  const [title, setTitle] = useState(card.entry?.title ?? '')
  const [author, setAuthor] = useState('')
  const [year, setYear] = useState('')
  const [medium, setMedium] = useState(card.entry?.medium ?? '')

  const written = {
    title: title.trim(),
    ...(author.trim() === '' ? {} : { author: author.trim() }),
    ...(year.trim() === '' ? {} : { year: year.trim() }),
    ...(medium === '' ? {} : { medium }),
  }
  const to: RelinkTo | null =
    from === 'library'
      ? picked === null
        ? null
        : { on: 'entry', id: picked.id }
      : written.title === ''
        ? null
        : { on: 'new', entry: written }
  const named =
    from === 'library'
      ? picked === null
        ? null
        : entryHeadline(entryOf(picked))
      : written.title === ''
        ? null
        : entryHeadline({
            title: written.title,
            author: author.trim() === '' ? null : author,
            year: year.trim() === '' ? null : year,
          })

  const relink = useAppMutation({
    mutationFn: (to: RelinkTo) => relinkCard(card.id, to),
    failure: 'board.relinkFailed',
    // The entry may be new, and where the two have worked changed on every
    // board.
    refresh: [...refresh.note, keys.works],
    onSuccess: onClose,
  })

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      title={t('board.relinkTitle')}
      description={t('board.relinkBody')}
      footer={
        <Button
          variant="primary"
          disabled={to === null || relink.isPending}
          onClick={() => {
            if (to !== null) relink.mutate(to)
          }}
        >
          <span className="max-w-72 truncate">
            {named === null ? t('board.relinkPick') : t('board.relinkDo', { entry: named })}
          </span>
        </Button>
      }
    >
      <SegmentedControl
        aria-label={t('board.relinkFrom')}
        value={from}
        onValueChange={(next) => setFrom(next as 'library' | 'new')}
        className="self-start"
      >
        <Segment value="library">{t('board.relinkLibrary')}</Segment>
        <Segment value="new">{t('board.relinkNew')}</Segment>
      </SegmentedControl>
      {from === 'library' ? (
        <EntryPicker library={library} near={card.entry} picked={picked} onPick={setPicked} />
      ) : (
        <div className="flex flex-col gap-3">
          <Field label={t('library.title')}>
            <Input value={title} onChange={(event) => setTitle(event.target.value)} />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label={t('library.author')}>
              <Input
                value={author}
                placeholder={t('library.authorPlaceholder')}
                onChange={(event) => setAuthor(event.target.value)}
              />
            </Field>
            <Field label={t('library.year')}>
              <Input
                value={year}
                placeholder="2006"
                onChange={(event) => setYear(event.target.value)}
              />
            </Field>
          </div>
          <div className="flex flex-col gap-1">
            <span className="caption">{t('library.medium')}</span>
            <Select
              value={medium}
              placeholder={t('library.noMedium')}
              onChange={setMedium}
              options={(library.media ?? []).map((one) => ({
                value: one.key,
                label: sayLabel(one.label),
              }))}
              aria-label={t('library.medium')}
            />
          </div>
        </div>
      )}
    </Dialog>
  )
}
