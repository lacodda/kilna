import { useTranslation } from 'react-i18next'
import type {
  CollectionKind,
  Kind,
  MetaField,
  StyleType,
  TermScope,
  WorkKind,
} from '@/lib/api/types'
import { say as sayLabel } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Switch } from '@/components/ui/switch'
import { KeyedList } from '@/features/settings/KeyedList'
import { LabelInput } from '@/features/settings/LabelInput'

type FieldType = MetaField['type']

const TYPES: FieldType[] = [
  'text',
  'multiline',
  'number',
  'date',
  'month',
  'boolean',
  'choice',
  'list',
  'arc',
  'rules',
]

/** What a field can be read by the register as: a title, what a picture
 *  shows, what a sound is made of. The sung words are a version's, and "all"
 *  is a term's reach rather than a field's. */
const READ_AS: TermScope[] = ['title', 'visual_motif', 'sound_combo']

/** Whether a field holds words - the only thing the register reads, and the
 *  only thing an action could reword. */
const holdsWords = (type: FieldType) => type === 'text' || type === 'multiline' || type === 'list'

/** The types whose values fall into groups releases can be compared by: a
 *  line, a choice, a list, a form - never a paragraph, a number or a day. */
const COMPARABLE: ReadonlySet<FieldType> = new Set(['text', 'choice', 'list', 'rules'])

/**
 * What a field becomes under another type: what only one type means goes with
 * the type - a choice's answers, a text's numbering, a start of the old
 * shape, and the register's reading of words.
 */
function retyped(
  field: MetaField,
  type: FieldType,
  rules: readonly StyleType[],
): Partial<MetaField> {
  return {
    type,
    of: type === 'rules' ? (field.of ?? rules[0]?.key) : undefined,
    options: type === 'choice' ? (field.options ?? []) : undefined,
    numbered_from: type === 'text' ? field.numbered_from : undefined,
    default: type === field.type ? field.default : undefined,
    register: holdsWords(type) ? field.register : undefined,
    compared: COMPARABLE.has(type) ? field.compared : undefined,
  }
}

/**
 * The fields a work carries beside its text (v0.112): each a key, a word and
 * a type, the kinds of work that have it, and for a choice its answers.
 *
 * Until now a field was added only by editing the profile document. A key
 * stands once made - works store their values under it - and a field taken
 * out leaves what works hold untouched, read again the day it comes back.
 */
export function MetaFieldsEditor({
  fields,
  kinds,
  styleTypes,
  onChange,
  problems,
}: {
  fields: MetaField[]
  kinds: WorkKind[]
  /** The types of the dictionary, for a field that names an entry of one. */
  styleTypes: readonly StyleType[]
  onChange: (fields: MetaField[]) => void
  problems?: (key: string) => readonly string[]
}) {
  const { t } = useTranslation()
  const rules = styleTypes.filter((type) => type.form === 'rules')

  return (
    <KeyedList
      boxed
      at="work_meta_fields"
      label={t('editor.metaFields')}
      help={t('editor.metaFieldsHint')}
      entries={fields}
      onChange={onChange}
      make={(key): MetaField => ({ key, label: key, type: 'text' })}
      addLabel={t('editor.addField')}
      problems={problems}
      below={(field, set) => (
        <div className="flex flex-col gap-2 pl-6">
          <div className="flex flex-wrap items-center gap-2">
            <span className="caption">{t('editor.actionKinds')}</span>
            {/* The kinds that have the field, as chips: none on means every
                kind, as with the kinds an action is for. */}
            <ChipGroup
              multiple
              aria-label={t('editor.fieldKinds', { key: field.key })}
              value={field.kinds ?? []}
              onValueChange={(next) => set({ kinds: next.length === 0 ? undefined : next })}
            >
              {kinds.map((kind) => (
                <Chip key={kind.key} value={kind.key}>
                  {sayLabel(kind.label)}
                </Chip>
              ))}
            </ChipGroup>
            <span className="text-xs text-faint">
              {(field.kinds ?? []).length === 0 ? t('editor.actionKindsAll') : ''}
            </span>
            <span className="flex-1" />
            <Switch checked={field.own ?? false} onCheckedChange={(own) => set({ own })}>
              {t('editor.fieldOwn')}
            </Switch>
            {/* The author's key (v0.146): every action keeps it as it is. */}
            {holdsWords(field.type) && (
              <Switch
                checked={field.protected ?? false}
                onCheckedChange={(on) => set({ protected: on || undefined })}
              >
                {t('editor.fieldProtected')}
              </Switch>
            )}
            {/* A genre, a mood: the dashboard names the values that did
                better than usual (v0.180). Taken off, it is written `false`,
                so the next start does not bring the shipped word back. */}
            {COMPARABLE.has(field.type) && (
              <Switch
                checked={field.compared ?? false}
                onCheckedChange={(compared) => set({ compared })}
              >
                {t('editor.fieldCompared')}
              </Switch>
            )}
          </div>
          {/* The part of the register that reads the field (v0.179): until
              then the marker was written in the profile's document alone, and
              a channel's cover idea repeated itself unread. */}
          {holdsWords(field.type) && (
            <div className="flex flex-wrap items-center gap-2">
              <span className="caption">{t('editor.fieldRegister')}</span>
              <Select
                className="w-52"
                aria-label={t('editor.fieldRegisterOf', { key: field.key })}
                placeholder={t('editor.fieldRegisterNone')}
                value={field.register ?? ''}
                onChange={(scope) =>
                  set({ register: scope === '' ? undefined : (scope as TermScope) })
                }
                options={READ_AS.map((scope) => ({
                  value: scope,
                  label: t(`editor.fieldRegisterAs.${scope}`),
                }))}
              />
              <span className="text-xs text-faint">{t('editor.fieldRegisterHint')}</span>
            </div>
          )}
          <Answers field={field} set={set} />
        </div>
      )}
    >
      {(field, set) => (
        <WordAndType
          field={field}
          set={set}
          // A field names an entry only where the dictionary has rules.
          types={TYPES.filter(
            (type) => type !== 'rules' || rules.length > 0 || field.type === 'rules',
          )}
          rules={rules}
        />
      )}
    </KeyedList>
  )
}

/**
 * The fields a collection of a kind keeps (v0.179, FR-20 20.1): the same
 * rows, less what only a work means by a field - the kinds that have it, what
 * flows into a work made from another, the author's key, the register - and
 * less the arc, which follows the sections of a song, and the entry of the
 * dictionary, which says how one text is built.
 */
export function CollectionFieldsEditor({
  kind,
  onChange,
  problems,
}: {
  kind: CollectionKind
  onChange: (fields: MetaField[]) => void
  problems?: (key: string) => readonly string[]
}) {
  const { t } = useTranslation()
  return (
    <KeyedList
      at={`collection_kinds/${kind.key}/fields`}
      label={t('editor.collectionFieldsOf', { kind: sayLabel(kind.label) })}
      entries={kind.fields ?? []}
      onChange={onChange}
      make={(key): MetaField => ({ key, label: key, type: 'text' })}
      addLabel={t('editor.addField')}
      problems={problems}
      below={(field, set) => <Answers field={field} set={set} />}
    >
      {(field, set) => (
        <WordAndType
          field={field}
          set={set}
          types={TYPES.filter((type) => type !== 'arc' && type !== 'rules')}
        />
      )}
    </KeyedList>
  )
}

interface RowProps {
  field: MetaField
  set: (changes: Partial<MetaField>) => void
}

/** A field's word, and what it holds. */
function WordAndType({
  field,
  set,
  types,
  rules = [],
}: RowProps & {
  types: readonly FieldType[]
  /** The types of the dictionary a field may name an entry of. */
  rules?: readonly StyleType[]
}) {
  const { t } = useTranslation()
  return (
    <>
      <LabelInput
        className="flex-1"
        label={field.label}
        onChange={(label) => set({ label: label ?? '' })}
        aria-label={t('editor.wordOf', { key: field.key })}
      />
      <Select
        className="w-44"
        aria-label={t('editor.metaTypeOf', { key: field.key })}
        value={field.type}
        onChange={(type) => set(retyped(field, type as FieldType, rules))}
        options={types.map((type) => ({ value: type, label: t(`editor.metaType.${type}`) }))}
      />
      {field.type === 'rules' && (
        <Select
          className="w-44"
          aria-label={t('editor.metaRulesOf', { key: field.key })}
          value={field.of ?? ''}
          onChange={(of) => set({ of })}
          options={rules.map((type) => ({ value: type.key, label: sayLabel(type.label) }))}
        />
      )}
    </>
  )
}

/** The answers of a choice; nothing for a field of another type. */
function Answers({ field, set }: RowProps) {
  const { t } = useTranslation()
  if (field.type !== 'choice') return null
  return (
    <KeyedList<Kind>
      label={t('editor.fieldOptions')}
      help={t('editor.fieldOptionsHint')}
      entries={field.options ?? []}
      onChange={(options) => {
        // A start that names an answer taken out would refuse the whole
        // profile: it goes with its answer.
        const kept =
          typeof field.default === 'string' &&
          !options.some((option) => option.key === field.default)
            ? { default: undefined }
            : {}
        set({ options, ...kept })
      }}
      make={(key) => ({ key, label: key })}
    >
      {(option, setOption) => (
        <LabelInput
          className="flex-1"
          label={option.label}
          onChange={(label) => setOption({ label: label ?? '' })}
          aria-label={t('editor.wordOf', { key: option.key })}
        />
      )}
    </KeyedList>
  )
}
