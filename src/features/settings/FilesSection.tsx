import { type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { nameExample } from '@/lib/api/folders'
import type {
  Bringing,
  DuplicatesAction,
  DuplicatesScope,
  FilesConfig,
  FilesView,
  Naming,
  ProfileConfig,
  Subfolders,
  Work,
} from '@/lib/api/types'
import { VIEWS } from '@/lib/fileList'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { Select } from '@/components/AppSelect'
import { Checkbox } from '@/components/ui/checkbox'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { TagInput } from '@/components/ui/tag-input'
import { Section } from '@/features/cover/Section'
import { MediaFolderField } from '@/features/settings/MediaFolderField'
import { say } from '@/lib/useProfile'
import { DuplicatesField } from '@/features/settings/Upkeep'
import { useProfileDraft } from '@/features/settings/useProfileDraft'

/** The variables a template fills, by their English names. */
const VARIABLES = ['title', 'kind', 'role', 'n', 'date', 'original'] as const
const SUBFOLDERS: readonly (keyof Subfolders)[] = ['cover', 'candidate', 'video', 'audio', 'raw']
/** The languages a file's role can be said in: the window's, or one pinned. */
const LANGUAGES = ['window', 'en', 'ru'] as const

/**
 * How the space keeps its works' files (v0.191): where its media folder is
 * on this machine, how the Files tab opens and what it never lists, how a
 * file from elsewhere comes in and where it lands, what it is called there,
 * and what a file the space already has becomes.
 *
 * All of it but the media folder is the profile's, edited in its draft and
 * saved from the bar at the foot of the pane, as the profile is; the media
 * folder is this machine's and is kept as soon as it is chosen.
 */
export function FilesSection() {
  const { t } = useTranslation()
  const { config, edit } = useProfileDraft()
  const fallback = useQuery(queries.filesConfigDefault()).data
  const files = config.files ?? fallback

  const change = (patch: Partial<FilesConfig>) => {
    if (files === undefined) return
    edit((current) => ({ ...current, files: { ...(current.files ?? files), ...patch } }))
  }

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <MediaFolderField />
      {files !== undefined && (
        <>
          <Section
            id="files.look"
            title={t('filesSettings.look')}
            hint={t('filesSettings.lookHint')}
          >
            <Row label={t('filesSettings.view')}>
              <Select
                aria-label={t('filesSettings.view')}
                className="w-48"
                value={files.view}
                options={VIEWS.map((view) => ({ value: view, label: t(`files.view.${view}`) }))}
                onChange={(next) =>
                  change({ view: VIEWS.find((view) => view === next) ?? ('tiles' as FilesView) })
                }
              />
            </Row>
            <Row label={t('filesSettings.hidden')} wide>
              <TagInput
                size="sm"
                aria-label={t('filesSettings.hidden')}
                value={files.hidden}
                placeholder={t('filesSettings.hiddenPlaceholder')}
                removeLabel={(tag) => t('filesSettings.hiddenRemove', { tag })}
                onValueChange={(hidden) => change({ hidden })}
                className="font-mono"
              />
            </Row>
            <p className="text-xs text-dim">{t('filesSettings.hiddenHint')}</p>
          </Section>

          <Section
            id="files.bring"
            title={t('filesSettings.bring')}
            hint={t('filesSettings.bringHint')}
          >
            <RadioGroup
              aria-label={t('filesSettings.bring')}
              value={files.bring}
              onValueChange={(value) => change({ bring: value as Bringing })}
            >
              {(['copy', 'move'] as const).map((way) => (
                <Radio key={way} value={way}>
                  <Choice
                    label={t(`filesSettings.bringAs.${way}`)}
                    hint={t(`filesSettings.bringAs.${way}Hint`)}
                  />
                </Radio>
              ))}
            </RadioGroup>
            <p className="pt-2 text-xs text-dim">{t('filesSettings.subfoldersHint')}</p>
            {SUBFOLDERS.map((role) => (
              <Row key={role} label={t(`filesSettings.subfolder.${role}`)}>
                <Input
                  aria-label={t(`filesSettings.subfolder.${role}`)}
                  className="w-64 font-mono"
                  value={files.subfolders[role]}
                  placeholder={t('filesSettings.subfolderTop')}
                  onChange={(event) =>
                    change({ subfolders: { ...files.subfolders, [role]: event.target.value } })
                  }
                />
              </Row>
            ))}
          </Section>

          <Section
            id="files.naming"
            title={t('filesSettings.naming')}
            hint={t('filesSettings.namingHint')}
          >
            <NamingFields
              config={config}
              naming={files.naming}
              onChange={(patch) => change({ naming: { ...files.naming, ...patch } })}
            />
          </Section>

          <Section
            id="files.duplicates"
            title={t('filesSettings.duplicates')}
            hint={t('filesSettings.duplicatesHint')}
          >
            <p className="text-xs text-dim">{t('filesSettings.scope')}</p>
            <RadioGroup
              aria-label={t('filesSettings.scope')}
              value={files.duplicates.scope}
              onValueChange={(value) =>
                change({
                  duplicates: {
                    scope: value as DuplicatesScope,
                    // A link joins a file of another work: looking at the
                    // work alone, there is none to join.
                    action:
                      value === 'work' && files.duplicates.action === 'link'
                        ? 'skip'
                        : files.duplicates.action,
                  },
                })
              }
            >
              {(['work', 'space'] as const).map((scope) => (
                <Radio key={scope} value={scope}>
                  <Choice
                    label={t(`filesSettings.scopeIs.${scope}`)}
                    hint={t(`filesSettings.scopeIs.${scope}Hint`)}
                  />
                </Radio>
              ))}
            </RadioGroup>
            <p className="pt-2 text-xs text-dim">{t('filesSettings.action')}</p>
            <RadioGroup
              aria-label={t('filesSettings.action')}
              value={files.duplicates.action}
              onValueChange={(value) =>
                change({ duplicates: { ...files.duplicates, action: value as DuplicatesAction } })
              }
            >
              {(['skip', 'ask', 'link'] as const).map((action) => (
                <Radio
                  key={action}
                  value={action}
                  disabled={action === 'link' && files.duplicates.scope === 'work'}
                >
                  <Choice
                    label={t(`filesSettings.actionIs.${action}`)}
                    hint={t(`filesSettings.actionIs.${action}Hint`)}
                  />
                </Radio>
              ))}
            </RadioGroup>
            {/* The files the space holds twice already (v0.190): found and
                cleaned up here, beside the rule that keeps more from coming
                in (v0.191). */}
            <DuplicatesField />
          </Section>
        </>
      )}
    </div>
  )
}

/** What a file is called: by the template or as it came, the template with
 *  its variables and a live example, the language and the tails. */
function NamingFields({
  config,
  naming,
  onChange,
}: {
  config: ProfileConfig
  naming: Naming
  onChange: (patch: Partial<Naming>) => void
}) {
  const { t } = useTranslation()
  // The example is a still of the work last touched, as a generator named
  // it - a space with no work yet names one of kilna's.
  const latest = useQuery(queries.works()).data?.reduce<Work | undefined>(
    (newest, work) => (newest === undefined || work.updated_at > newest.updated_at ? work : newest),
    undefined,
  )
  const kind = config.work_kinds.find((one) => one.key === latest?.kind)
  const file = {
    title: latest?.title ?? t('filesSettings.example.title'),
    kind: kind === undefined ? t('filesSettings.example.kind') : say(kind.label, naming.language),
    role: 'still',
    original: 'img_7fc71227',
  }
  const example = useQuery({
    queryKey: keys.nameExample(naming, file),
    queryFn: () => nameExample(naming, file),
    placeholderData: keepPreviousData,
  })
  const unknown = example.data?.unknown ?? []

  return (
    <div className="flex flex-col gap-2">
      <Checkbox
        checked={naming.by_template}
        onCheckedChange={(on) => onChange({ by_template: on })}
      >
        {t('filesSettings.byTemplate')}
      </Checkbox>
      <Row label={t('filesSettings.template')} wide>
        <Input
          aria-label={t('filesSettings.template')}
          className="w-full font-mono"
          disabled={!naming.by_template}
          value={naming.template}
          onChange={(event) => onChange({ template: event.target.value })}
        />
      </Row>
      {naming.by_template && (
        <Row label={t('filesSettings.variables')} wide>
          {/* A variable put at the end of the template: in the language the
              window speaks, which the template reads as well as English. A
              button each, not a chip that switches: it does, it is not on. */}
          <div
            role="group"
            aria-label={t('filesSettings.variables')}
            className="flex flex-wrap gap-1"
          >
            {VARIABLES.map((variable) => {
              const word = `{${t(`files.naming.variable.${variable}`)}}`
              return (
                <Button
                  key={variable}
                  size="xs"
                  variant="soft"
                  className="font-mono"
                  onClick={() => onChange({ template: `${naming.template}${word}` })}
                >
                  {word}
                </Button>
              )
            })}
          </div>
        </Row>
      )}
      {naming.by_template && <p className="text-xs text-dim">{t('filesSettings.variablesHint')}</p>}
      <Row label={t('filesSettings.example.label')} wide>
        <code className="selectable font-mono text-sm text-text" aria-live="polite">
          {example.data === undefined ? '…' : `${example.data.name}.jpg`}
        </code>
      </Row>
      {unknown.length > 0 && (
        <p className="text-xs text-bad" role="status">
          {t('filesSettings.unknown', { names: unknown.map((name) => `{${name}}`).join(', ') })}
        </p>
      )}
      <Row label={t('filesSettings.language')}>
        <Select
          aria-label={t('filesSettings.language')}
          className="w-48"
          disabled={!naming.by_template}
          value={naming.language ?? 'window'}
          options={LANGUAGES.map((language) => ({
            value: language,
            label: t(`filesSettings.languageIs.${language}`),
          }))}
          onChange={(next) => onChange({ language: next === 'window' ? undefined : next })}
        />
      </Row>
      <Checkbox
        checked={naming.strip_tails}
        onCheckedChange={(on) => onChange({ strip_tails: on })}
      >
        {t('filesSettings.stripTails')}
      </Checkbox>
      <p className="text-xs text-dim">{t('filesSettings.stripTailsHint')}</p>
    </div>
  )
}

/** A choice and the line that says what it does. */
function Choice({ label, hint }: { label: string; hint: string }) {
  return (
    <span className="flex flex-col">
      <span className="text-sm text-text">{label}</span>
      <span className="text-xs text-dim">{hint}</span>
    </span>
  )
}

function Row({
  label,
  wide = false,
  children,
}: {
  label: string
  wide?: boolean
  children: ReactNode
}) {
  // A row, not a `<label>`: the control names itself, and a label around a
  // group of chips would forward a click on its words to the first chip.
  return (
    <div className="flex flex-wrap items-center gap-2 text-sm">
      <span aria-hidden className="w-40 shrink-0 text-dim">
        {label}
      </span>
      <div className={wide ? 'min-w-64 flex-1' : undefined}>{children}</div>
    </div>
  )
}
