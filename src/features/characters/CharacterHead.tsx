import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Pencil, Plus, Sparkles, Star } from 'lucide-react'
import { setCharacter } from '@/lib/api/characters'
import type { CardView, NotePatch } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { shownPath } from '@/lib/shown'
import { useFollowedDraft } from '@/lib/useFollowedDraft'
import { cn } from '@/lib/utils'
import { MenuAction } from '@/components/MenuAction'
import { Picture, Pictures } from '@/components/Pictures'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'
import { Menu, MenuPopup, MenuSeparator, MenuTrigger } from '@/components/ui/menu'
import { CharacterDialog } from '@/features/characters/CharacterDialog'
import { DescriptionMark } from '@/features/characters/DescriptionMark'
import { Portrait } from '@/features/characters/Portrait'
import { useWaiting } from '@/features/characters/useWaiting'

/** The face of a character over its card, large, with what waits on it. */
export function CharacterFace({ id }: { id: string }) {
  const { t } = useTranslation()
  const one = useQuery(queries.characters()).data?.find((other) => other.card.id === id)
  const waiting = useWaiting()(id, one?.card.drafts ?? 0)
  if (one === undefined) return null
  const { portrait, title } = one.card
  return (
    <span className="relative w-28 shrink-0 self-start">
      {portrait === null ? (
        <Portrait one={one} across={112} className="w-28 rounded-xl text-4xl" />
      ) : (
        <Pictures entries={[shownPath(portrait, title ?? undefined)]}>
          <Picture
            across={112}
            of={shownPath(portrait, title ?? undefined)}
            className="aspect-4/5 w-28 rounded-xl"
          />
        </Pictures>
      )}
      {waiting > 0 && (
        <span
          title={t('characters.waiting', { count: waiting })}
          className="pointer-events-none absolute top-1.5 right-1.5 rounded-full bg-accent px-1.5 text-2xs font-bold text-on-accent"
        >
          {t('characters.waitingShort', { count: waiting })}
        </span>
      )}
    </span>
  )
}

/**
 * Who a character is among the others, under the name (v1.21): the line of
 * who they are, written in place; the part and the kind; the groups, each let
 * go of by its cross and another added beside them; and whether a picture can
 * be drawn of them as they are now, with the way to write the description
 * again from the facts when it cannot.
 */
export function CharacterHead({
  view,
  onDescribe,
  describing,
}: {
  view: CardView
  /** Has the assistant write the description from the facts of the looks. */
  onDescribe?: () => void
  describing: boolean
}) {
  const { t } = useTranslation()
  const { card } = view
  const one = useQuery(queries.characters()).data?.find((other) => other.card.id === card.id)
  const groups = useQuery(queries.characterGroups()).data ?? []
  const [role, setRole] = useFollowedDraft(card.role ?? '')
  const [editing, setEditing] = useState(false)
  const own = groups.filter((group) => group.note_ids.includes(card.id))
  const others = groups.filter((group) => !group.note_ids.includes(card.id))
  const names = own.map((group) => group.name)

  const save = useAppMutation({
    mutationFn: ({ patch, groups }: { patch?: NotePatch; groups?: string[] }) =>
      setCharacter(card.id, patch ?? {}, groups),
    failure: 'characters.saveFailed',
    refresh: refresh.canon,
  })
  const saveRole = () => {
    const next = role.trim()
    if (next !== (card.role ?? '')) save.mutate({ patch: { role: next === '' ? null : next } })
  }
  const state = one?.description

  return (
    <div className="flex flex-col gap-1.5">
      <Input
        value={role}
        onChange={(event) => setRole(event.target.value)}
        onBlur={saveRole}
        onKeyDown={(event) => {
          if (event.key === 'Enter') event.currentTarget.blur()
        }}
        placeholder={one?.role ?? t('characters.rolePlaceholder')}
        aria-label={t('characters.role')}
        title={t('characters.roleHint')}
        className="h-7 border-transparent bg-transparent px-1 text-sm hover:border-line focus:border-line"
      />
      <div className="flex flex-wrap items-center gap-1.5 px-1">
        <Button
          variant="icon"
          size="icon-xs"
          aria-pressed={card.starred}
          aria-label={t(card.starred ? 'characters.unstar' : 'characters.star')}
          title={t(card.starred ? 'characters.unstar' : 'characters.star')}
          onClick={() => save.mutate({ patch: { starred: !card.starred } })}
        >
          <Star aria-hidden className={cn(card.starred && 'fill-current text-warn')} />
        </Button>
        <Button
          variant="ghost"
          size="xs"
          title={t('characters.edit')}
          onClick={() => setEditing(true)}
        >
          {[
            card.part === null
              ? t('characters.unsaid.part')
              : t(`characters.partName.${card.part}`),
            ...(card.being === null ? [] : [t(`characters.beingName.${card.being}`)]),
          ].join(' · ')}
          <Pencil aria-hidden />
        </Button>
        <ul aria-label={t('characters.column.groups')} className="contents">
          {own.map((group) => (
            <li key={group.id} className="flex">
              <Chip
                removeLabel={t('characters.dropGroup', { name: group.name })}
                onRemove={() =>
                  save.mutate({ groups: names.filter((name) => name !== group.name) })
                }
              >
                {group.name}
              </Chip>
            </li>
          ))}
        </ul>
        <Menu>
          <MenuTrigger render={<Button variant="ghost" size="xs" />}>
            <Plus aria-hidden />
            {t('characters.addGroup')}
          </MenuTrigger>
          <MenuPopup align="start">
            {others.map((group) => (
              <MenuAction
                key={group.id}
                icon={Plus}
                onClick={() => save.mutate({ groups: [...names, group.name] })}
              >
                {group.name}
              </MenuAction>
            ))}
            {others.length > 0 && <MenuSeparator />}
            <MenuAction icon={Pencil} onClick={() => setEditing(true)}>
              {t('characters.otherGroup')}
            </MenuAction>
          </MenuPopup>
        </Menu>
      </div>
      {state !== undefined && (
        <div className="flex flex-wrap items-center gap-2 px-1">
          <DescriptionMark state={state} />
          {(state === 'stale' || state === 'missing') && onDescribe !== undefined && (
            <Button size="xs" variant="soft" disabled={describing} onClick={onDescribe}>
              <Sparkles aria-hidden />
              {t(state === 'stale' ? 'characters.describeAgain' : 'characters.describe')}
            </Button>
          )}
        </div>
      )}
      {editing && one !== undefined && (
        <CharacterDialog one={one} onClose={() => setEditing(false)} />
      )}
    </div>
  )
}
