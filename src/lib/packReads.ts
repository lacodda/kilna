import type { TFunction } from 'i18next'
import type { PackCatalogue, PackSource, SourceState } from '@/lib/api/types'
import { formatStamp } from '@/lib/format'

/** A source's identity, as the backend names it in `failed` and in `reads`. */
export function sourceId(source: PackSource): string {
  return source.kind === 'builtin' ? 'builtin' : `${source.kind}:${source.location}`
}

/** How a source was read this time, by its id (v0.175). */
export function stateOf(catalogue: PackCatalogue | undefined, source: PackSource): SourceState {
  const id = sourceId(source)
  return catalogue?.reads.find((read) => sourceId(read.source) === id)?.state ?? { state: 'fresh' }
}

/**
 * What to say of how a source was read: nothing when it was read where it
 * is; the moment its kept copy is from when its site could not be reached;
 * why it could not be read at all otherwise.
 */
export function readWords(state: SourceState, t: TFunction): string | null {
  switch (state.state) {
    case 'fresh':
      return null
    case 'cached':
      return t('packs.read.cached', { at: formatStamp(state.at) })
    case 'failed':
      return t('packs.read.failed', { cause: state.cause })
  }
}
