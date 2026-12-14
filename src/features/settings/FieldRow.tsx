import type { ReactNode } from 'react'

// A setting's row and a choice's words, as the Files settings lay them out.

/** A choice and the line that says what it does. */
export function Choice({ label, hint }: { label: string; hint: string }) {
  return (
    <span className="flex flex-col">
      <span className="text-sm text-text">{label}</span>
      <span className="text-xs text-dim">{hint}</span>
    </span>
  )
}

export function Row({
  label,
  wide = false,
  children,
}: {
  label: string
  wide?: boolean
  children: ReactNode
}) {
  // A row, not a `<label>`: the control names itself, and a label around a
  // group of chips would forward a click on its words to the first chip.
  return (
    <div className="flex flex-wrap items-center gap-2 text-sm">
      <span aria-hidden className="w-40 shrink-0 text-dim">
        {label}
      </span>
      <div className={wide ? 'min-w-64 flex-1' : undefined}>{children}</div>
    </div>
  )
}
