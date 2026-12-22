import { useTranslation } from 'react-i18next'
import { Star } from 'lucide-react'
import type { Character, ShelfView } from '@/lib/api/types'
import {
  BEINGS,
  DESCRIPTIONS,
  isNarrowed,
  NO_FILTER,
  PARTS,
  REACHES,
  UNSAID,
  type CastFilter,
} from '@/lib/characters'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Select, type Option } from '@/components/AppSelect'

/**
 * What the characters are narrowed by: a list for each of what they differ in,
 * a chip for each yes or no, and one press to let go of it all. Only what
 * tells them apart is offered - a list that has one answer for everybody
 * narrows nothing.
 */
export function CastFilters({
  cast,
  groups,
  filter,
  onChange,
}: {
  cast: readonly Character[]
  groups: readonly ShelfView[]
  filter: CastFilter
  onChange: (filter: CastFilter) => void
}) {
  const { t } = useTranslation()
  const some = (test: (one: Character) => boolean) => cast.some(test)
  const lists: { key: 'part' | 'group' | 'reach' | 'being' | 'description'; options: Option[] }[] =
    [
      {
        key: 'part',
        options: [
          ...PARTS.filter((part) => some((one) => one.part === part)).map((part) => ({
            value: part,
            label: t(`characters.partName.${part}`),
          })),
          ...(some((one) => one.part === null)
            ? [{ value: UNSAID, label: t('characters.unsaid.part') }]
            : []),
        ],
      },
      {
        key: 'group',
        options: [
          ...groups.map((group) => ({ value: group.id, label: group.name })),
          ...(groups.length > 0 && some((one) => one.groups.length === 0)
            ? [{ value: UNSAID, label: t('characters.unsaid.group') }]
            : []),
        ],
      },
      {
        key: 'reach',
        options: REACHES.filter((reach) => some((one) => one.reach === reach)).map((reach) => ({
          value: reach,
          label: t(`characters.reachName.${reach}`),
        })),
      },
      {
        key: 'being',
        options: [
          ...BEINGS.filter((being) => some((one) => one.being === being)).map((being) => ({
            value: being,
            label: t(`characters.beingName.${being}`),
          })),
          ...(some((one) => one.being === null)
            ? [{ value: UNSAID, label: t('characters.unsaid.being') }]
            : []),
        ],
      },
      {
        key: 'description',
        options: DESCRIPTIONS.filter((state) => some((one) => one.description === state)).map(
          (state) => ({ value: state, label: t(`characters.descriptionName.${state}`) }),
        ),
      },
    ]
  const flags = [
    { key: 'waiting', there: some((one) => one.card.drafts > 0) },
    { key: 'starred', there: some((one) => one.starred) },
    { key: 'voiced', there: some((one) => one.voiced) },
  ] as const

  return (
    <div
      role="group"
      aria-label={t('characters.filters')}
      className="flex flex-wrap items-center gap-1.5"
    >
      {lists
        .filter(({ key, options }) => options.length > 1 || filter[key] !== '')
        .map(({ key, options }) => {
          const name = t(`characters.filter.${key}`)
          return (
            <Select
              key={key}
              value={filter[key]}
              onChange={(value) => onChange({ ...filter, [key]: value })}
              options={options}
              placeholder={t('characters.filter.any', { name })}
              aria-label={name}
              className={cn(
                'h-7 w-auto rounded-full text-xs',
                filter[key] === '' ? 'border-line text-dim' : 'border-accent bg-accent-soft',
              )}
            />
          )
        })}
      {flags
        .filter(({ key, there }) => there || filter[key])
        .map(({ key }) => (
          <Chip
            key={key}
            pressed={filter[key]}
            onPressedChange={(on) => onChange({ ...filter, [key]: on })}
          >
            {key === 'starred' && <Star aria-hidden className="size-3" />}
            {t(`characters.filter.${key}`)}
          </Chip>
        ))}
      {isNarrowed(filter) && (
        <Button variant="link" size="xs" onClick={() => onChange(NO_FILTER)}>
          {t('characters.reset')}
        </Button>
      )}
    </div>
  )
}
