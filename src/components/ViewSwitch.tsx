import type { LucideIcon } from 'lucide-react'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

export interface ViewChoice<View extends string> {
  value: View
  /** Read out, and shown over the icon. */
  label: string
  icon: LucideIcon
}

/**
 * How a list is drawn: icons side by side, one of them on (v1.19). One control
 * for every screen that shows the same things in more than one way, so the
 * choice looks and is pressed alike everywhere.
 */
export function ViewSwitch<View extends string>({
  label,
  value,
  choices,
  onChange,
  className,
}: {
  /** What is being chosen, for a screen reader. */
  label: string
  value: View
  choices: readonly ViewChoice<View>[]
  onChange: (view: View) => void
  className?: string
}) {
  return (
    <SegmentedControl
      aria-label={label}
      value={value}
      onValueChange={(next) => {
        const chosen = choices.find((choice) => choice.value === next)
        if (chosen !== undefined) onChange(chosen.value)
      }}
      className={className}
    >
      {choices.map(({ value: view, label: name, icon: Icon }) => (
        <Segment key={view} value={view} aria-label={name} className="px-2">
          <span title={name} className="flex">
            <Icon aria-hidden className="size-3.5" />
          </span>
        </Segment>
      ))}
    </SegmentedControl>
  )
}
