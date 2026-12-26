import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import type { PackagedCut, ProfileConfig, PropertyChange, Vibe } from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { formatDay } from '@/lib/format'
import { shownPath } from '@/lib/shown'
import { formatSeconds } from '@/lib/timecode'
import { stageAt } from '@/lib/stages'
import { labelOf, say, vocabularyOf } from '@/lib/useProfile'
import { Checkbox } from '@/components/ui/checkbox'
import { Picture, Pictures } from '@/components/Pictures'

/** The key an apply names the `index`-th change by. */
export const propertyOf = (index: number) => `property:${String(index)}`

interface Props {
  changes: readonly PropertyChange[]
  config: ProfileConfig
  /** The kind of the work the changes are on: its statuses, tiers and roles. */
  kind: string | undefined
  /** The changes still ticked, by key. */
  chosen: readonly string[]
  onToggle: (key: string, on: boolean) => void
  /** Kept or turned down: the boxes go, the list stays. */
  answered: boolean
  /** Once kept, the changes that were, by their place in the list. */
  kept: ReadonlySet<number> | null
}

/**
 * What a package changes about a work (v0.185, ADR 0105), or makes a new one
 * with (v0.186, ADR 0106): each property as it is and as it would become,
 * with a box to leave it out. A cover is chosen by looking at it, so its two
 * pictures stand under the line (v0.250).
 */
export function ProposedProperties({
  changes,
  config,
  kind,
  chosen,
  onToggle,
  answered,
  kept,
}: Props) {
  const { t } = useTranslation()
  return (
    <ul className="flex flex-col gap-1">
      {changes.map((change, index) => {
        const key = propertyOf(index)
        const left = kept !== null && !kept.has(index)
        const label = t(`assistant.property.${change.property}`)
        return (
          <li key={key} className="flex items-start gap-2">
            {!answered && (
              <Checkbox
                checked={chosen.includes(key)}
                onCheckedChange={(on) => {
                  onToggle(key, on)
                }}
                aria-label={t('assistant.keepProperty', { property: label })}
                className="mt-0.5"
              />
            )}
            <span className="w-24 shrink-0">{label}</span>
            <span className={cn('min-w-0 flex-1', left && 'text-faint line-through')}>
              <Change said={changeText(t, change, config, kind)} />
              {change.property === 'cover' && <Covers change={change} />}
            </span>
          </li>
        )
      })}
    </ul>
  )
}

/** What it is and what it would become, the second of them the one to read. */
function Change({ said }: { said: Said }) {
  if (typeof said === 'string') return <b className="selectable font-semibold text-text">{said}</b>
  const [before, was, becomes] = said
  return (
    <span className="selectable">
      {before}
      {was} → <b className="font-semibold text-text">{becomes}</b>
    </span>
  )
}

/** The cover it has and the one it would have, side by side. */
function Covers({ change }: { change: Extract<PropertyChange, { property: 'cover' }> }) {
  const shown = [change.was, change.becomes]
    .filter((file) => file !== undefined)
    .map((file) => shownPath(file.path, file.name))
  return (
    <span className="mt-1 flex items-center gap-2">
      <Pictures entries={shown}>
        {shown.map((entry, index) => (
          <span key={entry.key} className="contents">
            {index > 0 && <span aria-hidden>→</span>}
            <Picture
              of={entry}
              across={64}
              fit="contain"
              className="h-16 w-24 shrink-0 rounded-md"
            />
          </span>
        ))}
      </Pictures>
    </span>
  )
}

/** A stretch in a line: its seconds, and what it is called. */
const stretch = (cut: PackagedCut) => {
  const seconds = `${formatSeconds(cut.starts_at)} - ${formatSeconds(cut.ends_at)}`
  return cut.label === undefined ? seconds : `${seconds} · ${cut.label}`
}

/** A change in words: what is done, or what stands before it - the number of a
 *  stretch, a role - what it is, and what it becomes. */
type Said = string | readonly [before: string, was: string, becomes: string]

function changeText(
  t: TFunction,
  change: PropertyChange,
  config: ProfileConfig,
  kind: string | undefined,
): Said {
  const vocabulary = vocabularyOf(config, kind)
  const none = t('assistant.property.none')
  const arrow = (was: string, becomes: string, before = '') => [before, was, becomes] as const
  const delta = (
    add: readonly string[],
    remove: readonly string[],
    name: (key: string) => string,
  ) => [...add.map((one) => `+ ${name(one)}`), ...remove.map((one) => `− ${name(one)}`)].join(', ')
  switch (change.property) {
    case 'title':
      return arrow(change.was, change.becomes)
    case 'marks':
      return delta(change.add ?? [], change.remove ?? [], (key) => labelOf(config.marks, key))
    case 'tags':
      return delta(change.add ?? [], change.remove ?? [], (tag) => tag)
    case 'stage':
      return arrow(
        say(stageAt(config, change.was).label),
        say(stageAt(config, change.becomes).label),
      )
    case 'vibe':
      return arrow(
        change.was === undefined ? none : vibeText(config, change.was),
        vibeText(config, change.becomes),
      )
    case 'star':
      return t(change.becomes ? 'assistant.property.starred' : 'assistant.property.unstarred')
    case 'status':
      return arrow(
        labelOf(vocabulary.statuses, change.was),
        change.becomes === undefined
          ? t('assistant.property.handedBack')
          : labelOf(vocabulary.statuses, change.becomes),
      )
    case 'tier': {
      const tier = (pinned: { tier: string; reason: string }) =>
        `${labelOf(vocabulary.tiers, pinned.tier)} (${pinned.reason})`
      return arrow(
        change.was === undefined ? none : tier(change.was),
        change.becomes === undefined ? t('assistant.property.scoreSpeaks') : tier(change.becomes),
      )
    }
    case 'collection':
      return arrow(change.was?.name ?? none, change.becomes?.name ?? none)
    case 'plan':
      return arrow(
        change.was === undefined ? none : formatDay(change.was),
        change.becomes === undefined
          ? t('assistant.property.unplanned')
          : formatDay(change.becomes),
      )
    case 'cover':
      return arrow(change.was?.name ?? none, change.becomes.name)
    case 'file':
      return arrow(
        change.was ?? none,
        change.duration === undefined
          ? change.becomes
          : `${change.becomes} (${formatSeconds(change.duration)})`,
      )
    case 'source': {
      const cuts = (change.cuts ?? []).map(stretch).join('; ')
      return arrow(
        change.was?.name ?? none,
        cuts === '' ? change.becomes.name : `${change.becomes.name} (${cuts})`,
      )
    }
    case 'cut':
      return arrow(stretch(change.was), stretch(change.becomes), `${String(change.number)}. `)
    case 'cuts': {
      const all = (cuts: readonly PackagedCut[]) =>
        cuts.length === 0 ? none : cuts.map(stretch).join('; ')
      return arrow(all(change.was), all(change.becomes))
    }
    case 'current': {
      const revision = (one: { revision: number; label?: string }) => {
        const number = t('assistant.property.revision', { revision: one.revision })
        return one.label === undefined ? number : `${number} - ${one.label}`
      }
      return arrow(
        change.was === undefined ? none : revision(change.was),
        revision(change.becomes),
        `${labelOf(vocabulary.version_roles, change.role)}: `,
      )
    }
  }
}

/** A vibe in the profile's words, its lines one after another. */
function vibeText(config: ProfileConfig, vibe: Vibe): string {
  const axes = config.vibe
  return [
    vibe.mood === undefined ? undefined : labelOf(axes?.moods ?? [], vibe.mood),
    vibe.character === undefined ? undefined : labelOf(axes?.characters ?? [], vibe.character),
    vibe.complexity === undefined ? undefined : labelOf(axes?.complexities ?? [], vibe.complexity),
  ]
    .filter((one) => one !== undefined)
    .join(' · ')
}
