import i18n from '@/i18n'
import type { Asset } from '@/lib/api/types'
import { refusedAs } from '@/lib/errors'
import { say } from '@/lib/toast'

/** A file a work already has, met when it was brought in again (v0.190). */
export interface AlreadyThere {
  /** What the Files tab calls it: where it lies in the work's folder. */
  name: string
  /** Where it lies, whole. */
  path: string
}

/** What bringing files into a work did. */
export interface Brought {
  attached: Asset[]
  /** The files the work had already, each brought no second time. */
  there: AlreadyThere[]
}

/**
 * Bring files into a work one after another (v0.190). A file the work
 * already has is set aside with where it lies and the rest go on; any other
 * failure stops the batch, as it always has.
 */
export async function bringIn(
  sources: readonly string[],
  one: (source: string) => Promise<Asset>,
): Promise<Brought> {
  const brought: Brought = { attached: [], there: [] }
  for (const source of sources) {
    try {
      brought.attached.push(await one(source))
    } catch (cause) {
      const there = refusedAs(cause, 'asset.alreadyThere')
      if (there === null) throw cause
      brought.there.push({
        name: typeof there.name === 'string' ? there.name : source,
        path: typeof there.path === 'string' ? there.path : '',
      })
    }
  }
  return brought
}

/**
 * Say what a work had already, when it had something (v0.190): one file by
 * its name, with a way to look at it where a screen can show it; several in
 * one line with what did come in, each named below.
 */
export function sayAlreadyThere({ attached, there }: Brought, show?: (one: AlreadyThere) => void) {
  const [only] = there
  if (only === undefined) return
  if (there.length === 1 && attached.length === 0) {
    const said = i18n.t('files.alreadyThere', { name: only.name })
    if (show === undefined) say.warn(said)
    else say.withAction(said, i18n.t('files.showIt'), () => show(only))
    return
  }
  say.warn(
    i18n.t('files.someAlreadyThere', { added: attached.length, skipped: there.length }),
    there.map((one) => one.name).join(', '),
  )
}
