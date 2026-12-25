import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Check as CheckIcon, ListChecks, type LucideIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Menu,
  MenuCheckboxIndicator,
  MenuCheckboxItem,
  MenuPopup,
  MenuTrigger,
} from '@/components/ui/menu'

/** One of the readings of a text the bar holds: the register, the phrases of
 *  the dictionary, the stresses, the syllables, the repeated words, the notes. */
export interface Check {
  key: string
  icon: LucideIcon
  label: string
  /** What it shows, for whoever holds the pointer over it. */
  hint: string
  /** How many it found: what the bar says while it is closed. */
  count: number
  /** What it found, drawn under the bar while it is open. None for one that
   *  is drawn in the text or beside it alone. */
  body?: ReactNode
}

const KEPT = 'kilna.versions.checks'
/** Open until it is closed: a note is written to be seen. What is kept of it
 *  is that it was closed. */
const OPEN_FIRST: ReadonlySet<string> = new Set(['notes'])

function readKept(): Set<string> {
  try {
    const raw = localStorage.getItem(KEPT)
    const parsed: unknown = raw === null ? [] : JSON.parse(raw)
    return new Set(Array.isArray(parsed) ? parsed.filter((key) => typeof key === 'string') : [])
  } catch {
    // Storage unavailable or a slot written by something else: as at first.
    return new Set()
  }
}

function keep(kept: Set<string>): void {
  try {
    localStorage.setItem(KEPT, JSON.stringify([...kept]))
  } catch {
    // The choice is lost on the next opening, and nothing else is.
  }
}

/** Which checks are open, a choice kept for every text after. */
export function useOpenChecks(): {
  isOpen: (key: string) => boolean
  toggle: (key: string) => void
} {
  // The keys turned away from what they start as.
  const [turned, setTurned] = useState(readKept)
  return {
    isOpen: (key) => turned.has(key) !== OPEN_FIRST.has(key),
    toggle: (key) =>
      setTurned((before) => {
        const next = new Set(before)
        if (next.has(key)) next.delete(key)
        else next.add(key)
        keep(next)
        return next
      }),
  }
}

/**
 * The checks of a text, in the bar beside the ways of reading it (v1.38): each
 * an icon with how many it found, opened by a press.
 *
 * They had a line of their own under the bar, and before that (v0.199) a strip
 * each, drawn open: a song with 31 terms of the register and 13 stresses to
 * answer started its first line at 700 pixels of 800. The words they are about
 * are marked in the text itself, so a closed check loses the place of nothing -
 * only the list of it.
 */
export function CheckButtons({
  checks,
  isOpen,
  onToggle,
}: {
  checks: readonly Check[]
  isOpen: (key: string) => boolean
  onToggle: (key: string) => void
}) {
  return checks.map(({ key, icon: Icon, label, hint, count }) => {
    const open = isOpen(key)
    return (
      <Button
        key={key}
        variant={open ? 'soft' : 'icon'}
        size="sm"
        className="shrink-0 gap-1 px-1.5"
        title={`${label} - ${hint}`}
        aria-label={count === 0 ? label : `${label} ${count}`}
        aria-expanded={open}
        aria-controls={`check-${key}`}
        onClick={() => onToggle(key)}
      >
        <Icon aria-hidden />
        {count > 0 && <span className="font-mono tabular-nums">{count}</span>}
      </Button>
    )
  })
}

/**
 * The same checks behind one mark (v1.38), where another text beside this one
 * leaves the bar no room for five: how many they found together, and a menu to
 * open and close each.
 */
export function CheckMenu({
  checks,
  isOpen,
  onToggle,
}: {
  checks: readonly Check[]
  isOpen: (key: string) => boolean
  onToggle: (key: string) => void
}) {
  const { t } = useTranslation()
  const found = checks.reduce((sum, check) => sum + check.count, 0)
  const on = checks.some((check) => check.body !== undefined && isOpen(check.key))
  const name = t('versions.checks')
  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            variant={on ? 'soft' : 'icon'}
            size="sm"
            className="shrink-0 gap-1 px-1.5"
            title={name}
            aria-label={found === 0 ? name : `${name} ${String(found)}`}
          />
        }
      >
        <ListChecks aria-hidden />
        {found > 0 && <span className="font-mono tabular-nums">{found}</span>}
      </MenuTrigger>
      <MenuPopup align="end">
        {checks.map(({ key, icon: Icon, label, hint, count }) => (
          <MenuCheckboxItem
            key={key}
            checked={isOpen(key)}
            closeOnClick={false}
            title={hint}
            onCheckedChange={() => onToggle(key)}
          >
            <Icon aria-hidden />
            <span>{label}</span>
            <span className="ml-auto pl-4 font-mono text-xs text-faint">
              {count > 0 ? count : ''}
            </span>
            <MenuCheckboxIndicator keepMounted className="data-unchecked:invisible">
              <CheckIcon aria-hidden />
            </MenuCheckboxIndicator>
          </MenuCheckboxItem>
        ))}
      </MenuPopup>
    </Menu>
  )
}

/** What the open checks found, under the bar. */
export function CheckStrips({
  checks,
  isOpen,
}: {
  checks: readonly Check[]
  isOpen: (key: string) => boolean
}) {
  return checks
    .filter((check) => check.body !== undefined && isOpen(check.key))
    .map((check) => (
      <div key={check.key} id={`check-${check.key}`} className="shrink-0">
        {check.body}
      </div>
    ))
}
