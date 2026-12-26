import { useTranslation } from 'react-i18next'
import type {
  CollectionKind,
  Mark,
  MarkColour,
  ProfileConfig,
  Stage,
  StyleType,
  WorkKind,
} from '@/lib/api/types'
import { Select } from '@/components/AppSelect'
import { StageDial } from '@/components/StageDial'
import { CoverIdeasEditor } from '@/features/settings/CoverIdeasEditor'
import { CoverReferencesEditor } from '@/features/settings/CoverReferencesEditor'
import { GuardEditor } from '@/features/settings/GuardEditor'
import { KeyedList } from '@/features/settings/KeyedList'
import { useColourOptions, WordsEditor } from '@/features/settings/KindWords'
import { LabelInput } from '@/features/settings/LabelInput'
import { BoardsEditor } from '@/features/settings/BoardsEditor'
import { CollectionFieldsEditor } from '@/features/settings/MetaFieldsEditor'
import { OwnBlock } from '@/features/settings/OwnBlock'
import { RhythmEditor } from '@/features/settings/RhythmEditor'
import type { ProblemsAt } from '@/features/settings/useProfileProblems'
import { stagesOf } from '@/lib/stages'
import { MARK_ICON_NAMES } from '@/lib/markIcon'

/** A kind of work newly made: a draft to start in and a text to write, which
 *  is the least a kind can be - a kind with no status cannot hold a work. */
function newWorkKind(key: string): WorkKind {
  return {
    key,
    label: key,
    version_roles: [{ key: 'text', label: 'Text' }],
    statuses: [{ key: 'draft', label: 'Draft', derive: 'draft' }],
  }
}

/**
 * What the craft says as a whole (v0.112): the kinds of work it makes and
 * the order they are offered in, the kinds of collection, the flags and the
 * stops of the stage dial, the order of the style dictionary's types - and
 * its pace, its cover ideas and its guard of repeats.
 */
export function CraftEditor({
  config,
  patch,
  problemsAt,
}: {
  config: ProfileConfig
  patch: (changes: Partial<ProfileConfig>) => void
  problemsAt: ProblemsAt
}) {
  const { t } = useTranslation()
  const colours = useColourOptions()

  return (
    <section className="flex flex-col gap-5">
      <WordsEditor
        at="work_kinds"
        label={t('editor.workKinds')}
        help={t('editor.workKindsHint')}
        entries={config.work_kinds}
        onChange={(work_kinds) => patch({ work_kinds })}
        make={newWorkKind}
        addLabel={t('editor.addWorkKind')}
      />
      {/* Each with the fields a collection of it keeps (v0.179): a month's
          pack says which month it is. */}
      <KeyedList<CollectionKind>
        boxed
        at="collection_kinds"
        label={t('editor.collectionKinds')}
        entries={config.collection_kinds}
        onChange={(collection_kinds) => patch({ collection_kinds })}
        make={(key) => ({ key, label: key })}
        below={(kind, set) => (
          <div className="pl-6">
            <CollectionFieldsEditor
              kind={kind}
              onChange={(fields) => set({ fields: fields.length === 0 ? undefined : fields })}
              problems={(key) => problemsAt(['collectionKind', kind.key], ['collectionField', key])}
            />
          </div>
        )}
      >
        {(kind, set) => (
          <LabelInput
            className="flex-1"
            label={kind.label}
            onChange={(label) => set({ label: label ?? '' })}
            aria-label={kind.key}
          />
        )}
      </KeyedList>

      <KeyedList<Mark>
        at="marks"
        label={t('editor.marks')}
        help={t('editor.marksHint')}
        entries={config.marks ?? []}
        onChange={(marks) => patch({ marks })}
        make={(key) => ({ key, label: key, colour: 'plain' })}
      >
        {(mark, set) => (
          <>
            <LabelInput
              className="flex-1"
              label={mark.label}
              onChange={(label) => set({ label: label ?? '' })}
              aria-label={t('editor.wordOf', { key: mark.key })}
            />
            <Select
              className="w-32"
              aria-label={t('editor.colourOf', { key: mark.key })}
              value={mark.colour}
              onChange={(colour) => set({ colour: colour as MarkColour })}
              options={colours}
            />
            <Select
              className="w-32"
              aria-label={t('editor.markIconOf', { key: mark.key })}
              placeholder={t('editor.actionIconNone')}
              value={mark.icon != null && MARK_ICON_NAMES.includes(mark.icon) ? mark.icon : ''}
              onChange={(icon) => set({ icon: icon === '' ? undefined : icon })}
              options={MARK_ICON_NAMES.map((name) => ({ value: name, label: name }))}
            />
          </>
        )}
      </KeyedList>

      {/* The five stops (FR-03): renamed here, and nothing else. Where a
          stop stands and what colour it wears is the line's - one scale for
          every craft - so a stop is neither added, nor removed, nor moved;
          until v0.119 each had a percentage and a colour to set, and a list
          that could be grown into a dial nobody could read. */}
      <KeyedList<Stage>
        at="stages"
        label={t('editor.stages')}
        help={t('editor.stagesHint')}
        entries={stagesOf(config)}
        onChange={(stages) => patch({ stages })}
        removable={false}
        movable={false}
      >
        {(stage, set) => (
          <>
            <StageDial stage={stage} size={16} />
            <LabelInput
              className="flex-1"
              label={stage.label}
              onChange={(label) => set({ label: label ?? '' })}
              aria-label={t('editor.wordOf', { key: stage.key })}
            />
          </>
        )}
      </KeyedList>

      {/* The types of the style dictionary, renamed and put in the order the
          dictionary reads them in. A type is not added here: what a type is -
          a picture, a phrase, a colour - decides which screens draw it. */}
      {(config.style_types ?? []).length > 0 && (
        <WordsEditor<StyleType>
          at="style_types"
          label={t('editor.styleTypes')}
          help={t('editor.styleTypesHint')}
          entries={config.style_types ?? []}
          onChange={(style_types) => patch({ style_types })}
          problems={(key) => problemsAt(['styleType', key])}
        />
      )}

      {/* A board taken out leaves the conceptions that laid it out. */}
      <BoardsEditor
        boards={config.boards ?? []}
        onChange={(boards) =>
          patch({
            boards,
            work_kinds: config.work_kinds.map((kind) =>
              kind.conception?.boards?.some((key) => !boards.some((board) => board.key === key))
                ? {
                    ...kind,
                    conception: {
                      ...kind.conception,
                      boards: kind.conception.boards.filter((key) =>
                        boards.some((board) => board.key === key),
                      ),
                    },
                  }
                : kind,
            ),
          })
        }
      />

      <OwnBlock fields={['rhythm']} of={config} onChange={patch}>
        <RhythmEditor config={config} onChange={(rhythm) => patch({ rhythm })} />
      </OwnBlock>
      <OwnBlock fields={['cover_ideas']} of={config} onChange={patch}>
        <CoverIdeasEditor config={config} onChange={(cover_ideas) => patch({ cover_ideas })} />
      </OwnBlock>
      <OwnBlock fields={['cover_references']} of={config} onChange={patch}>
        <CoverReferencesEditor
          config={config}
          onChange={(cover_references) => patch({ cover_references })}
        />
      </OwnBlock>
      <OwnBlock fields={['guard']} of={config} onChange={patch}>
        <GuardEditor config={config} onChange={(guard) => patch({ guard })} />
      </OwnBlock>
    </section>
  )
}
