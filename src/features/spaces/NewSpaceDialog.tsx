import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { open as pickFolder } from '@tauri-apps/plugin-dialog'
import { FolderOpen } from 'lucide-react'
import { takeRegistryProfile } from '@/lib/api/profiles'
import { createSpace, seedDemo } from '@/lib/api/spaces'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Field, FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { LookPicker } from '@/features/spaces/LookPicker'
import { RegistryFacts } from '@/features/spaces/RegistryFacts'
import { SpaceSources, type MadeOf } from '@/features/spaces/SpaceSources'
import { SPACE_KINDS, kindLook } from '@/features/spaces/look'
import { useOpenSpace } from '@/features/spaces/useOpenSpace'

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** The kind a space made of it is. */
const kindOf = (madeOf: MadeOf): string => {
  if (madeOf.from === 'kilna') return madeOf.kind
  return madeOf.from === 'mine' ? madeOf.type.kind : madeOf.profile.entry.extends
}

/**
 * Make a space: what it is made of - a profile kilna ships, a type kept on
 * this machine (v0.112, ADR 0079) or one from the registry (v1.40, ADR 0213) -
 * a name, a place and how it looks. Made and opened at once: a space is made
 * to work in it, not to admire it in a list (ADR 0077).
 *
 * Two spaces of one kind are the point, not an edge: two channels of songs
 * are two registers of repeats, two canons and two calendars that never mix.
 */
export function NewSpaceDialog({ open, onOpenChange }: Props) {
  const { t, i18n } = useTranslation()
  const [name, setName] = useState('')
  const [madeOf, setMadeOf] = useState<MadeOf>({ from: 'kilna', kind: SPACE_KINDS[0] })
  const kind = kindOf(madeOf)
  const [folder, setFolder] = useState<string | null>(null)
  const [look, setLook] = useState<{ colour: string | null; mark: string | null }>({
    colour: null,
    mark: null,
  })
  const enter = useOpenSpace('/dashboard')
  const [demo, setDemo] = useState(false)
  const client = useQueryClient()
  const language = i18n.resolvedLanguage ?? 'en'

  const make = useAppMutation({
    // One of the registry is kept as a type first, and the space made of that:
    // it follows the type like any other.
    mutationFn: async (called: string) => {
      const type =
        madeOf.from === 'registry'
          ? await takeRegistryProfile(madeOf.profile.entry.id, language)
          : madeOf.from === 'mine'
            ? madeOf.type
            : null
      return createSpace(
        {
          name: called,
          kind,
          colour: look.colour,
          mark: look.mark,
          ...(type === null ? {} : { type_id: type.id }),
        },
        folder,
      )
    },
    refresh: [keys.spaces, ...refresh.spaceTypes],
    failure: 'spaces.createFailed',
    onSuccess: (space) => {
      onOpenChange(false)
      setName('')
      setFolder(null)
      setLook({ colour: null, mark: null })
      setDemo(false)
      // The promise rather than a callback of `mutate`: the window is drawn
      // anew in the space it opens, and a callback goes with the component
      // that asked. The demo ticked in the menu of spaces never came (v1.40).
      enter.mutateAsync(space.id).then(
        () => {
          if (!demo) return
          seedDemo(language)
            .then(async (report) => {
              await client.resetQueries()
              say.ok(t('welcome.demoAdded', { count: report.works }))
            })
            .catch((cause: unknown) => say.failed(cause))
        },
        // Said where the opening failed.
        () => {},
      )
    },
  })

  const unread = madeOf.from === 'registry' && !madeOf.profile.fits
  const ready = name.trim() !== '' && !unread && !make.isPending
  const submit = () => {
    if (ready) make.mutate(name.trim())
  }

  const title =
    madeOf.from === 'kilna'
      ? t(`spaces.kinds.${madeOf.kind}`)
      : madeOf.from === 'mine'
        ? madeOf.type.name
        : sayLabel(madeOf.profile.entry.name)

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('spaces.newTitle')}
      description={t('spaces.newDescription')}
      size="xl"
      dirty={look.colour !== null || look.mark !== null}
      footer={
        <Button variant="primary" disabled={!ready || enter.isPending} onClick={submit}>
          {t('spaces.create')}
        </Button>
      }
    >
      <div className="grid gap-6 sm:grid-cols-2">
        <SpaceSources picked={madeOf} onPick={setMadeOf} />
        <form
          className="flex min-w-0 flex-col gap-4 self-start sm:sticky sm:top-0"
          onSubmit={(event) => {
            event.preventDefault()
            submit()
          }}
        >
          <section className="flex flex-col gap-1.5" aria-label={title}>
            <h3 className="text-base font-semibold">{title}</h3>
            {madeOf.from === 'registry' ? (
              <RegistryFacts profile={madeOf.profile} />
            ) : (
              <p className="text-sm text-dim">
                {madeOf.from === 'kilna'
                  ? t(`spaces.kindHint.${madeOf.kind}`)
                  : (madeOf.type.description ??
                    t('spaces.typeHint', { kind: t(`spaces.kinds.${madeOf.type.kind}`) }))}
              </p>
            )}
          </section>
          <Field label={t('spaces.name')}>
            <Input
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder={t('spaces.namePlaceholder')}
              maxLength={80}
            />
          </Field>
          <FieldGroup label={t('spaces.folder')}>
            <div className="flex items-center gap-2">
              <span className="min-w-0 flex-1 truncate text-sm" title={folder ?? undefined}>
                {folder ?? t('spaces.folderOwn')}
              </span>
              {folder !== null && (
                <Button variant="ghost" size="sm" onClick={() => setFolder(null)}>
                  {t('spaces.folderReset')}
                </Button>
              )}
              <Button
                size="sm"
                onClick={() => {
                  pickFolder({ directory: true, title: t('spaces.folderTitle') })
                    .then((picked) => {
                      if (typeof picked === 'string') setFolder(picked)
                    })
                    .catch((cause: unknown) => say.failed(cause))
                }}
              >
                <FolderOpen aria-hidden />
                {t('spaces.folderChoose')}
              </Button>
            </div>
          </FieldGroup>
          <LookPicker
            colour={look.colour ?? kindLook(kind).colour}
            mark={look.mark ?? kindLook(kind).mark}
            onChange={(next) => setLook({ ...look, ...next })}
          />
          <Checkbox checked={demo} onCheckedChange={(next) => setDemo(next === true)}>
            {t('welcome.space.demo')}
          </Checkbox>
        </form>
      </div>
    </Dialog>
  )
}
