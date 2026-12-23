import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Dna, Plus, Star } from 'lucide-react'
import type { CompositionPart, DnaPhrase, LinePick, StyleBrick, StyleType } from '@/lib/api/types'
import { brickMatches } from '@/lib/phrases'
import { offersOf, says, shelved, type Offer } from '@/lib/styleLine'
import { StyleIcon } from '@/lib/styleIcon'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'

interface Props {
  type: StyleType | undefined
  part: CompositionPart | undefined
  /** The dictionary's phrases of the block, in the order they are offered. */
  bricks: readonly StyleBrick[]
  dna: readonly DnaPhrase[]
  line: readonly LinePick[]
  onToggle: (pick: LinePick) => void
}

/** One block opened: its rule, its phrases - the channel's own first - and a
 *  phrase of one's own. */
export function BlockDetail({ type, part, bricks, dna, line, onToggle }: Props) {
  const { t } = useTranslation()
  const [query, setQuery] = useState('')
  const [onlyDna, setOnlyDna] = useState(false)
  const [onlyStarred, setOnlyStarred] = useState(false)
  const [own, setOwn] = useState('')
  if (part === undefined) return null
  const name = type === undefined ? part.type : sayLabel(type.label)

  const offers = offersOf(bricks, dna, part.type).filter(
    ({ text, brick, works }) =>
      (!onlyDna || works > 0) &&
      (!onlyStarred || brick?.favorite === true) &&
      (brick === null
        ? text.toLowerCase().includes(query.trim().toLowerCase())
        : brickMatches(brick, query)),
  )
  const shelves = shelved(offers, type?.families ?? [])
  const chip = ({ text, brick, works }: Offer) => (
    <Chip
      key={brick?.id ?? text}
      pressed={says(line, text)}
      onPressedChange={() => onToggle({ text, type_key: part.type })}
      variant={works > 0 ? 'soft' : 'outline'}
      count={works > 0 ? works : undefined}
      className="max-w-full font-mono"
      title={[
        sayLabel(brick?.explanation),
        brick?.when_to_use ?? '',
        works > 0 ? `${t('styleEditor.inDna')}, ${t('styleEditor.inSongs', { count: works })}` : '',
      ]
        .filter((one) => one !== '')
        .join(' · ')}
    >
      {brick?.favorite === true && (
        <Star aria-hidden className="size-3 shrink-0 fill-current text-warn" />
      )}
      <span className="truncate">{text}</span>
    </Chip>
  )
  const nameOf = (shelf: string) => {
    if (shelf === 'dna') return t('styleEditor.dna')
    const family = type?.families?.find((one) => `family:${one.key}` === shelf)
    return family === undefined ? t('styleEditor.unfiled') : sayLabel(family.label)
  }
  const addOwn = () => {
    const text = own.trim()
    if (text === '' || says(line, text)) return
    onToggle({ text, type_key: part.type })
    setOwn('')
  }

  return (
    <section
      aria-label={name}
      className="flex flex-col gap-2.5 rounded-lg border border-line bg-raise p-3"
    >
      <header className="flex flex-wrap items-baseline gap-x-2">
        <h4 className="inline-flex items-center gap-1.5 text-sm font-semibold">
          <StyleIcon of={type} aria-hidden className="size-3.5 text-dim" />
          {name}
        </h4>
        {part.rule != null && <span className="text-xs text-dim">{sayLabel(part.rule)}</span>}
      </header>

      <div className="flex items-center gap-1.5">
        <Input
          className="min-w-0 flex-1"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t('styleEditor.find')}
          aria-label={t('styleEditor.find')}
        />
        <Button
          variant={onlyDna ? 'soft' : 'icon'}
          size="icon-sm"
          aria-pressed={onlyDna}
          aria-label={t('styleEditor.onlyDna')}
          title={t('styleEditor.onlyDna')}
          onClick={() => setOnlyDna(!onlyDna)}
        >
          <Dna aria-hidden />
        </Button>
        <Button
          variant={onlyStarred ? 'soft' : 'icon'}
          size="icon-sm"
          aria-pressed={onlyStarred}
          aria-label={t('styleEditor.onlyStarred')}
          title={t('styleEditor.onlyStarred')}
          onClick={() => setOnlyStarred(!onlyStarred)}
        >
          <Star aria-hidden />
        </Button>
      </div>

      {offers.length === 0 ? (
        <p className="text-sm text-dim">{t('styleEditor.nothingHere')}</p>
      ) : (
        shelves.map((shelf) =>
          // One heading over everything says nothing.
          shelves.length === 1 ? (
            <div key={shelf.key} className="flex flex-wrap gap-1.5">
              {shelf.offers.map(chip)}
            </div>
          ) : (
            <section key={shelf.key} aria-label={nameOf(shelf.key)} className="flex flex-col gap-1">
              <h5 className="caption">{nameOf(shelf.key)}</h5>
              <div className="flex flex-wrap gap-1.5">{shelf.offers.map(chip)}</div>
            </section>
          ),
        )
      )}

      <form
        className="flex gap-1.5 border-t border-line pt-2.5"
        onSubmit={(event) => {
          event.preventDefault()
          addOwn()
        }}
      >
        <Input
          className="min-w-0 flex-1"
          value={own}
          onChange={(event) => setOwn(event.target.value)}
          placeholder={t('styleEditor.own')}
          aria-label={t('styleEditor.own')}
        />
        <Button type="submit" variant="soft" disabled={own.trim() === '' || says(line, own)}>
          <Plus aria-hidden />
          {t('styleEditor.ownAdd')}
        </Button>
      </form>
    </section>
  )
}
