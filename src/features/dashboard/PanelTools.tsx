import { useTranslation } from 'react-i18next'
import { ArrowDown, ArrowUp, Columns2, X, type LucideIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { ReorderGrip } from '@/components/ui/reorderable-list'
import type { PanelTools as Tools } from '@/features/dashboard/panelFrame'

/** The handle a panel is dragged by, at the start of its caption. */
export function PanelGrip({ tools }: { tools: Tools }) {
  const { t } = useTranslation()
  return <ReorderGrip {...tools.grip} title={t('dashboard.drag')} />
}

/** The buttons at the end of a panel's caption: up, down, half the width, away. */
export function PanelButtons({ tools }: { tools: Tools }) {
  const { t } = useTranslation()
  const { name } = tools
  return (
    <span className="-my-1 flex shrink-0 items-center">
      <Tool
        icon={ArrowUp}
        label={t('dashboard.up', { name })}
        off={tools.first}
        onPress={() => tools.onStep(-1)}
      />
      <Tool
        icon={ArrowDown}
        label={t('dashboard.down', { name })}
        off={tools.last}
        onPress={() => tools.onStep(1)}
      />
      {tools.half !== undefined && (
        <Tool
          icon={Columns2}
          label={t('dashboard.half', { name })}
          pressed={tools.half.on}
          onPress={tools.half.onToggle}
        />
      )}
      <Tool icon={X} label={t('dashboard.remove', { name })} onPress={tools.onRemove} />
    </span>
  )
}

function Tool({
  icon: Icon,
  label,
  off = false,
  pressed,
  onPress,
}: {
  icon: LucideIcon
  label: string
  /** Nothing to do from here. The button stays where the focus is: disabled,
   *  the last press of "up" would drop the keyboard to the page. */
  off?: boolean
  pressed?: boolean
  onPress: () => void
}) {
  return (
    <Button
      variant="icon"
      size="icon-sm"
      title={label}
      aria-label={label}
      aria-pressed={pressed}
      aria-disabled={off || undefined}
      onClick={() => {
        if (!off) onPress()
      }}
    >
      <Icon aria-hidden className={cn(pressed === true && 'text-accent', off && 'opacity-40')} />
    </Button>
  )
}
