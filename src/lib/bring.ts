import i18n from '@/i18n'
import type { Asset, Twin } from '@/lib/api/types'
import { refusedAs } from '@/lib/errors'
import { say } from '@/lib/toast'

/** A file the space already has, met when it was brought in again (v0.190;
 *  anywhere in the space, v0.191). */
export interface AlreadyThere {
  /** What was brought: the path picked or dropped, or a pasted name. */
  source: string
  /** Where it lies: in the work's folder, or - in another work - under the
   *  media folder. */
  name: string
  /** Where it lies, whole. */
  path: string
  /** In another work of the space, not this one. */
  elsewhere: boolean
  /** The space asks what to do: bring it all the same, or link it in. */
  ask: boolean
}

/** What bringing files into a work did. */
export interface Brought {
  attached: Asset[]
  /** The files the space had already, each brought no second time. */
  there: AlreadyThere[]
}

/** The file a refusal says the space already has, when that is what it
 *  says. */
export function alreadyThere(cause: unknown, source: string): AlreadyThere | null {
  const inWork = refusedAs(cause, 'asset.alreadyThere')
  const params = inWork ?? refusedAs(cause, 'asset.alreadyInSpace')
  if (params === null) return null
  return {
    source,
    name: typeof params.name === 'string' ? params.name : source,
    path: typeof params.path === 'string' ? params.path : '',
    elsewhere: inWork === null,
    ask: params.ask === true,
  }
}

/**
 * Bring files into a work one after another (v0.190). A file the space
 * already has is set aside with where it lies and the rest go on; any other
 * failure stops the batch, as it always has. `twin` is what the person
 * chose for files the space asked about.
 */
export async function bringIn(
  sources: readonly string[],
  one: (source: string, twin?: Twin) => Promise<Asset>,
  twin?: Twin,
): Promise<Brought> {
  const brought: Brought = { attached: [], there: [] }
  for (const source of sources) {
    try {
      brought.attached.push(await one(source, twin))
    } catch (cause) {
      const there = alreadyThere(cause, source)
      if (there === null) throw cause
      brought.there.push(there)
    }
  }
  return brought
}

/** What was brought, split: the files the space asks about, and what is
 *  only to be said. */
export function askedAbout({ attached, there }: Brought): { asked: AlreadyThere[]; told: Brought } {
  return {
    asked: there.filter((one) => one.ask),
    told: { attached, there: there.filter((one) => !one.ask) },
  }
}

/**
 * Say what the space had already, when it had something (v0.190): one file
 * by its name, with a way to look at it where a screen can show it - a file
 * of this work; several in one line with what did come in, each named
 * below.
 */
export function sayAlreadyThere({ attached, there }: Brought, show?: (one: AlreadyThere) => void) {
  const [only] = there
  if (only === undefined) return
  if (there.length === 1 && attached.length === 0) {
    if (only.elsewhere) {
      say.warn(i18n.t('files.alreadyInSpace', { name: only.name }))
      return
    }
    const said = i18n.t('files.alreadyThere', { name: only.name })
    if (show === undefined) say.warn(said)
    else say.withAction(said, i18n.t('files.showIt'), () => show(only))
    return
  }
  say.warn(
    i18n.t(
      there.some((one) => one.elsewhere) ? 'files.someAlreadyInSpace' : 'files.someAlreadyThere',
      {
        added: attached.length,
        skipped: there.length,
      },
    ),
    there.map((one) => one.name).join(', '),
  )
}
