/** The names Claude Code takes for the newest model of each family. */
export const FAMILIES = ['opus', 'sonnet', 'haiku'] as const

/**
 * A model as a person says it: `haiku 5.5` for `claude-haiku-5-5-20260901`.
 * A name of another shape is said whole.
 */
export function modelName(full: string): string {
  const said = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?$/.exec(full)
  if (said === null) return full
  const [, family, major, minor] = said
  return `${family!} ${major!}${minor === undefined ? '' : `.${minor}`}`
}
