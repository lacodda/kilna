import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Trash2, X } from 'lucide-react'
import { bringBackToDna, takeOutOfDna } from '@/lib/api/styles'
import type { ChannelDna, Composition, LinePick, StyleType } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { says } from '@/lib/styleLine'
import { StyleIcon } from '@/lib/styleIcon'
import { say } from '@/lib/toast'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'

interface Props {
  composition: Composition
  types: readonly StyleType[]
  dna: ChannelDna
  line: readonly LinePick[]
  onToggle: (pick: LinePick) => void
}

/**
 * What the channel sounds like, by block, with how many of its songs say each
 * phrase - and the basket of the ones that are the channel no more. Gathered
 * by itself: the only thing kept by hand is what was taken out.
 */
export function DnaPanel({ composition, types, dna, line, onToggle }: Props) {
  const { t } = useTranslation()
  const [basket, setBasket] = useState(false)

  const back = useAppMutation({
    mutationFn: (phrase: string) => bringBackToDna(composition.key, [phrase]),
    failure: 'styleEditor.dnaFailed',
    refresh: [keys.styleLines],
  })
  const out = useAppMutation({
    mutationFn: (phrase: string) => takeOutOfDna(composition.key, [phrase]),
    failure: 'styleEditor.dnaFailed',
    refresh: [keys.styleLines],
    // With the way back on it, as every change of the space has.
    onSuccess: (_, phrase) => say.ok(t('styleEditor.wentOut', { phrase })),
  })

  const groups = [
    ...composition.parts.map((part) => ({
      key: part.type,
      type: types.find((one) => one.key === part.type),
      items: dna.phrases.filter((one) => one.type_key === part.type),
    })),
    {
      key: '',
      type: undefined,
      items: dna.phrases.filter((one) => one.type_key === undefined),
    },
  ].filter((group) => group.items.length > 0)

  if (dna.works === 0 && dna.out.length === 0) {
    return <p className="text-sm text-dim">{t('styleEditor.dnaNone')}</p>
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-start gap-2">
        <p className="min-w-0 flex-1 text-xs text-dim">
          {t('styleEditor.dnaFrom', { count: dna.works })}
        </p>
        <Button
          variant={basket ? 'soft' : 'ghost'}
          size="sm"
          className="shrink-0"
          aria-pressed={basket}
          onClick={() => setBasket(!basket)}
        >
          <Trash2 aria-hidden />
          {t('styleEditor.basket', { count: dna.out.length })}
        </Button>
      </div>

      {basket && (
        <div className="flex flex-col gap-2 rounded-lg border border-dashed border-line-2 p-3">
          <p className="text-xs text-dim">{t('styleEditor.basketHint')}</p>
          {dna.out.length === 0 ? (
            <p className="text-sm text-faint">{t('styleEditor.basketEmpty')}</p>
          ) : (
            <ul className="flex flex-wrap gap-1.5">
              {dna.out.map((one) => (
                <li key={one.key}>
                  <Chip
                    pressed={false}
                    disabled={back.isPending}
                    onPressedChange={() => back.mutate(one.phrase)}
                    className="font-mono line-through"
                    aria-label={t('styleEditor.bringBack', { phrase: one.phrase })}
                    title={t('styleEditor.bringBack', { phrase: one.phrase })}
                  >
                    {one.phrase}
                  </Chip>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      {groups.map(({ key, type, items }) => {
        const name =
          key === '' ? t('styleEditor.noBlock') : type === undefined ? key : sayLabel(type.label)
        return (
          <section key={key} aria-label={name} className="flex flex-col gap-1.5">
            <h4 className="flex items-center gap-1.5 text-xs text-dim">
              <StyleIcon of={type} aria-hidden className="size-3.5" />
              {name} · {items.length}
            </h4>
            <ul className="flex flex-wrap gap-x-2 gap-y-1.5">
              {items.map((one) => (
                <li key={one.key} className="inline-flex max-w-full items-center">
                  <Chip
                    pressed={says(line, one.phrase)}
                    onPressedChange={() =>
                      onToggle({
                        text: one.phrase,
                        ...(one.type_key === undefined ? {} : { type_key: one.type_key }),
                      })
                    }
                    count={one.works}
                    className="max-w-full font-mono"
                    title={t('styleEditor.inSongs', { count: one.works })}
                  >
                    <span className="truncate">{one.phrase}</span>
                  </Chip>
                  <Button
                    variant="icon"
                    size="icon-xs"
                    aria-label={t('styleEditor.takeOutOf', { phrase: one.phrase })}
                    title={t('styleEditor.takeOut')}
                    disabled={out.isPending}
                    onClick={() => out.mutate(one.phrase)}
                  >
                    <X aria-hidden />
                  </Button>
                </li>
              ))}
            </ul>
          </section>
        )
      })}
    </div>
  )
}
