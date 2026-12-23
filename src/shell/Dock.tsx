import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from 'react'
import { useTranslation } from 'react-i18next'
import { Maximize2, Minimize2, X, type LucideIcon } from 'lucide-react'
import {
  DOCK_WIDTH,
  closeDock,
  heldWidth,
  layDock,
  liesOver,
  openTool,
  spreadDock,
  useDock,
  widenDock,
} from '@/lib/dock'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

export interface DockTool {
  key: string
  label: string
  icon: LucideIcon
  body: ReactNode
  /** Whether it has enough to show to take the whole screen (v1.31). */
  spreads?: boolean
}

/** One press of an arrow on the edge. */
const STEP = 24

/**
 * The screen and, at its right, the dock (v1.29, ADR 0186): the place of the
 * tools that belong to no screen. It takes its width from the screen rather
 * than covering it, so what the tool is about stays in reach; where the
 * window has no room for both it lies over the screen's edge.
 *
 * A tool opened once stays drawn while another is shown or the dock is put
 * away: a question half typed is there when it comes back.
 */
export function Dock({ tools, children }: { tools: DockTool[]; children: ReactNode }) {
  const { t } = useTranslation()
  const dock = useDock()
  const area = useRef<HTMLDivElement>(null)
  const panel = useRef<HTMLElement>(null)
  // While the edge is dragged; kept once it is let go.
  const [dragged, setDragged] = useState<number | null>(null)
  const width = dragged ?? dock.width

  // A tool of a newer kilna, or none yet: the first one.
  const shown = tools.find((tool) => tool.key === dock.tool) ?? tools[0]
  const open = dock.open && shown !== undefined
  const wide = open && dock.wide && shown.spreads === true

  const [drawn, setDrawn] = useState<ReadonlySet<string>>(new Set())
  if (open && !drawn.has(shown.key)) setDrawn(new Set([...drawn, shown.key]))

  useLayoutEffect(() => {
    const box = area.current
    if (box === null) return
    const measure = () => layDock(liesOver(box.clientWidth, width))
    measure()
    const watch = new ResizeObserver(measure)
    watch.observe(box)
    return () => watch.disconnect()
  }, [width])

  // Opened by the person, it is written in at once; put away, the hand is
  // back where it was. Not at the start: a dock left open is only there.
  const from = useRef<HTMLElement | null>(null)
  const was = useRef(open)
  useEffect(() => {
    if (was.current === open) return
    was.current = open
    if (open) {
      from.current = document.activeElement instanceof HTMLElement ? document.activeElement : null
      const field = panel.current?.querySelector<HTMLElement>('textarea:not([disabled])')
      ;(field ?? panel.current)?.focus()
    } else {
      const now = document.activeElement
      const lost = now === null || now === document.body || panel.current?.contains(now) === true
      if (lost && from.current?.isConnected === true) from.current.focus()
      from.current = null
    }
  }, [open])

  return (
    <div ref={area} className="relative flex min-h-0 min-w-0 flex-1">
      {/* Under a tool spread over it the screen stays as it was, out of reach. */}
      <div className="contents" inert={wide}>
        {children}
      </div>
      {drawn.size > 0 && (
        <aside
          ref={panel}
          tabIndex={-1}
          hidden={!open}
          aria-label={shown?.label}
          data-dock={wide ? 'wide' : dock.over ? 'over' : 'beside'}
          style={wide ? undefined : { width }}
          onKeyDown={(event) => {
            if (event.key !== 'Escape' || event.defaultPrevented) return
            if (wide) spreadDock(false)
            else if (dock.over) closeDock()
          }}
          className={cn(
            'flex min-h-0 shrink-0 flex-col border-l border-line bg-bg outline-none print:hidden [&[hidden]]:hidden',
            wide
              ? 'absolute inset-0 z-20'
              : dock.over
                ? 'absolute inset-y-0 right-0 z-20 max-w-[calc(100%-3rem)] shadow-float'
                : 'relative',
          )}
        >
          {!wide && (
            <Edge
              width={width}
              onDrag={(next) => setDragged(heldWidth(next))}
              onKeep={(next) => {
                setDragged(null)
                widenDock(next)
              }}
            />
          )}
          <div className="flex shrink-0 items-center gap-2 border-b border-line py-1.5 pr-2 pl-4">
            {tools.length > 1 ? (
              <SegmentedControl
                aria-label={t('dock.tools')}
                value={shown?.key}
                onValueChange={openTool}
              >
                {tools.map(({ key, label, icon: Icon }) => (
                  <Segment key={key} value={key}>
                    <Icon aria-hidden />
                    {label}
                  </Segment>
                ))}
              </SegmentedControl>
            ) : (
              <h2 className="text-sm font-semibold">{shown?.label}</h2>
            )}
            {shown?.spreads === true && (
              <Button
                variant="icon"
                size="icon-sm"
                className="ml-auto"
                aria-label={t(wide ? 'dock.narrow' : 'dock.widen')}
                title={t(wide ? 'dock.narrow' : 'dock.widen')}
                onClick={() => spreadDock(!wide)}
              >
                {wide ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
              </Button>
            )}
            <Button
              variant="icon"
              size="icon-sm"
              className={shown?.spreads === true ? undefined : 'ml-auto'}
              aria-label={t('dock.close')}
              title={t('dock.close')}
              onClick={closeDock}
            >
              <X aria-hidden />
            </Button>
          </div>
          {tools
            .filter((tool) => drawn.has(tool.key))
            .map((tool) => (
              <div
                key={tool.key}
                hidden={tool.key !== shown?.key}
                className="flex min-h-0 flex-1 flex-col p-4 pt-3 [&[hidden]]:hidden"
              >
                {tool.body}
              </div>
            ))}
        </aside>
      )}
    </div>
  )
}

/** The dock's left edge: dragged, moved by the arrows, set back by a double
 *  press. */
function Edge({
  width,
  onDrag,
  onKeep,
}: {
  width: number
  onDrag: (width: number) => void
  onKeep: (width: number) => void
}) {
  const { t } = useTranslation()
  const origin = useRef<{ x: number; width: number } | null>(null)

  const at = (event: PointerEvent): number | null =>
    origin.current === null ? null : origin.current.width + origin.current.x - event.clientX
  const end = (event: PointerEvent) => {
    const next = at(event)
    origin.current = null
    // A press that went nowhere is half of a double one.
    if (next !== null) onKeep(next)
  }
  const press = (event: KeyboardEvent) => {
    const by = event.key === 'ArrowLeft' ? STEP : event.key === 'ArrowRight' ? -STEP : 0
    if (by === 0) return
    event.preventDefault()
    onKeep(width + by)
  }

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t('dock.resize')}
      aria-valuenow={width}
      aria-valuemin={DOCK_WIDTH.least}
      aria-valuemax={DOCK_WIDTH.most}
      title={t('dock.resizeHint')}
      tabIndex={0}
      onPointerDown={(event) => {
        if (event.button !== 0) return
        event.preventDefault()
        origin.current = { x: event.clientX, width }
        event.currentTarget.setPointerCapture(event.pointerId)
      }}
      onPointerMove={(event) => {
        const next = at(event)
        if (next !== null) onDrag(next)
      }}
      onPointerUp={end}
      onPointerCancel={end}
      onDoubleClick={() => onKeep(DOCK_WIDTH.usual)}
      onKeyDown={press}
      className="absolute inset-y-0 -left-1 z-10 w-2 cursor-col-resize touch-none outline-none select-none after:absolute after:inset-y-0 after:left-1 after:w-px after:transition-colors hover:after:bg-accent focus-visible:after:bg-accent active:after:bg-accent"
    />
  )
}
