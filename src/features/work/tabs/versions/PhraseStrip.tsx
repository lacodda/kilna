import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import {
  AlertTriangle,
  BookPlus,
  EqualApproximately,
  EyeOff,
  Replace,
  Sparkles,
} from 'lucide-react'
import type { Composition, TextCheck } from '@/lib/api/types'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'
import { AddPhraseDialog } from '@/features/styles/AddPhraseDialog'
import { useExplainPhrases } from '@/features/styles/useExplainPhrases'
import { usePhrasesAside } from '@/features/styles/usePhrasesAside'

interface Props {
  check: TextCheck
  composition: Composition
  /** Write the dictionary's phrase over the unknown one, wherever the text
   *  says it. */
  onReplace: (unknown: number, phrase: string) => void
}

/**
 * What the dictionary says of a style text (v0.94), under its toolbar: the
 * phrases it knows - each with what it means, a hover away - and the tags it
 * does not, each one press from the dictionary: kept by hand, or explained
 * by the assistant. "Explain all" sends every unknown tag at once.
 *
 * One close to a phrase of the dictionary says so (v0.241), and a press
 * writes that phrase instead. One that is no phrase for the dictionary is
 * set aside, and no text calls it unknown again.
 *
 * A known phrase of a set switched off since it was written in is marked
 * (v0.175): the text still says it, and no picker offers it any more.
 */
export function PhraseStrip({ check, composition, onReplace }: Props) {
  const { t } = useTranslation()
  const types = styleTypesOf(useProfile().config)
  const explain = useExplainPhrases(composition.key)
  const [adding, setAdding] = useState<string | null>(null)
  const { setAside, pending } = usePhrasesAside(composition.key)

  if (check.phrases.length === 0 && check.unknown.length === 0) return null
  const typeLabel = (key: string) => {
    const type = types.find((one) => one.key === key)
    return type === undefined ? key : sayLabel(type.label)
  }

  return (
    <div className="flex shrink-0 flex-col gap-1 border-b border-line px-3 py-1.5 text-xs text-dim">
      {check.phrases.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="mr-1 font-medium">
            {t('phrases.known', { count: check.phrases.length })}
          </span>
          {check.phrases.map((hit) => {
            const off =
              hit.set_off === undefined ? '' : t('phrases.setOff', { set: sayLabel(hit.set_off) })
            return (
              <span
                key={hit.brick_id}
                title={[off, typeLabel(hit.type_key), sayLabel(hit.explanation), hit.when ?? '']
                  .filter((part) => part !== '')
                  .join(' · ')}
                className={cn(
                  'phrase-known inline-flex items-center gap-1 rounded-sm px-1.5 py-px font-mono',
                  off !== '' && 'text-warn',
                )}
              >
                {off !== '' && (
                  <AlertTriangle aria-label={off} role="img" className="size-3 shrink-0" />
                )}
                {hit.phrase}
                {hit.count > 1 && <span className="ml-1 tabular-nums">×{hit.count}</span>}
              </span>
            )
          })}
        </div>
      )}
      {check.unknown.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="mr-1 font-medium text-warn">
            {t('phrases.unknown', { count: check.unknown.length })}
          </span>
          {check.unknown.map((unknown, index) => (
            <Menu key={unknown.phrase}>
              <MenuTrigger
                render={
                  <Button
                    variant="ghost"
                    size="xs"
                    className="phrase-unknown-chip font-mono"
                    title={
                      unknown.like === undefined
                        ? t('phrases.unknownHint')
                        : t('phrases.likeHint', { phrase: unknown.like.phrase })
                    }
                  />
                }
              >
                {unknown.phrase}
                {unknown.like !== undefined && <EqualApproximately aria-hidden />}
              </MenuTrigger>
              <MenuPopup align="start">
                {unknown.like !== undefined && (
                  <MenuAction
                    icon={Replace}
                    onClick={() => onReplace(index, unknown.like?.phrase ?? '')}
                  >
                    {t('phrases.replaceWith', { phrase: unknown.like.phrase })}
                  </MenuAction>
                )}
                <MenuAction icon={BookPlus} onClick={() => setAdding(unknown.phrase)}>
                  {t('phrases.addByHand')}
                </MenuAction>
                {explain.label !== undefined && (
                  <MenuAction
                    icon={Sparkles}
                    disabled={explain.pending}
                    onClick={() =>
                      explain.explain([{ phrase: unknown.phrase, count: unknown.count }])
                    }
                  >
                    {explain.label}
                  </MenuAction>
                )}
                <MenuAction
                  icon={EyeOff}
                  disabled={pending}
                  onClick={() => setAside([unknown.phrase])}
                >
                  {t('phrases.setAside')}
                </MenuAction>
              </MenuPopup>
            </Menu>
          ))}
          {explain.label !== undefined && check.unknown.length > 1 && (
            <Button
              variant="soft"
              size="xs"
              disabled={explain.pending}
              onClick={() =>
                explain.explain(
                  check.unknown.map((one) => ({ phrase: one.phrase, count: one.count })),
                )
              }
            >
              <Sparkles aria-hidden />
              {t('phrases.explainAll', { label: explain.label })}
            </Button>
          )}
        </div>
      )}
      {adding !== null && (
        <AddPhraseDialog
          open
          onOpenChange={(open) => {
            if (!open) setAdding(null)
          }}
          composition={composition}
          phrase={adding}
        />
      )}
    </div>
  )
}
