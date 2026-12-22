import type { PanelPlacement, ProfileConfig } from '@/lib/api/types'

/*
 * The dashboard as panels (v1.19, ADR 0178): which stand in its two columns,
 * in what order, and how each draws its works.
 *
 * Laid out by the profile (`config.dashboard`), as a work's overview is
 * (`lib/overview`), and read the same way: a column that was never laid out is
 * the one kilna ships, a panel this build does not know is kept and not drawn.
 */

/** The two columns: what is being made, and what is glanced at. */
export type Column = 'lead' | 'side'

/** How a panel may draw its works, the first unless another was chosen. */
export const PANEL_VIEWS = ['tile', 'table', 'chips', 'cover'] as const
export type PanelView = (typeof PANEL_VIEWS)[number]

/** The panel of the week ahead. */
export const WEEK = 'week'

/** Every panel the side column can hold, in the order they are offered. */
export const SIDE_PANELS = [
  'recent',
  'running',
  'findings',
  'notes',
  'since',
  'comments',
  'numbers',
  'rhythm',
  'works',
  'quotas',
  'worked',
] as const
export type SidePanel = (typeof SIDE_PANELS)[number]

/** The side column as it ships: what to go back to, what goes on, what waits
 *  and what happened. The rest is one press away. */
const SIDE_SHIPPED: readonly SidePanel[] = ['recent', 'running', 'findings', 'notes', 'since']

const KIND = 'kind:'

/** The panel of the works in hand of one kind. */
export const kindPanel = (kind: string): string => `${KIND}${kind}`

/** The kind a panel is about, when it is about one. */
export const kindOf = (id: string): string | null =>
  id.startsWith(KIND) ? id.slice(KIND.length) : null

/** One panel as its column draws it. */
export interface Panel {
  id: string
  view: PanelView
  /** Half the column's width, beside another half. */
  half: boolean
}

type Laid = Pick<ProfileConfig, 'dashboard' | 'work_kinds'>

/** Every panel a column can hold in this profile, in the order offered. */
function known(config: Laid, column: Column): string[] {
  return column === 'side'
    ? [...SIDE_PANELS]
    : [WEEK, ...config.work_kinds.map((kind) => kindPanel(kind.key))]
}

/** The panels of a column, in order: the ones laid out, else the shipped. */
export function panelsOf(config: Laid, column: Column): Panel[] {
  const can = new Set(known(config, column))
  const shipped = column === 'side' ? SIDE_SHIPPED : known(config, column)
  const laid: readonly PanelPlacement[] =
    config.dashboard?.[column] ?? shipped.map((id) => ({ id }))
  const panels: Panel[] = []
  for (const { id, view, size } of laid) {
    // Each once: a second would be two places to change one thing.
    if (!can.delete(id)) continue
    panels.push({
      id,
      view: PANEL_VIEWS.find((one) => one === view) ?? PANEL_VIEWS[0],
      half: column === 'lead' && size === 'm',
    })
  }
  return panels
}

/** The panels a column can hold and does not. */
export function offeredIn(config: Laid, column: Column): string[] {
  const standing = new Set(panelsOf(config, column).map((panel) => panel.id))
  return known(config, column).filter((id) => !standing.has(id))
}

/** The profile with a column laid out anew. A panel this build does not know
 *  stays in it, after the others. */
export function withPanels<Config extends Laid>(
  config: Config,
  column: Column,
  panels: readonly Panel[],
): Config {
  const can = new Set(known(config, column))
  const foreign = (config.dashboard?.[column] ?? []).filter(({ id }) => !can.has(id))
  const laid: PanelPlacement[] = panels.map(({ id, view, half }) => ({
    id,
    ...(view === PANEL_VIEWS[0] ? {} : { view }),
    ...(half ? { size: 'm' } : {}),
  }))
  return { ...config, dashboard: { ...config.dashboard, [column]: [...laid, ...foreign] } }
}

/** `panels` with `id` at index `to`. */
export function moved(panels: readonly Panel[], id: string, to: number): Panel[] {
  const panel = panels.find((one) => one.id === id)
  if (panel === undefined) return [...panels]
  const rest = panels.filter((one) => one.id !== id)
  rest.splice(to, 0, panel)
  return rest
}

/** The panels that take the column's whole width: every one but the halves
 *  that stand two in a row. A half with no half after it takes the width
 *  rather than leaving the row's other side empty. */
export function wideOf(panels: readonly Panel[]): Set<string> {
  const wide = new Set<string>()
  let waiting: string | null = null
  for (const { id, half } of panels) {
    if (half && waiting !== null) {
      waiting = null
      continue
    }
    if (waiting !== null) wide.add(waiting)
    waiting = half ? id : null
    if (!half) wide.add(id)
  }
  if (waiting !== null) wide.add(waiting)
  return wide
}
