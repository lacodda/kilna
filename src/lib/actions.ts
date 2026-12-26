import type { ProfileConfig, PromptTemplate, WorkKind } from '@/lib/api/types'
import { type Form, hasForm } from '@/lib/kindForms'

/** What a profile action is about, as the backend reads `scope`, in the order
 *  Settings offers them. */
export const ACTION_SCOPES = [
  'work',
  'scene',
  'selection',
  'style',
  'comment',
  'canon',
  'release',
  'cover',
  'phrases',
  'lab',
  'board',
  'compare',
] as const
export type ActionScope = (typeof ACTION_SCOPES)[number]

/**
 * The scope of an action. Anything the backend reads as a work action — no
 * scope, `work`, or a word this build does not know — is `work` here too,
 * so the two ends cannot disagree about where a button belongs.
 */
export function scopeOf(action: Pick<PromptTemplate, 'scope'>): ActionScope {
  switch (action.scope?.trim()) {
    case 'scene':
      return 'scene'
    case 'style':
      return 'style'
    case 'comment':
      return 'comment'
    case 'canon':
      return 'canon'
    case 'selection':
      return 'selection'
    // A release's own action and a cover board's are offered where they
    // are, and an action about phrases where the phrases are found (v0.94):
    // read as work actions, they turned up on every card of their kinds.
    case 'release':
      return 'release'
    case 'cover':
      return 'cover'
    case 'phrases':
      return 'phrases'
    // An experiment's board and a board of a conception ask from the board:
    // read as work actions, a lab's action turned up on every experiment's
    // card and was refused when pressed (found in v0.99).
    case 'lab':
      return 'lab'
    case 'board':
      return 'board'
    // Two versions beside each other (v1.38): asked from the comparison.
    case 'compare':
      return 'compare'
    default:
      return 'work'
  }
}

/** The actions of one scope, in the profile's order. Every list of buttons
 *  asks through here, so an action about a style or a comment never turns up
 *  on a work's card — a button there would send a prompt about nothing. */
export function actionsOfScope(actions: PromptTemplate[], scope: ActionScope): PromptTemplate[] {
  return actions.filter((action) => isButton(action) && scopeOf(action) === scope)
}

/**
 * Whether the window offers an action as a button (FR-17): one shown and
 * with a message to send. A playbook - a method an agent reads - is never a
 * button, and a hidden button keeps its message for when it is shown again.
 */
export function isButton(action: Pick<PromptTemplate, 'show_in_ui' | 'template'>): boolean {
  return action.show_in_ui !== false && action.template.trim() !== ''
}

/** The action about a comment that produces this, if the profile has one. */
export function commentAction(
  actions: PromptTemplate[],
  produces: 'comment' | 'reply',
): PromptTemplate | undefined {
  return actionsOfScope(actions, 'comment').find((action) => action.produces?.trim() === produces)
}

/** The action about a card of the canon that produces this, if the profile
 *  has one: `canon` gathers the card's facts, `card-prompt` describes it,
 *  `card-note` sums it up (v0.142). */
export function cardAction(
  actions: PromptTemplate[],
  produces: 'canon' | 'card-prompt' | 'card-note',
): PromptTemplate | undefined {
  return actionsOfScope(actions, 'canon').find((action) => action.produces?.trim() === produces)
}

/** The action that reads selected lines into the canon, if the profile has one. */
export function selectionAction(actions: PromptTemplate[]): PromptTemplate | undefined {
  return actionsOfScope(actions, 'selection').find((action) => action.produces?.trim() === 'canon')
}

/** A work action that gathers the canon from the work's text, if the profile has one. */
export function gatherAction(actions: PromptTemplate[]): PromptTemplate | undefined {
  return actionsOfScope(actions, 'work').find((action) => action.produces?.trim() === 'canon')
}

const CONCEPTION = ['conception', 'prepared', 'starred', 'order']

/** The forms of a kind an action reads or answers into, and so cannot do
 *  without: a storyboard, a cover, a conception, a board of trials. */
export function needsOf(action: PromptTemplate): Form[] {
  const reads = [...action.template.matchAll(/\{([a-z_]+)(?::[^{}]*)?\}/g)].map(
    (found) => found[1]!,
  )
  const produces = action.produces?.trim() ?? ''
  const needs: Form[] = []
  if (
    /^scenes(:|$)/.test(produces) ||
    reads.some((name) => name === 'scenes' || name === 'scene')
  ) {
    needs.push('storyboard')
  }
  if (scopeOf(action) === 'cover') needs.push('cover')
  if (/^(conception$|cards:)/.test(produces) || reads.some((name) => CONCEPTION.includes(name))) {
    needs.push('conception')
  }
  if (scopeOf(action) === 'lab') needs.push('lab')
  return needs
}

/** The roles whose texts an action reads or writes a version of. */
function rolesOf(action: PromptTemplate): string[] {
  const read = [...action.template.matchAll(/\{role:([^{}]+)\}/g)].map((found) => found[1]!)
  const written = /^version:(.+)$/.exec(action.produces?.trim() ?? '')?.[1]?.trim()
  return written === undefined ? read : [...read, written]
}

/** Whether a kind lacks what an action works with: a form, or a text by its
 *  role. A board of cards has to be one its conception lays out. The
 *  backend's `held_by`. */
export function lacksFor(kind: WorkKind, action: PromptTemplate): boolean {
  const board = /^cards:(.+)$/.exec(action.produces?.trim() ?? '')?.[1]
  const roles = (kind.version_roles ?? []).map((role) => role.key)
  return (
    rolesOf(action).some((role) => !roles.includes(role)) ||
    needsOf(action).some((form) => !hasForm(kind, form)) ||
    (board !== undefined && !(kind.conception?.boards ?? []).includes(board))
  )
}

/**
 * Whether an action is offered on works of `kind` (v1.40, ADR 0211): the
 * action names the kind, or names none, and the kind has what it works with.
 * A storyboard switched off takes its actions along, and they are back the
 * day it is.
 */
export function offeredOn(
  config: Pick<ProfileConfig, 'work_kinds'>,
  action: PromptTemplate,
  kind: string,
): boolean {
  if ((action.kinds ?? []).length > 0 && !action.kinds!.includes(kind)) return false
  const found = config.work_kinds.find((one) => one.key === kind)
  return found === undefined || !lacksFor(found, action)
}

/**
 * The work action that writes a role's text up as prose out of picked
 * phrases (v0.94): one that produces a version of `role`, reads `{styles}`,
 * and is offered on works of `kind`.
 */
export function proseActionFor(
  config: Pick<ProfileConfig, 'prompts' | 'work_kinds'>,
  kind: string | undefined,
  role: string,
): PromptTemplate | undefined {
  if (kind === undefined) return undefined
  return actionsOfScope(config.prompts, 'work').find(
    (action) =>
      action.produces?.trim() === `version:${role}` &&
      action.template.includes('{styles}') &&
      offeredOn(config, action, kind),
  )
}

/** The key of the action that reads a saved style with a producer's eye. */
const REVIEW = 'style-review'

/** That action, where the profile offers it on works of `kind`. */
export function reviewActionFor(
  config: Pick<ProfileConfig, 'prompts' | 'work_kinds'>,
  kind: string | undefined,
): PromptTemplate | undefined {
  if (kind === undefined) return undefined
  return actionsOfScope(config.prompts, 'work').find(
    (action) => action.key === REVIEW && offeredOn(config, action, kind),
  )
}
