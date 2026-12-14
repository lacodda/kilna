import type { QueryKey } from '@tanstack/react-query'
import { attachAsset, pasteAsset } from '@/lib/api/assets'
import type { NewAsset, Twin } from '@/lib/api/types'
import { alreadyThere, askedAbout, bringIn, type AlreadyThere, type Brought } from '@/lib/bring'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useTwinChoice } from '@/components/TwinDialog'

/** Files brought into a work: picked or dropped from disk, or one pasted. */
export type Bringing =
  | { sources: string[]; asset: NewAsset; twin?: Twin }
  | { bytes: Uint8Array; name: string; asset: NewAsset; twin?: Twin }

/**
 * Bringing files into a work, the way every screen that does it does it
 * (v0.191): a file the space already has comes in no second time; where
 * the space asks, the person is asked once for the batch and those files
 * are brought again as they say. What is left to say - what came in, what
 * was set aside - is the screen's own words (`onTold`).
 *
 * `bring` is the write; `dialog` is the question, drawn wherever the
 * screen is.
 */
export function useBringing({
  refresh,
  failure,
  onTold,
}: {
  refresh: readonly QueryKey[]
  failure?: string
  /** What came in and what was set aside, once what the space asks about
   *  is out of it. Both may be empty: everything was asked about. */
  onTold: (told: Brought, bringing: Bringing) => void
}) {
  const twins = useTwinChoice()
  const bring = useAppMutation({
    mutationFn: broughtBy,
    failure,
    refresh,
    onSuccess: (brought, bringing) => {
      const { asked, told } = askedAbout(brought)
      // A block, not an expression: the answer's type must not hang on the
      // mutation being defined.
      twins.ask(asked, (twin) => {
        bring.mutate(again(bringing, asked, twin))
      })
      onTold(told, bringing)
    },
  })
  return { bring, dialog: twins.dialog }
}

async function broughtBy(bringing: Bringing): Promise<Brought> {
  if ('sources' in bringing) {
    return bringIn(
      bringing.sources,
      (source, twin) => attachAsset(source, bringing.asset, twin),
      bringing.twin,
    )
  }
  try {
    const pasted = await pasteAsset(bringing.bytes, bringing.name, bringing.asset, bringing.twin)
    return { attached: [pasted], there: [] }
  } catch (cause) {
    const there = alreadyThere(cause, bringing.name)
    if (there === null) throw cause
    return { attached: [], there: [there] }
  }
}

/** The same bringing once more, of the files asked about, as answered. */
function again(bringing: Bringing, asked: readonly AlreadyThere[], twin: Twin): Bringing {
  return 'sources' in bringing
    ? { ...bringing, sources: asked.map((one) => one.source), twin }
    : { ...bringing, twin }
}
