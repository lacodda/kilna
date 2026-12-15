import { useState, type ReactNode } from 'react'
import { ChevronDown } from 'lucide-react'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'

/** One of the readings of a text the bar holds: the register, the phrases of
 *  the dictionary, the stresses, the repeated words. */
export interface Check {
  key: string
  label: string
  /** How many it found: what the bar says while it is closed. */
  count: number
  /** What it found, drawn under the bar while it is open. */
  body: ReactNode
}

const KEPT = 'kilna.versions.checks'

function readOpen(): Set<string> {
  try {
    const raw = localStorage.getItem(KEPT)
    const parsed: unknown = raw === null ? [] : JSON.parse(raw)
    return new Set(Array.isArray(parsed) ? parsed.filter((key) => typeof key === 'string') : [])
  } catch {
    // Storage unavailable or a slot written by something else: all closed.
    return new Set()
  }
}

function keepOpen(open: Set<string>): void {
  try {
    localStorage.setItem(KEPT, JSON.stringify([...open]))
  } catch {
    // The choice is lost on the next opening, and nothing else is.
  }
}

/**
 * What the checks of a text found, on one line above it (v0.199): each check
 * a button with its count, opened under the bar by a press, and the choice
 * kept for every text after.
 *
 * Each check had a strip of its own, every chip drawn and wrapped: a song with
 * 31 terms of the register and 13 stresses to answer started its first line at
 * 700 pixels of 800. The words they are about are marked in the text itself,
 * so a closed check loses the place of nothing - only the list of it.
 */
export function ChecksBar({ checks }: { checks: readonly Check[] }) {
  const [open, setOpen] = useState(readOpen)
  if (checks.length === 0) return null

  const toggle = (key: string) =>
    setOpen((before) => {
      const next = new Set(before)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      keepOpen(next)
      return next
    })

  return (
    <div className="shrink-0">
      <div className="flex items-center gap-1 overflow-x-auto border-b border-line px-2.5 py-1">
        {checks.map((check) => {
          const shown = open.has(check.key)
          return (
            <Button
              key={check.key}
              variant={shown ? 'soft' : 'ghost'}
              size="xs"
              className="shrink-0"
              aria-expanded={shown}
              aria-controls={`check-${check.key}`}
              onClick={() => toggle(check.key)}
            >
              {check.label}
              <span className="font-mono text-faint tabular-nums">{check.count}</span>
              <ChevronDown
                aria-hidden
                className={cn('size-3 opacity-70 transition-transform', shown && 'rotate-180')}
              />
            </Button>
          )
        })}
      </div>
      {checks
        .filter((check) => open.has(check.key))
        .map((check) => (
          <div key={check.key} id={`check-${check.key}`}>
            {check.body}
          </div>
        ))}
    </div>
  )
}
