import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { createCard } from '@/lib/api/canon'
import { setCharacter } from '@/lib/api/characters'
import type { Being, CastPart, Character } from '@/lib/api/types'
import { BEINGS, characterKindsOf, PARTS } from '@/lib/characters'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Field } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { TagInput } from '@/components/ui/tag-input'

/**
 * Who a character is among the others: the line under the name, the part, the
 * kind and the groups - and, for a new one, the name. What is known of them is
 * written on their card.
 */
export function CharacterDialog({
  one,
  onClose,
  onMade,
}: {
  /** The character changed; none makes a new one. */
  one: Character | null
  onClose: () => void
  onMade?: (id: string) => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const groups = useQuery(queries.characterGroups()).data ?? []
  const kinds = characterKindsOf(config).filter((kind) => kind.off !== true)
  const [kind, setKind] = useState(kinds[0]?.key ?? '')
  const [title, setTitle] = useState('')
  const [role, setRole] = useState(one?.role_written === true ? (one.role ?? '') : '')
  const [part, setPart] = useState<string>(one?.part ?? '')
  const [being, setBeing] = useState<string>(one?.being ?? '')
  const [names, setNames] = useState<string[] | null>(null)
  const own = groups.filter((group) => one?.groups.includes(group.id)).map((group) => group.name)
  const chosen = names ?? own
  const others = groups.map((group) => group.name).filter((name) => !chosen.includes(name))

  const save = useAppMutation({
    mutationFn: async () => {
      const id = one?.card.id ?? (await createCard({ body: '', kind, title: title.trim() })).id
      const patch = {
        role: role.trim() === '' ? null : role.trim(),
        part: part === '' ? null : (part as CastPart),
        being: being === '' ? null : (being as Being),
      }
      const said = one !== null || Object.values(patch).some((value) => value !== null)
      if (said || chosen.length > 0) await setCharacter(id, patch, chosen)
      return id
    },
    failure: 'characters.saveFailed',
    refresh: refresh.canon,
    onSuccess: (id) => {
      onClose()
      if (one === null) onMade?.(id)
    },
  })
  const ready = one !== null || (title.trim() !== '' && kind !== '')

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={one === null ? t('characters.new') : (one.card.title ?? t('canon.untitled'))}
      footer={
        <Button
          variant="primary"
          disabled={!ready || save.isPending}
          onClick={() => save.mutate(undefined)}
        >
          {one === null ? t('canon.create') : t('characters.save')}
        </Button>
      }
    >
      {one === null && (
        <>
          {kinds.length > 1 && (
            <Field label={t('canon.kind')}>
              <Select
                value={kind}
                onChange={setKind}
                options={kinds.map((each) => ({ value: each.key, label: sayLabel(each.label) }))}
              />
            </Field>
          )}
          <Field label={t('canon.name')}>
            <Input value={title} autoFocus onChange={(event) => setTitle(event.target.value)} />
          </Field>
        </>
      )}
      <Field label={t('characters.role')} help={t('characters.roleHint')}>
        <Input
          value={role}
          placeholder={t('characters.rolePlaceholder')}
          onChange={(event) => setRole(event.target.value)}
        />
      </Field>
      <div className="grid grid-cols-2 gap-3">
        <Field label={t('characters.filter.part')}>
          <Select
            value={part}
            onChange={setPart}
            placeholder={t('characters.unsaid.part')}
            options={PARTS.map((each) => ({
              value: each,
              label: t(`characters.partName.${each}`),
            }))}
          />
        </Field>
        <Field label={t('characters.filter.being')}>
          <Select
            value={being}
            onChange={setBeing}
            placeholder={t('characters.unsaid.being')}
            options={BEINGS.map((each) => ({
              value: each,
              label: t(`characters.beingName.${each}`),
            }))}
          />
        </Field>
      </div>
      <Field label={t('characters.column.groups')} help={t('characters.groupsHint')}>
        <TagInput
          value={chosen}
          onValueChange={setNames}
          removeLabel={(name) => t('characters.dropGroup', { name })}
          aria-label={t('characters.column.groups')}
        />
      </Field>
      {others.length > 0 && (
        <div
          role="group"
          aria-label={t('characters.groupsKnown')}
          className="flex flex-wrap items-center gap-1.5"
        >
          {others.map((name) => (
            <Chip key={name} pressed={false} onPressedChange={() => setNames([...chosen, name])}>
              {name}
            </Chip>
          ))}
        </div>
      )}
    </Dialog>
  )
}
