import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { createPlaylist } from '@/lib/api/playlists'
import type { Playlist, PlaylistKind } from '@/lib/api/types'
import { PLAYLIST_KINDS } from '@/lib/playlists'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Button } from '@/components/ui/button'
import { Field, FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Dialog } from '@/components/AppDialog'
import { Select } from '@/components/AppSelect'

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Called with what was made: the list opens it, a release's card puts the
   *  release in it. */
  onMade: (playlist: Playlist) => void
}

/** Making a playlist: its name and what it is for. The rest is written on the
 *  playlist itself. */
export function NewPlaylistDialog({ open, onOpenChange, onMade }: Props) {
  return open ? <Form onOpenChange={onOpenChange} onMade={onMade} /> : null
}

function Form({ onOpenChange, onMade }: Omit<Props, 'open'>) {
  const { t } = useTranslation()
  const [title, setTitle] = useState('')
  const [kind, setKind] = useState<PlaylistKind>('theme')
  const make = useAppMutation({
    mutationFn: () => createPlaylist({ title: title.trim(), kind }),
    failure: 'toast.playlistSaveFailed',
    refresh: refresh.playlist,
    onSuccess: (made) => {
      onOpenChange(false)
      onMade(made)
    },
  })
  const ready = title.trim() !== '' && !make.isPending

  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      title={t('playlists.newTitle')}
      footer={
        <Button type="submit" form="new-playlist" variant="primary" disabled={!ready}>
          {t('playlists.make')}
        </Button>
      }
    >
      <form
        id="new-playlist"
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault()
          if (ready) make.mutate()
        }}
      >
        <Field label={t('playlists.name')}>
          <Input
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            placeholder={t('playlists.namePlaceholder')}
          />
        </Field>
        <FieldGroup label={t('playlists.kind')} help={t(`playlists.kindHints.${kind}`)}>
          <Select
            aria-label={t('playlists.kind')}
            value={kind}
            onChange={(next) => setKind(next as PlaylistKind)}
            options={PLAYLIST_KINDS.map((one) => ({
              value: one,
              label: t(`playlists.kinds.${one}`),
            }))}
          />
        </FieldGroup>
      </form>
    </Dialog>
  )
}
