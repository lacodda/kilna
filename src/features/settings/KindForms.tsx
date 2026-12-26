import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Judged, Kind, ProfileConfig, SceneBlock, WorkKind } from '@/lib/api/types'
import {
  anchorFields,
  briefRoles,
  type Form,
  FORMS,
  type FormWords,
  harvestRoles,
  hasForm,
  ideaFields,
  withForm,
  withoutForm,
} from '@/lib/kindForms'
import { queries } from '@/lib/query/queries'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Field, FieldGroup } from '@/components/ui/field'
import { NumberField } from '@/components/ui/number-field'
import { Switch } from '@/components/ui/switch'
import { KeyedList } from '@/features/settings/KeyedList'
import { WordsEditor } from '@/features/settings/KindWords'
import { LabelInput } from '@/features/settings/LabelInput'
import { OwnBlock } from '@/features/settings/OwnBlock'
import { useFooting } from '@/features/settings/standing'

interface Props {
  config: ProfileConfig
  kind: WorkKind
  onChange: (changes: Partial<WorkKind>) => void
}

/** The forms said by one word of the kind rather than by lists that say for
 *  themselves where they stand. */
const SAID = ['cover', 'frame', 'conception', 'lab', 'excerpt', 'scene_seconds'] as const

/**
 * What works of a kind have beside their text (v1.40): each form switched on
 * and off, and under them what the ones that are on are made of - the words
 * of a storyboard, what a conception is written in. Until now a kind was
 * given a form in the profile's document alone: written out, edited, read
 * back.
 *
 * A form switched off takes nothing from the works that have something in
 * it: they keep it, and the tab that shows it, and the row says how many.
 */
export function KindForms({ config, kind, onChange }: Props) {
  const { t } = useTranslation()
  const { onlyOwn } = useFooting()
  const saved = useProfile().config.work_kinds.find((one) => one.key === kind.key)
  const held = useQuery(queries.formsHeld()).data?.[kind.key]
  const word = (key: string, label: string): Kind => ({ key, label })
  const words: FormWords = {
    shots: [
      word('wide', t('editor.forms.shot.wide')),
      word('medium', t('editor.forms.shot.medium')),
      word('close', t('editor.forms.shot.close')),
      word('detail', t('editor.forms.shot.detail')),
    ],
    blocks: [
      {
        ...word('still', t('editor.forms.block.still')),
        hint: t('editor.forms.block.stillHint'),
        picture: true,
      },
      {
        ...word('motion', t('editor.forms.block.motion')),
        hint: t('editor.forms.block.motionHint'),
        picture: false,
      },
    ],
    brief: t('editor.forms.briefWord'),
  }
  const kept = (form: Form) => (form === 'excerpt' || hasForm(kind, form) ? 0 : (held?.[form] ?? 0))

  return (
    <div className="flex flex-col gap-5">
      <OwnBlock at={`work_kinds/${kind.key}`} fields={SAID} of={kind} onChange={onChange}>
        <FieldGroup label={t('editor.forms.label')} help={t('editor.forms.hint')}>
          <ul className="grid grid-cols-[repeat(auto-fill,minmax(min(17rem,100%),1fr))] gap-2">
            {FORMS.map((form) => (
              <li
                key={form}
                className="flex items-start gap-2 rounded-lg border border-line px-2.5 py-2"
              >
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="text-sm font-medium">{t(`editor.forms.name.${form}`)}</span>
                  <span className="text-xs text-dim">{t(`editor.forms.what.${form}`)}</span>
                  {kept(form) > 0 && (
                    <span className="text-xs text-warn">
                      {t('editor.forms.kept', { count: kept(form) })}
                    </span>
                  )}
                </span>
                <Switch
                  checked={hasForm(kind, form)}
                  onCheckedChange={(on) =>
                    onChange(on ? withForm(config, kind, form, words, saved) : withoutForm(form))
                  }
                  aria-label={t(`editor.forms.name.${form}`)}
                />
              </li>
            ))}
          </ul>
        </FieldGroup>
      </OwnBlock>

      {hasForm(kind, 'storyboard') && <Storyboard kind={kind} onChange={onChange} />}
      {!onlyOwn && kind.conception != null && (
        <ConceptionForm config={config} kind={kind} onChange={onChange} />
      )}
      {!onlyOwn && kind.lab != null && <LabForm config={config} kind={kind} onChange={onChange} />}
    </div>
  )
}

/** The words of a storyboard: the kinds of shot, the layers, the prompts a
 *  scene carries, and how long it lasts. */
function Storyboard({ kind, onChange }: Omit<Props, 'config'>) {
  const { t } = useTranslation()
  const { onlyOwn } = useFooting()
  const place = `work_kinds/${kind.key}`
  const lasts = kind.scene_seconds ?? null

  return (
    <>
      <KeyedList<SceneBlock>
        at={`${place}/scene_blocks`}
        label={t('editor.sceneBlocks')}
        help={t('editor.forms.blocksHint')}
        entries={kind.scene_blocks ?? []}
        onChange={(scene_blocks) => onChange({ scene_blocks })}
        make={(key) => ({ key, label: key, picture: false })}
        below={(block, set) => (
          <LabelInput
            className="ml-6 w-auto"
            optional
            label={block.hint}
            placeholder={t('editor.forms.blockHint')}
            aria-label={t('editor.forms.blockHintOf', { key: block.key })}
            onChange={(hint) => set({ hint })}
          />
        )}
      >
        {(block, set) => (
          <>
            <LabelInput
              className="flex-1"
              label={block.label}
              onChange={(label) => set({ label: label ?? '' })}
              aria-label={block.key}
            />
            {/* One block says what the picture shows, and a scene's frame is
                built around it: marked here, the mark leaves the other. */}
            <Switch
              checked={block.picture ?? false}
              onCheckedChange={(picture) =>
                onChange({
                  scene_blocks: (kind.scene_blocks ?? []).map((one) => ({
                    ...one,
                    picture: one.key === block.key ? picture : picture ? false : one.picture,
                  })),
                })
              }
              aria-label={t('editor.forms.pictureOf', { key: block.key })}
            >
              {t('editor.forms.picture')}
            </Switch>
          </>
        )}
      </KeyedList>
      <WordsEditor
        at={`${place}/shot_types`}
        label={t('editor.shotTypes')}
        entries={kind.shot_types ?? []}
        onChange={(shot_types) => onChange({ shot_types })}
        make={(key) => ({ key, label: key })}
      />
      <WordsEditor
        at={`${place}/layers`}
        label={t('editor.layers')}
        help={t('editor.layersHint')}
        entries={kind.layers ?? []}
        onChange={(layers) => onChange({ layers })}
        make={(key) => ({ key, label: key })}
      />
      {!onlyOwn && (
        <FieldGroup label={t('editor.forms.lasts')} help={t('editor.forms.lastsHint')}>
          <div className="flex flex-wrap items-center gap-2 text-sm text-dim">
            <NumberField
              className="w-24"
              hideStepper
              min={0.5}
              step={0.5}
              value={lasts?.min ?? null}
              placeholder={t('editor.forms.any')}
              aria-label={t('editor.forms.shortest')}
              onValueChange={(min) =>
                onChange({
                  scene_seconds:
                    min === null ? null : { min, max: Math.max(min, lasts?.max ?? min) },
                })
              }
            />
            <span aria-hidden>–</span>
            <NumberField
              className="w-24"
              hideStepper
              min={0.5}
              step={0.5}
              value={lasts?.max ?? null}
              placeholder={t('editor.forms.any')}
              aria-label={t('editor.forms.longest')}
              onValueChange={(max) =>
                onChange({
                  scene_seconds:
                    max === null ? null : { min: Math.min(max, lasts?.min ?? max), max },
                })
              }
            />
            <span>{t('editor.forms.seconds')}</span>
          </div>
        </FieldGroup>
      )}
    </>
  )
}

/** What a conception is written in, what it is refined into, and what goes
 *  beside it to whoever writes the work. */
function ConceptionForm({ config, kind, onChange }: Props) {
  const { t } = useTranslation()
  const conception = kind.conception!
  const set = (changes: Partial<typeof conception>) =>
    onChange({ conception: { ...conception, ...changes } })
  const roles = kind.version_roles ?? []
  const briefs = briefRoles(kind)
  const others = roles.filter((role) => role.key !== conception.brief)
  const boards = config.boards ?? []

  return (
    <FieldGroup label={t('editor.forms.name.conception')} help={t('editor.forms.conceptionHint')}>
      <div className="flex flex-col gap-3 rounded-xl border border-line p-3">
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label={t('editor.forms.brief')}>
            <Select
              aria-label={t('editor.forms.brief')}
              value={conception.brief}
              onChange={(brief) =>
                set({ brief, with: (conception.with ?? []).filter((role) => role !== brief) })
              }
              options={roles
                .filter((role) => briefs.includes(role.key))
                .map((role) => ({ value: role.key, label: sayLabel(role.label) }))}
            />
          </Field>
          <Field label={t('editor.forms.idea')}>
            <Select
              aria-label={t('editor.forms.idea')}
              placeholder={t('editor.forms.ideaNone')}
              value={conception.idea ?? ''}
              onChange={(idea) => set({ idea: idea === '' ? undefined : idea })}
              options={ideaFields(config, kind).map((field) => ({
                value: field.key,
                label: sayLabel(field.label),
              }))}
            />
          </Field>
        </div>
        {others.length > 0 && (
          <Picked
            label={t('editor.forms.with')}
            entries={others}
            value={conception.with ?? []}
            onChange={(next) => set({ with: next })}
          />
        )}
        {boards.length > 0 && (
          <Picked
            label={t('editor.forms.boards')}
            entries={boards}
            value={conception.boards ?? []}
            onChange={(next) => set({ boards: next })}
          />
        )}
      </div>
    </FieldGroup>
  )
}

/** Where what is kept of an experiment goes, and what every trial holds to. */
function LabForm({ config, kind, onChange }: Props) {
  const { t } = useTranslation()
  const lab = kind.lab!
  const options = (entries: readonly Kind[]) =>
    entries.map((entry) => ({ value: entry.key, label: sayLabel(entry.label) }))
  return (
    <FieldGroup label={t('editor.forms.name.lab')} help={t('editor.forms.labHint')}>
      <div className="grid gap-3 rounded-xl border border-line p-3 sm:grid-cols-2">
        <Field label={t('editor.forms.harvest')}>
          <Select
            aria-label={t('editor.forms.harvest')}
            placeholder={t('editor.forms.harvestNone')}
            value={lab.harvest ?? ''}
            onChange={(harvest) =>
              onChange({ lab: { ...lab, harvest: harvest === '' ? undefined : harvest } })
            }
            options={options(harvestRoles(config, kind))}
          />
        </Field>
        <Field label={t('editor.forms.anchors')}>
          <Select
            aria-label={t('editor.forms.anchors')}
            placeholder={t('editor.forms.anchorsNone')}
            value={lab.anchors ?? ''}
            onChange={(anchors) =>
              onChange({ lab: { ...lab, anchors: anchors === '' ? undefined : anchors } })
            }
            options={options(anchorFields(config, kind))}
          />
        </Field>
        <Field label={t('editor.forms.judged')}>
          <Select
            aria-label={t('editor.forms.judged')}
            value={lab.judged ?? 'heard'}
            onChange={(judged) => onChange({ lab: { ...lab, judged: judged as Judged } })}
            options={[
              { value: 'heard', label: t('editor.forms.judgedHeard') },
              { value: 'read', label: t('editor.forms.judgedRead') },
            ]}
          />
        </Field>
      </div>
    </FieldGroup>
  )
}

/** Entries picked by chips, kept in the order they are listed in. */
function Picked({
  label,
  entries,
  value,
  onChange,
}: {
  label: string
  entries: readonly Kind[]
  value: readonly string[]
  onChange: (value: string[]) => void
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <span className="caption">{label}</span>
      <ChipGroup
        multiple
        aria-label={label}
        value={[...value]}
        onValueChange={(next) =>
          onChange(entries.map((entry) => entry.key).filter((key) => next.includes(key)))
        }
      >
        {entries.map((entry) => (
          <Chip key={entry.key} value={entry.key}>
            {sayLabel(entry.label)}
          </Chip>
        ))}
      </ChipGroup>
    </div>
  )
}
