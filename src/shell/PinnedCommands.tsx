import { useTranslation } from 'react-i18next'
import { ArrowLeft, ArrowRight, PinOff } from 'lucide-react'
import { swapPinned, togglePinned, usePinned } from '@/lib/pinned'
import { Button } from '@/components/ui/button'
import { useCommandList } from '@/components/ui/commands'
import { RowContextMenu, type RowAction } from '@/components/RowMenu'

/**
 * The commands pinned from the palette, as buttons in the title bar (v1.30):
 * one press each, on any screen. A right click moves one or lets it go.
 */
export function PinnedCommands() {
  const { t } = useTranslation()
  const pinned = usePinned()
  const commands = useCommandList()
  const shown = pinned.flatMap(
    (id) => commands.find((one) => one.id === id && one.run !== undefined) ?? [],
  )
  if (shown.length === 0) return null

  return (
    <div role="group" aria-label={t('pinned.label')} className="flex shrink-0 items-center gap-0.5">
      {shown.map((command, at) => {
        const before = shown[at - 1]
        const after = shown[at + 1]
        const actions: RowAction[] = [
          ...(before === undefined
            ? []
            : [
                {
                  key: 'left',
                  label: t('pinned.left'),
                  icon: ArrowLeft,
                  onSelect: () => swapPinned(command.id, before.id),
                },
              ]),
          ...(after === undefined
            ? []
            : [
                {
                  key: 'right',
                  label: t('pinned.right'),
                  icon: ArrowRight,
                  onSelect: () => swapPinned(command.id, after.id),
                },
              ]),
          {
            key: 'unpin',
            label: t('pinned.unpin'),
            icon: PinOff,
            onSelect: () => void togglePinned(command.id),
          },
        ]
        return (
          <RowContextMenu
            key={command.id}
            actions={actions}
            render={
              <Button
                variant="icon"
                size="icon-sm"
                aria-label={command.label}
                title={command.label}
                onClick={() => command.run?.()}
              />
            }
          >
            {command.icon ?? <span aria-hidden>{command.label.slice(0, 1)}</span>}
          </RowContextMenu>
        )
      })}
    </div>
  )
}
