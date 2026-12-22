import { useDeferredValue, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate, useParams } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import {
  ArrowUpRight,
  ChevronDown,
  LayoutGrid,
  Network,
  Pencil,
  Plus,
  RectangleHorizontal,
  Rows3,
  Star,
  StarOff,
  Tags,
} from 'lucide-react'
import { setCharacter } from '@/lib/api/characters'
import type { Character } from '@/lib/api/types'
import {
  companies,
  GROUPINGS,
  isNarrowed,
  narrowed,
  NO_FILTER,
  type CastFilter,
  type Grouping,
} from '@/lib/characters'
import { useLastingState } from '@/lib/lasting'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { oneOf } from '@/lib/spaceStore'
import { useEntryState, useKeptScroll } from '@/lib/trail'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame } from '@/components/ui/frame'
import { Input } from '@/components/ui/input'
import {
  Menu,
  MenuCheckboxIndicator,
  MenuCheckboxItem,
  MenuPopup,
  MenuSeparator,
  MenuTrigger,
} from '@/components/ui/menu'
import { Skeleton } from '@/components/ui/skeleton'
import { Loaded } from '@/components/Loaded'
import { MenuAction } from '@/components/MenuAction'
import type { RowAction } from '@/components/RowMenu'
import { Scroll } from '@/components/Scroll'
import { ViewSwitch } from '@/components/ViewSwitch'
import { Cast } from '@/features/characters/Cast'
import { CastFilters } from '@/features/characters/CastFilters'
import { CastMap } from '@/features/characters/CastMap'
import { CharacterDialog } from '@/features/characters/CharacterDialog'
import { CharacterView } from '@/features/characters/CharacterView'
import { GroupsDialog } from '@/features/characters/GroupsDialog'
import { useGroupNames } from '@/features/characters/useGroupNames'
import { useWaiting } from '@/features/characters/useWaiting'

const VIEWS = ['gallery', 'chips', 'small', 'table', 'map'] as const
type View = (typeof VIEWS)[number]
const ICONS = {
  gallery: LayoutGrid,
  chips: RectangleHorizontal,
  small: Tags,
  table: Rows3,
  map: Network,
} as const

/**
 * The characters (v1.20, ADR 0179): everybody the works are about, by their
 * faces, as chips, as a table or as a map of what they are to each other - all
 * of them, or the ones the filters leave, together or by groups. Pressed, a
 * character is its card, the canon's own, at the width of the window.
 *
 * How the list is looked at is kept for the space; what it is narrowed to
 * belongs to the visit, as every screen's filters do.
 */
export function CharactersView() {
  const { cardId } = useParams()
  return cardId === undefined ? <Everybody /> : <CharacterView key={cardId} id={cardId} />
}

function Everybody() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const cast = useQuery(queries.characters())
  const known = useQuery(queries.characterGroups()).data
  const groups = useMemo(() => known ?? [], [known])
  const [view, setView] = useLastingState<View>('characters.view', oneOf(...VIEWS), 'gallery')
  const [by, setBy] = useLastingState<Grouping>('characters.by', oneOf(...GROUPINGS), 'none')
  const [filter, setFilter] = useEntryState<CastFilter>('characters.filter', NO_FILTER)
  const [editing, setEditing] = useState<Character | null | undefined>(undefined)
  const [managing, setManaging] = useState(false)
  const kept = useKeptScroll('characters')
  const { nameOf, groupsOf } = useGroupNames(by, groups)

  const waiting = useWaiting()
  // What waits on a face counts the facts still in proposals too (v1.21).
  const people = useMemo(
    () =>
      (cast.data ?? []).map((one) => ({
        ...one,
        card: { ...one.card, drafts: waiting(one.card.id, one.card.drafts) },
      })),
    [cast.data, waiting],
  )
  const asked = useDeferredValue(filter)
  const shown = useMemo(() => narrowed(people, asked), [people, asked])
  const parted = useMemo(
    () => companies(shown, by, groups, view === 'map'),
    [shown, by, groups, view],
  )

  const open = (one: Character) => void navigate(`/characters/${one.card.id}`)
  const star = useAppMutation({
    mutationFn: (one: Character) => setCharacter(one.card.id, { starred: !one.starred }),
    failure: 'characters.saveFailed',
    refresh: refresh.canon,
  })
  const actionsOf = (one: Character): RowAction[] => [
    { key: 'open', icon: ArrowUpRight, label: t('characters.open'), onSelect: () => open(one) },
    { key: 'edit', icon: Pencil, label: t('characters.edit'), onSelect: () => setEditing(one) },
    {
      key: 'star',
      icon: one.starred ? StarOff : Star,
      label: t(one.starred ? 'characters.unstar' : 'characters.star'),
      onSelect: () => star.mutate(one),
    },
  ]
  const all = cast.data?.length ?? 0

  return (
    <Frame
      head={
        <>
          <span role="status" className="text-sm text-dim">
            {isNarrowed(filter)
              ? t('characters.count', { shown: shown.length, all })
              : cast.data === undefined
                ? ''
                : all}
          </span>
          <Input
            type="search"
            value={filter.text}
            onChange={(event) => setFilter({ ...filter, text: event.target.value })}
            placeholder={t('characters.search')}
            aria-label={t('characters.search')}
            className="w-60"
          />
          <Menu>
            <MenuTrigger render={<Button variant="ghost" className="ml-auto" />}>
              {`${t('characters.grouping')}: ${t(`characters.groupingName.${by}`)}`}
              <ChevronDown aria-hidden />
            </MenuTrigger>
            <MenuPopup align="end">
              {GROUPINGS.map((one) => (
                <MenuCheckboxItem
                  key={one}
                  checked={one === by}
                  closeOnClick
                  onCheckedChange={() => setBy(one)}
                >
                  <MenuCheckboxIndicator />
                  {t(`characters.groupingName.${one}`)}
                </MenuCheckboxItem>
              ))}
              <MenuSeparator />
              <MenuAction icon={Tags} onClick={() => setManaging(true)}>
                {t('characters.manage')}
              </MenuAction>
            </MenuPopup>
          </Menu>
          <ViewSwitch
            label={t('characters.view')}
            value={view}
            onChange={setView}
            choices={VIEWS.map((one) => ({
              value: one,
              label: t(`characters.viewName.${one}`),
              icon: ICONS[one],
            }))}
          />
          <Button variant="primary" onClick={() => setEditing(null)}>
            <Plus aria-hidden />
            {t('characters.new')}
          </Button>
        </>
      }
    >
      <Loaded
        query={cast}
        skeleton={<Skeleton className="flex-1 rounded-lg" />}
        isEmpty={(data) => data.length === 0}
        emptyState={
          <EmptyState
            className="flex-1"
            title={t('characters.none')}
            body={t('characters.noneBody')}
            action={
              <Button variant="primary" onClick={() => setEditing(null)}>
                <Plus aria-hidden />
                {t('characters.new')}
              </Button>
            }
          />
        }
        plain
        fill
      >
        {() => (
          <div className="flex min-h-0 flex-1 flex-col gap-2.5">
            <CastFilters cast={people} groups={groups} filter={filter} onChange={setFilter} />
            {shown.length === 0 ? (
              <EmptyState
                variant="filtered"
                className="flex-1"
                title={t('characters.noMatches')}
                action={
                  <Button onClick={() => setFilter(NO_FILTER)}>{t('characters.reset')}</Button>
                }
              />
            ) : view === 'map' ? (
              <CastMap
                people={shown}
                companies={by === 'none' ? null : parted}
                nameOf={nameOf}
                onOpen={open}
              />
            ) : (
              <Scroll label={t('characters.title')} viewportRef={kept} className="flex-1">
                <div className="flex flex-col gap-4 pb-2">
                  {parted.map((company) => (
                    <section
                      key={company.key}
                      aria-label={nameOf(company)}
                      className="flex flex-col gap-2"
                    >
                      {by !== 'none' && (
                        <h2 className="caption flex items-baseline gap-2">
                          {nameOf(company)}
                          <span className="font-mono text-faint">{company.people.length}</span>
                        </h2>
                      )}
                      <Cast
                        people={company.people}
                        label={nameOf(company)}
                        view={view}
                        onPress={open}
                        groupsOf={groupsOf}
                        actionsOf={actionsOf}
                        onStar={(one) => star.mutate(one)}
                      />
                    </section>
                  ))}
                </div>
              </Scroll>
            )}
          </div>
        )}
      </Loaded>
      {editing !== undefined && (
        <CharacterDialog
          one={editing}
          onClose={() => setEditing(undefined)}
          onMade={(id) => void navigate(`/characters/${id}`)}
        />
      )}
      {managing && <GroupsDialog onClose={() => setManaging(false)} />}
    </Frame>
  )
}
