import type { Kind, MetaField, ProfileConfig, SceneBlock, WorkKind } from '@/lib/api/types'

/*
 * What works of a kind may have beside their text (v1.40): a storyboard, a
 * cover, a frame, a conception, a board of trials, a place inside a longer
 * work. The profile says each in its own way - a list that is not empty, a
 * flag, a document of its own - and the editor switches all of them alike.
 *
 * Switching one on gives the kind what it cannot do without: a storyboard
 * something to call its shots, a conception a version to write its brief in.
 * What the kind had when it was last saved comes back first, so a switch
 * pressed twice changes nothing.
 */

export const FORMS = ['storyboard', 'cover', 'frame', 'conception', 'lab', 'excerpt'] as const

export type Form = (typeof FORMS)[number]

/** The fields of a kind each form is written in. */
const FORM_FIELDS: Readonly<Record<Form, readonly (keyof WorkKind)[]>> = {
  storyboard: ['shot_types', 'layers', 'scene_blocks', 'scene_seconds'],
  cover: ['cover'],
  frame: ['frame'],
  conception: ['conception'],
  lab: ['lab'],
  excerpt: ['excerpt'],
}

export function hasForm(kind: WorkKind, form: Form): boolean {
  switch (form) {
    case 'storyboard':
      return (kind.shot_types ?? []).length > 0 || (kind.scene_blocks ?? []).length > 0
    case 'cover':
      return kind.cover === true
    case 'frame':
      return kind.frame === true
    case 'conception':
      return kind.conception != null
    case 'lab':
      return kind.lab != null
    case 'excerpt':
      return kind.excerpt === true
  }
}

/** The words a form starts with, in the window's language. */
export interface FormWords {
  shots: Kind[]
  blocks: SceneBlock[]
  brief: string
}

const only = (kind: WorkKind, form: Form): Partial<WorkKind> =>
  Object.fromEntries(FORM_FIELDS[form].map((field) => [field, kind[field]]))

export function withForm(
  config: ProfileConfig,
  kind: WorkKind,
  form: Form,
  words: FormWords,
  saved?: WorkKind,
): Partial<WorkKind> {
  if (saved !== undefined && hasForm(saved, form)) {
    // The role its brief is written in may have gone since.
    if (form !== 'conception' || briefRoles(kind).includes(saved.conception!.brief)) {
      return only(saved, form)
    }
  }
  switch (form) {
    case 'storyboard': {
      // The craft's own words where another kind has a board already: the
      // shots of a short are the shots of its clip.
      const other = config.work_kinds.find((one) => hasForm(one, 'storyboard'))
      return other === undefined
        ? { shot_types: words.shots, scene_blocks: words.blocks }
        : only(other, 'storyboard')
    }
    case 'conception': {
      const [brief] = briefRoles(kind)
      return {
        ...(brief === undefined
          ? {
              version_roles: [
                ...(kind.version_roles ?? []),
                { key: freeKey(kind), label: words.brief, counts_as_version: false },
              ],
            }
          : {}),
        conception: {
          brief: brief ?? freeKey(kind),
          boards: (config.boards ?? []).map((board) => board.key),
        },
      }
    }
    case 'lab':
      return { lab: {} }
    default:
      return { [form]: true }
  }
}

export function withoutForm(form: Form): Partial<WorkKind> {
  switch (form) {
    case 'storyboard':
      return { shot_types: [], layers: [], scene_blocks: [], scene_seconds: null }
    case 'conception':
      return { conception: null }
    case 'lab':
      return { lab: null }
    default:
      return { [form]: false }
  }
}

/** The key of the brief a conception starts with: `brief`, unless a version
 *  that is a draft of the work has it. */
function freeKey(kind: WorkKind): string {
  const taken = new Set((kind.version_roles ?? []).map((role) => role.key))
  return taken.has('brief') ? 'conception-brief' : 'brief'
}

/** The versions a brief can be written in: the ones that are no draft of the
 *  work and comment on none. */
export function briefRoles(kind: WorkKind): string[] {
  return (kind.version_roles ?? [])
    .filter((role) => role.counts_as_version === false && role.comments_on == null)
    .map((role) => role.key)
}

const carried = (field: MetaField, kind: WorkKind) =>
  (field.kinds ?? []).length === 0 || field.kinds!.includes(kind.key)

/** The fields a brief can be refined into: a text the kind carries. */
export function ideaFields(config: ProfileConfig, kind: WorkKind): MetaField[] {
  return config.work_meta_fields.filter(
    (field) => (field.type === 'text' || field.type === 'multiline') && carried(field, kind),
  )
}

/** The fields an experiment's anchors can be kept in. */
export function anchorFields(config: ProfileConfig, kind: WorkKind): MetaField[] {
  return config.work_meta_fields.filter(
    (field) => ['text', 'multiline', 'list'].includes(field.type) && carried(field, kind),
  )
}

/** The versions a kept trial can go into: the ones works of other kinds
 *  have, each once. */
export function harvestRoles(config: ProfileConfig, kind: WorkKind): Kind[] {
  const found = new Map<string, Kind>()
  for (const other of config.work_kinds) {
    if (other.key === kind.key) continue
    for (const { key, label } of other.version_roles ?? []) {
      if (!found.has(key)) found.set(key, { key, label })
    }
  }
  return [...found.values()]
}
