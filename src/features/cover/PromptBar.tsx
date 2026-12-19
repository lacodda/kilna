import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronDown, ChevronRight } from 'lucide-react'
import { sayCopyFailed } from '@/lib/copyFailure'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'

interface Props {
  /** The whole prompt, as it goes to the clipboard. */
  whole: string
  /** Its parts pasted as a message of their own - the title lettered apart. */
  apart?: { label: string; text: string }[]
  /** Whether the prompt is read below, block by block. */
  shown: boolean
  /** Absent where it always is: a prompt written by hand is its own words. */
  onShown?: (shown: boolean) => void
  /** The prompt went to the clipboard. */
  onCopied?: () => void
  /** Where it stands since it was copied, and what else is done with it. */
  children?: ReactNode
}

/**
 * The prompt of a picture as one line (v0.234): the copy, how it begins, and
 * the switch that lays it out below.
 *
 * Nobody reads a prompt of five thousand characters on its way to a
 * generator; it is copied. It stood open in the middle of the constructor all
 * the same, scrolling inside a panel that scrolled inside the column, and the
 * picture it was for was a thumbnail under it.
 */
export function PromptBar({ whole, apart = [], shown, onShown, onCopied, children }: Props) {
  const { t } = useTranslation()
  const copy = (text: string) => {
    navigator.clipboard.writeText(text).then(
      () => {
        onCopied?.()
        say.ok(t('cover.copied'))
      },
      () => sayCopyFailed(t),
    )
  }
  const empty = whole.trim() === ''
  return (
    <Panel className="flex shrink-0 flex-wrap items-center gap-2 p-2">
      <Button variant="primary" size="sm" disabled={empty} onClick={() => copy(whole)}>
        {t('cover.prompt.copyAll')}
      </Button>
      {apart.map((part) => (
        <Button
          key={part.label}
          variant="soft"
          size="sm"
          disabled={part.text.trim() === ''}
          onClick={() => copy(part.text)}
        >
          {t('cover.prompt.copy', { part: part.label })}
        </Button>
      ))}
      <Button
        variant="icon"
        size="sm"
        aria-expanded={shown}
        aria-label={shown ? t('cover.prompt.hide') : t('cover.prompt.show')}
        title={shown ? t('cover.prompt.hide') : t('cover.prompt.show')}
        disabled={onShown === undefined}
        onClick={() => onShown?.(!shown)}
        className="min-w-32 flex-1 justify-start gap-1 px-1 font-normal"
      >
        {shown ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />}
        <span className="min-w-0 truncate font-mono text-xs text-dim">
          {empty ? t('cover.prompt.empty') : whole.trimStart().split('\n', 1)[0]}
        </span>
      </Button>
      {children}
    </Panel>
  )
}
