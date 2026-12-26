import { useTranslation } from 'react-i18next'
import type { ReleaseField, ReleaseFieldType, ReleaseKind } from '@/lib/api/types'
import { say as sayLabel } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Field, FieldGroup } from '@/components/ui/field'
import { NumberField } from '@/components/ui/number-field'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { KeyedList } from '@/features/settings/KeyedList'
import { LabelInput } from '@/features/settings/LabelInput'

const TYPES: ReleaseFieldType[] = ['line', 'text', 'tags', 'playlists']

/** What a field becomes under another type: the playlists of a space are
 *  chosen rather than written, so they have neither a length nor a template. */
const retyped = (type: ReleaseFieldType): Partial<ReleaseField> =>
  type === 'playlists' ? { type, limit: null, template: null } : { type }

/**
 * What a release of each kind goes out as: a box per field, added, taken out
 * and put in order since v1.40.
 *
 * A key stands once made: it is what the value is stored under on every
 * release already planned. A field taken out leaves those values where they
 * are, read again the day it comes back.
 */
export function ReleaseFieldsEditor({
  at,
  kinds,
  onChange,
}: {
  /** The way to the kind of work, for the rows to be read against the base. */
  at: string
  kinds: ReleaseKind[]
  onChange: (kinds: ReleaseKind[]) => void
}) {
  const { t } = useTranslation()

  return (
    <FieldGroup label={t('editor.releaseFields')} help={t('editor.releaseFieldsHint')}>
      <div className="flex flex-col gap-3">
        {kinds.map((kind) => (
          <div key={kind.key} className="rounded-xl border border-line p-3">
            <KeyedList<ReleaseField>
              at={`${at}/release_kinds/${kind.key}/fields`}
              label={sayLabel(kind.label)}
              entries={kind.fields ?? []}
              onChange={(fields) =>
                onChange(kinds.map((one) => (one.key === kind.key ? { ...one, fields } : one)))
              }
              make={(key): ReleaseField => ({ key, label: key, type: 'line' })}
              addLabel={t('editor.addField')}
              below={(field, set) => (
                <div className="flex flex-col gap-2 pl-6">
                  <Field label={t('editor.fieldHintLabel')}>
                    <LabelInput
                      optional
                      label={field.hint}
                      placeholder={t('editor.fieldHint')}
                      aria-label={t('editor.fieldHintLabel')}
                      onChange={(hint) => set({ hint: hint ?? null })}
                    />
                  </Field>
                  {/* Labelled, as the actions editor labels its own template:
                      three unlabelled boxes stacked under a field are three
                      boxes nobody can tell apart once they are empty. */}
                  {field.type !== 'playlists' && (
                    <Field label={t('editor.fieldTemplateLabel')}>
                      <Textarea
                        value={field.template ?? ''}
                        placeholder={t('editor.fieldTemplate')}
                        aria-label={t('editor.fieldTemplateLabel')}
                        autoResize
                        maxRows={6}
                        rows={2}
                        className="font-mono text-xs"
                        onChange={(event) =>
                          set({ template: event.target.value === '' ? null : event.target.value })
                        }
                      />
                    </Field>
                  )}
                </div>
              )}
            >
              {(field, set) => (
                <>
                  <LabelInput
                    className="flex-1"
                    label={field.label}
                    aria-label={t('editor.fieldLabel')}
                    onChange={(label) => set({ label: label ?? '' })}
                  />
                  <Select
                    className="w-36"
                    aria-label={t('editor.metaTypeOf', { key: field.key })}
                    value={field.type}
                    onChange={(type) => set(retyped(type as ReleaseFieldType))}
                    options={TYPES.map((type) => ({
                      value: type,
                      label: t(`editor.fieldType.${type}`),
                    }))}
                  />
                  {/* No stepper: a limit is hundreds of characters, and
                      nobody clicks their way there. */}
                  {field.type !== 'playlists' && (
                    <NumberField
                      className="w-24"
                      hideStepper
                      min={1}
                      step={1}
                      value={field.limit ?? null}
                      placeholder={t('editor.fieldLimit')}
                      aria-label={t('editor.fieldLimit')}
                      onValueChange={(limit) => {
                        // Nothing typed is nobody counting, not a limit of
                        // zero - which the profile refuses to save anyway.
                        set({ limit: limit === null ? null : Math.max(1, Math.trunc(limit)) })
                      }}
                    />
                  )}
                  {/* Written `false` rather than taken away, so a field made
                      optional stays so when a new kilna asks for it. */}
                  <Switch
                    checked={field.required ?? false}
                    onCheckedChange={(required) => set({ required })}
                    aria-label={t('editor.fieldRequiredOf', { key: field.key })}
                  >
                    {t('editor.fieldRequired')}
                  </Switch>
                </>
              )}
            </KeyedList>
          </div>
        ))}
      </div>
    </FieldGroup>
  )
}
