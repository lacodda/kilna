import { useRef } from 'react'
import { Checkbox } from '@/components/ui/checkbox'

/**
 * The box that ticks a row of a list, or a tile. A press with Shift takes
 * everything between it and the last one ticked: the box reports a change and
 * not the click behind it, so the click hands its Shift over first.
 */
export function RowTick({
  label,
  checked,
  onToggle,
}: {
  /** Named by what it ticks: the list knows its rows' names. */
  label: string
  checked: boolean
  onToggle: (extend: boolean) => void
}) {
  const extending = useRef(false)
  return (
    <Checkbox
      checked={checked}
      onClick={(event) => {
        extending.current = event.shiftKey
      }}
      onCheckedChange={() => {
        onToggle(extending.current)
        // Spent: a tick by keyboard has no click to set it, and must not
        // inherit the last one's Shift.
        extending.current = false
      }}
      aria-label={label}
    />
  )
}
