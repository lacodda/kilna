import { useTranslation } from 'react-i18next'
import type { Collection, Meta } from '@/lib/api/types'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { MetaParagraph } from '@/features/work/tabs/overview/MetaParagraph'
import { WorkFields } from '@/features/work/tabs/overview/WorkFields'

interface Props {
  collection: Collection
  /** One field changed: its key, and its value - `null` for none. The save,
   *  for a field to wait on: a failed one keeps what was typed. */
  onChange: (key: string, value: Meta[string]) => Promise<void>
}

/**
 * What a collection of its kind says beside its title and its goal (v0.179,
 * FR-20 20.1): a month's pack the month it is, whether it was held against
 * the neighbours, and how the month moves. The same boxes a work's fields
 * have, with the paragraphs under them at their full width.
 *
 * Nothing is drawn for a kind that keeps no fields: an album is its tracks.
 */
export function CollectionFields({ collection, onChange }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const fields = config.collection_kinds.find((kind) => kind.key === collection.kind)?.fields ?? []
  if (fields.length === 0) return null
  const prose = fields.filter((field) => field.type === 'multiline')
  const short = fields.filter((field) => field.type !== 'multiline')

  return (
    <section
      aria-label={t('collections.fields')}
      className="flex flex-col gap-2 rounded-lg border border-line p-3"
    >
      <h2 className="caption">{t('collections.fields')}</h2>
      {short.length > 0 && (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] items-start gap-x-3 gap-y-2">
          <WorkFields fields={short} meta={collection.meta} onChange={onChange} />
        </div>
      )}
      {prose.map((field) => (
        <div key={field.key} className="flex flex-col gap-0.5">
          <h3 className="caption">{sayLabel(field.label)}</h3>
          <MetaParagraph
            // A paragraph being written belongs to the collection it was
            // begun on, not to the one opened next.
            key={collection.id}
            label={sayLabel(field.label)}
            value={collection.meta[field.key] ?? null}
            onCommit={(text) => onChange(field.key, text.trim() === '' ? null : text)}
          />
        </div>
      ))}
    </section>
  )
}
