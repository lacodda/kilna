import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Character } from '@/lib/api/types'
import { hasCharacters, narrowed, NO_FILTER, UNSAID } from '@/lib/characters'
import { queries } from '@/lib/query/queries'
import { useProfile } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Select } from '@/components/AppSelect'
import { Scroll } from '@/components/Scroll'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import { Cast } from '@/features/characters/Cast'
import { useGroupNames } from '@/features/characters/useGroupNames'

/**
 * Somebody chosen by the face (v1.20): the gallery of the characters, over
 * whatever asks for one. Whatever else a picture can be of - a place, a thing
 * - is offered beside them, behind a switch when the craft tells the two
 * apart; the root card and a card only read are not (`list_characters`).
 *
 * The public cards first: a picture reads the public layer of the canon and
 * nothing else. Every layer is a switch away, each inner card with its layer
 * said.
 */
export function CastPicker({
  title,
  taken,
  onPick,
  onClose,
}: {
  title: string
  /** The cards chosen already: they are not offered again. */
  taken: readonly string[]
  onPick: (one: Character) => void
  onClose: () => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const told = hasCharacters(config)
  const [everyKind, setEveryKind] = useState(false)
  const [everyLayer, setEveryLayer] = useState(false)
  const [text, setText] = useState('')
  const [group, setGroup] = useState('')
  const cast = useQuery(queries.characters(everyKind || !told))
  const known = useQuery(queries.characterGroups()).data
  const groups = useMemo(() => known ?? [], [known])
  const { groupsOf } = useGroupNames('none', groups)
  const offered = narrowed(cast.data ?? [], { ...NO_FILTER, text, group }).filter(
    (one) => !taken.includes(one.card.id) && (everyLayer || one.card.layer === 'public'),
  )

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={title}
      size="lg"
      panel={
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Input
            type="search"
            value={text}
            autoFocus
            placeholder={t('characters.search')}
            aria-label={t('characters.search')}
            className="w-56"
            onChange={(event) => setText(event.target.value)}
          />
          {groups.length > 0 && (
            <Select
              value={group}
              onChange={setGroup}
              options={[
                ...groups.map((one) => ({ value: one.id, label: one.name })),
                { value: UNSAID, label: t('characters.unsaid.group') },
              ]}
              placeholder={t('characters.filter.any', { name: t('characters.filter.group') })}
              aria-label={t('characters.filter.group')}
              className="w-auto"
            />
          )}
          {told && (
            <Switch checked={everyKind} onCheckedChange={setEveryKind}>
              {t('characters.everyKind')}
            </Switch>
          )}
          <Switch checked={everyLayer} onCheckedChange={setEveryLayer}>
            {t('cover.hero.everyLayer')}
          </Switch>
        </div>
      }
    >
      <Scroll label={title} fit className="max-h-[60vh]">
        {offered.length === 0 ? (
          <p className="py-6 text-center text-sm text-faint">
            {cast.data === undefined ? null : t('cover.hero.nothing')}
          </p>
        ) : (
          <Cast
            people={offered}
            label={t('cover.hero.cards')}
            view="gallery"
            layers
            groupsOf={groupsOf}
            onPress={onPick}
          />
        )}
      </Scroll>
    </Dialog>
  )
}
