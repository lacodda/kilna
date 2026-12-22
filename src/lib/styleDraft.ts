import i18n from '@/i18n'
import type {
  Label,
  NewStyleBrick,
  StyleBrick,
  StyleBrickPatch,
  StyleBrickStatus,
} from '@/lib/api/types'
import { firstProblem, normalTags } from '@/lib/contractTags'
import { orderedFacets } from '@/lib/facets'
import { HEX, styleName } from '@/lib/styleBrick'

/*
 * The rules between a style as it is stored and the style open in its editor,
 * which saves itself as it is typed into.
 *
 * Until v0.79 the editor was a dialog with a Save button, and the two only met
 * twice: when it opened, and when it was saved. An editor that writes as it
 * goes meets the stored brick all the time - its own writes come back, and so
 * do other people's: the assistant keeps a description it wrote, an undo puts
 * a name back. The rules for which side wins are here, pure, so they are
 * tested rather than discovered by typing:
 *
 * - **A field being typed into is the person's.** A value arriving from
 *   elsewhere is noted as the stored one and the box is left alone; the typing
 *   is written over it at the next pause.
 * - **A field nobody is typing into follows what is stored.** The description
 *   the assistant wrote appears in the open editor without reopening it.
 * - **Spelling is not a change.** What is stored is trimmed, what is typed is
 *   not - "Low sun " is on its way to "Low sun, long reflections" - so a field
 *   whose stored value means what the box says keeps the box as it is, or the
 *   space just typed would vanish from under the caret.
 * - **A write the backend would refuse is not sent.** A style needs a name and
 *   may not share one with another of its type; the name and the type are
 *   held back while it breaks either rule, so the description typed beside
 *   them still lands. The colours are held back until each is `#RRGGBB`,
 *   and the contract until each of its tags is one a contract can hold.
 */

/** What a style needs, gives and cannot sit beside (FR-07), as its editor
 *  holds it: each list as typed. */
export interface ContractForm {
  needs: string[]
  provides: string[]
  conflicts: string[]
}

export const CONTRACT_LISTS = [
  'needs',
  'provides',
  'conflicts',
] as const satisfies readonly (keyof ContractForm)[]

/** A style as its editor holds it: every field as the box spells it. */
export interface StyleForm {
  type_key: string
  name: string
  description: string
  hint: string
  status: StyleBrickStatus
  /** When to reach for it (v0.87). */
  when_to_use: string
  /** A key of the type's families, or '' for none. */
  family: string
  /** CSS declarations of a lettering brick's sample. */
  sample: string
  /**
   * The colours, one box each, as typed: a ground's or an accent's - one, or
   * the stops of a gradient - an image style's palette, the ground of a
   * lettering sample.
   */
  colours: string[]
  /** What it means, in the window's language: the one language the box
   *  edits (v0.94). The others the brick carries are kept as they are. */
  explanation: string
  /** The explanation as stored, every language: what an edit of one
   *  language is merged into. Not a field of its own - it follows what is
   *  stored and is never typed. */
  explanationStored: Label | null
  /** What it needs, gives and cannot sit beside (v0.175): set by hand
   *  here, where until now only a pack or the assistant could. */
  contract: ContractForm
  /** What it is found by (v1.5): facets of the vocabulary. */
  facets: string[]
}

type Field = Exclude<keyof StyleForm, 'explanationStored'>

const FIELDS: readonly Field[] = [
  'type_key',
  'name',
  'description',
  'hint',
  'status',
  'when_to_use',
  'family',
  'sample',
  'colours',
  'explanation',
  'contract',
  'facets',
]

/** The language the window shows, as a label's key. */
function language(): string {
  return (i18n.resolvedLanguage ?? 'en').split('-')[0] ?? 'en'
}

/**
 * The explanation a brick gives in `lang` - exactly that language, so a box
 * the person types into is never seeded with another language's words. A
 * plain string is one a person typed, in whatever language: it is theirs in
 * every window.
 */
export function explanationIn(label: Label | null, lang: string = language()): string {
  if (label === null) return ''
  if (typeof label === 'string') return label
  return label[lang] ?? ''
}

/**
 * The stored explanation with `lang` rewritten as `text`: the other
 * languages a shipped brick carries stay, a blank one goes, and nothing left
 * is nothing.
 */
export function withExplanation(
  stored: Label | null,
  text: string,
  lang: string = language(),
): Label | null {
  const typed = text.trim()
  if (stored === null || typeof stored === 'string') return typed === '' ? null : typed
  const next: Record<string, string> = { ...stored }
  if (typed === '') delete next[lang]
  else next[lang] = typed
  return Object.keys(next).length === 0 ? null : next
}

/**
 * A stored brick, spelled the way its editor's boxes spell it. The name is
 * the one the window shows - a set brick's word in the window's language -
 * so an untouched name is never written back as the English one.
 */
export function formOf(brick: StyleBrick): StyleForm {
  return {
    type_key: brick.type_key,
    name: styleName(brick),
    description: brick.description ?? '',
    hint: brick.hint ?? '',
    when_to_use: brick.when_to_use ?? '',
    family: brick.family ?? '',
    sample: brick.sample ?? '',
    colours: [...brick.colours],
    explanation: explanationIn(brick.explanation ?? null),
    explanationStored: brick.explanation ?? null,
    contract: {
      needs: [...(brick.contract?.needs ?? [])],
      provides: [...(brick.contract?.provides ?? [])],
      conflicts: [...(brick.contract?.conflicts ?? [])],
    },
    facets: [...(brick.facets ?? [])],
    // `status` is a plain `string` on the backend (ADR 0003); the editor only
    // ever writes one of the three this form knows, so a stored brick is
    // always one of them in practice.
    status: brick.status as StyleBrickStatus,
  }
}

/** Colours as they would be stored: trimmed, upper case, the empty boxes left out. */
function colourList(colours: readonly string[]): string[] {
  return colours.map((colour) => colour.trim().toUpperCase()).filter((colour) => colour !== '')
}

/** A text field as it would be stored: trimmed, and nothing when blank. */
const stored = (text: string): string | null => {
  const trimmed = text.trim()
  return trimmed === '' ? null : trimmed
}

/** One field in the stored spelling, so two spellings of one value compare equal. */
function meaning(form: StyleForm, field: Field): string | null {
  switch (field) {
    case 'name':
      return form.name.trim()
    case 'description':
    case 'hint':
    case 'when_to_use':
    case 'sample':
    case 'family':
    case 'explanation':
      return stored(form[field])
    case 'colours':
      return colourList(form.colours).join(' ') || null
    case 'contract':
      return JSON.stringify(CONTRACT_LISTS.map((list) => normalTags(form.contract[list])))
    case 'facets':
      return orderedFacets(form.facets).join(' ') || null
    default:
      return form[field]
  }
}

/** Whether any tag of the contract is one the backend would refuse. */
function contractHeld(contract: ContractForm): boolean {
  return CONTRACT_LISTS.some((list) => firstProblem(contract[list]) !== null)
}

/** Why a name cannot be written, if it cannot. */
export type NameProblem = 'missing' | 'taken'

/**
 * What stops `name` being a style's name, among the names of the styles of
 * its type other than itself. The backend compares names exactly, and so does
 * this: "Dusk" and "dusk" are two styles.
 */
export function nameProblem(name: string, others: Iterable<string>): NameProblem | null {
  const trimmed = name.trim()
  if (trimmed === '') return 'missing'
  for (const other of others) if (other === trimmed) return 'taken'
  return null
}

/**
 * What the editor has to write: every field whose meaning differs from what
 * is stored, in the stored spelling. `null` when there is nothing to write.
 *
 * `keyHeld` keeps the type and the name out of the write, while the name is
 * one `nameProblem` refuses. The backend refuses the whole write for a bad
 * name, and a description should not wait on a name being finished. The type
 * is held with it because the two are one key - a name is unique within its
 * type - and a type written alone can collide as surely as a name.
 */
export function patchOf(
  form: StyleForm,
  base: StyleForm,
  { keyHeld = false }: { keyHeld?: boolean } = {},
): StyleBrickPatch | null {
  const patch: StyleBrickPatch = {}
  let any = false
  for (const field of FIELDS) {
    if (meaning(form, field) === meaning(base, field)) continue
    if (keyHeld && (field === 'name' || field === 'type_key')) continue
    // Half a colour is typed, not meant: the list waits until each is one.
    if (field === 'colours' && colourList(form.colours).some((colour) => !HEX.test(colour)))
      continue
    // A tag typed wrong is said under its box; the rest waits for it.
    if (field === 'contract' && contractHeld(form.contract)) continue
    any = true
    switch (field) {
      case 'type_key':
        patch.type_key = form.type_key
        break
      case 'name':
        patch.name = form.name.trim()
        break
      case 'description':
        patch.description = stored(form.description)
        break
      case 'hint':
        patch.hint = stored(form.hint)
        break
      case 'status':
        patch.status = form.status
        break
      case 'when_to_use':
        patch.when_to_use = stored(form.when_to_use)
        break
      case 'family':
        patch.family = stored(form.family)
        break
      case 'sample':
        patch.sample = stored(form.sample)
        break
      case 'colours':
        patch.colours = colourList(form.colours)
        break
      case 'explanation':
        patch.explanation = withExplanation(base.explanationStored, form.explanation)
        break
      case 'contract':
        patch.contract = {
          needs: normalTags(form.contract.needs),
          provides: normalTags(form.contract.provides),
          conflicts: normalTags(form.contract.conflicts),
        }
        break
      case 'facets':
        patch.facets = orderedFacets(form.facets)
        break
    }
  }
  return any ? patch : null
}

/**
 * Take in a stored brick that arrived - the answer to a write, a refetch, an
 * undo. `form` is what the boxes show, `base` the stored brick as last seen.
 *
 * A field with an edit of its own (the box means something other than
 * `base`) keeps the box; every other field takes the stored value when it
 * means something else than the box. Either way the stored value becomes the
 * new `base`, so the next write is measured against what is actually there.
 */
export function adopt(
  form: StyleForm,
  base: StyleForm,
  incoming: StyleForm,
): { form: StyleForm; base: StyleForm } {
  const next = { ...form }
  for (const field of FIELDS) {
    const edited = meaning(form, field) !== meaning(base, field)
    if (!edited && meaning(incoming, field) !== meaning(form, field)) {
      Object.assign(next, { [field]: incoming[field] })
    }
  }
  // What is stored follows what is stored, typed into or not: an edit of
  // one language is merged into the languages as they are now.
  next.explanationStored = incoming.explanationStored
  return { form: next, base: { ...incoming } }
}

/** A style nobody has written yet: what the editor opens on (v0.233). */
export function blankStyle(typeKey: string, name: string): StyleBrick {
  return {
    id: '',
    profile_id: '',
    type_key: typeKey,
    name,
    description: null,
    hint: null,
    status: 'draft',
    created_at: '',
    updated_at: '',
    reference_count: 0,
    label: null,
    family: null,
    when_to_use: null,
    explanation: null,
    colours: [],
    sample: null,
    set_key: null,
    origin: 'own',
    trial_id: null,
  }
}

/** Whether a patch says something about the style, and not only which drawer
 *  it lies in: a type or a status picked on an empty page is no style yet. */
export function saysSomething(patch: StyleBrickPatch): boolean {
  return Object.keys(patch).some((key) => !['type_key', 'status', 'family'].includes(key))
}

/** A style made with the first things written in it. */
export function newStyleOf(brick: StyleBrick, patch: StyleBrickPatch): NewStyleBrick {
  return {
    type_key: patch.type_key ?? brick.type_key,
    name: patch.name ?? brick.name,
    description: patch.description ?? undefined,
    hint: patch.hint ?? undefined,
    family: patch.family ?? undefined,
    when_to_use: patch.when_to_use ?? undefined,
    colours: patch.colours ?? undefined,
    sample: patch.sample ?? undefined,
    explanation: patch.explanation ?? undefined,
    contract: patch.contract ?? undefined,
    facets: patch.facets ?? undefined,
  }
}

/**
 * The name a style is made under before anyone names it: `untitled`, or the
 * first of `untitled 2`, `untitled 3`... that no style of its type has, since
 * two of one type may not share a name.
 */
export function untitledName(untitled: string, taken: Iterable<string>): string {
  const names = new Set(taken)
  if (!names.has(untitled)) return untitled
  for (let n = 2; ; n += 1) {
    const candidate = `${untitled} ${String(n)}`
    if (!names.has(candidate)) return candidate
  }
}
