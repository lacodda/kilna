import { useTranslation } from 'react-i18next'
import type { LinePhrase, WrittenLine } from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'

interface Row {
  key: string
  text: string
  /** The generator refuses the line for it. */
  bad: boolean
  /** The phrase the dictionary could keep. */
  add?: LinePhrase
}

interface Props {
  written: WrittenLine
  /** How many characters past what the generator reads. */
  over: number
  nameOf: (typeKey: string) => string
  /** Keep a phrase in the dictionary. */
  onAdd: (phrase: LinePhrase) => void
}

/**
 * What the line would be refused for, or would be better without: an
 * artist's name first, since it costs the takes, then the length, the blocks
 * and the phrases the dictionary lacks. Said, never forbidden - a style
 * without a bass is a choice.
 */
export function LineWarnings({ written, over, nameOf, onAdd }: Props) {
  const { t } = useTranslation()
  const { phrases, problems } = written
  const rows: Row[] = [
    ...phrases.flatMap(({ text, artist }) =>
      artist === undefined
        ? []
        : [
            {
              key: `artist:${text}`,
              bad: artist.sure,
              text: t(artist.sure ? 'styleEditor.artist' : 'styleEditor.artistMaybe', {
                phrase: text,
                name: artist.said,
              }),
            },
          ],
    ),
    ...(over > 0
      ? [{ key: 'long', bad: true, text: t('styleEditor.tooLong', { count: over }) }]
      : []),
    ...problems.map(({ type_key, picked, min, max }) => ({
      key: `block:${type_key}`,
      bad: false,
      text:
        picked < min
          ? t('styleEditor.needs', { block: nameOf(type_key), min, count: picked })
          : t('styleEditor.tooMany', { block: nameOf(type_key), max, count: picked }),
    })),
    ...phrases
      .filter(({ brick_id, artist }) => brick_id === undefined && artist?.sure !== true)
      .map((phrase) => ({
        key: `unknown:${phrase.key}`,
        bad: false,
        text: t('styleEditor.unknown', { phrase: phrase.text }),
        add: phrase,
      })),
  ]
  if (rows.length === 0) return null

  return (
    <ul
      aria-label={t('styleEditor.warnings')}
      className="flex max-h-28 flex-col gap-0.5 overflow-y-auto rounded-md border border-warn/50 px-2.5 py-1.5 text-xs"
    >
      {rows.map((row) => (
        <li
          key={row.key}
          className={cn('flex items-center gap-2', row.bad ? 'text-bad' : 'text-warn')}
        >
          <span className="min-w-0 flex-1">{row.text}</span>
          {row.add !== undefined && <KeepPhrase phrase={row.add} onAdd={onAdd} />}
        </li>
      ))}
    </ul>
  )
}

function KeepPhrase({
  phrase,
  onAdd,
}: {
  phrase: LinePhrase
  onAdd: (phrase: LinePhrase) => void
}) {
  const { t } = useTranslation()
  return (
    <Button
      variant="ghost"
      size="xs"
      aria-label={t('phrases.addByHandOf', { phrase: phrase.text })}
      onClick={() => onAdd(phrase)}
    >
      {t('phrases.addByHand')}
    </Button>
  )
}
