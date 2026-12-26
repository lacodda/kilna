import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { open } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { sayReason } from '@/lib/errors'
import { setPluginEnabled, setPluginSetting } from '@/lib/api/plugins'
import type { JsonValue, Plugin, PluginSetting } from '@/lib/api/types'
import { openExternal } from '@/lib/link'
import { inLanguage } from '@/lib/pluginWords'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { Copyable } from '@/components/ui/copyable'
import { EmptyState } from '@/components/ui/empty-state'
import { Field, FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { NumberField } from '@/components/ui/number-field'
import { toStep } from '@/lib/step'
import { Skeleton } from '@/components/ui/skeleton'
import { StatusDot } from '@/components/ui/status-dot'
import { Switch } from '@/components/ui/switch'
import { Select } from '@/components/AppSelect'
import { sayQuota } from '@/components/PluginQuotas'
import { PublisherAccount, ServiceAccount } from '@/features/settings/PublisherAccount'

/** The page that says how a plugin is written. */
const GUIDE = 'https://lacodda.github.io/kilna/guides/writing-a-plugin/'

/**
 * The plugins on this machine (v0.108): what each is, whether it can run, where
 * its commands stand, and what can be set for it.
 *
 * Until now a plugin that could not run said why in the head of every work, and
 * one that could was known only by its buttons. Here each has a place: turned
 * off, it offers nothing and stays listed; its settings are drawn from what its
 * manifest declares, and what is shown is what a run is told.
 */
export function PluginsSection() {
  const { t } = useTranslation()
  const plugins = useQuery(queries.plugins())
  const folder = useQuery({ ...queries.pluginsFolder(), staleTime: Infinity })

  const reveal = () => {
    if (folder.data != null) {
      revealItemInDir(folder.data).catch((cause: unknown) => say.failed(cause))
    }
  }

  const installed = plugins.data ?? []

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <FieldGroup label={t('plugins.folder')} help={t('plugins.folderHint')}>
        {folder.data == null ? (
          <Skeleton className="h-3 w-72" />
        ) : (
          <code className="selectable font-mono text-xs break-all text-text">{folder.data}</code>
        )}
        <div className="flex flex-wrap gap-2">
          <Button disabled={folder.data == null} onClick={reveal}>
            {t('plugins.showFolder')}
          </Button>
          {/* A plugin dropped in the folder a moment ago is what this is for:
              the list is only read when asked. */}
          <Button
            variant="ghost"
            disabled={plugins.isFetching}
            onClick={() => {
              void plugins.refetch()
            }}
          >
            {t('plugins.lookAgain')}
          </Button>
        </div>
      </FieldGroup>

      {plugins.isPending ? (
        <Skeleton className="h-24 w-full" />
      ) : installed.length === 0 ? (
        <EmptyState
          title={t('plugins.noneTitle')}
          body={t('plugins.noneBody')}
          action={
            <Button
              onClick={() => {
                void openExternal(GUIDE)
              }}
            >
              {t('plugins.guide')}
            </Button>
          }
        />
      ) : (
        <ul className="flex flex-col gap-2.5">
          {installed.map((plugin) => (
            <PluginBlock key={plugin.executable} plugin={plugin} folded={installed.length > 1} />
          ))}
        </ul>
      )}
    </div>
  )
}

/**
 * Put what was just answered on the screen at once. The list behind it is read
 * by asking every plugin, and one that does not answer would otherwise hold a
 * switch for its limit; the refetch that follows says the same thing.
 */
function useWritePlugin(executable: string) {
  const client = useQueryClient()
  return (change: (plugin: Plugin) => Plugin) => {
    client.setQueryData<Plugin[]>(keys.plugins, (list) =>
      list?.map((plugin) => (plugin.executable === executable ? change(plugin) : plugin)),
    )
  }
}

/** One plugin: its name and state in the bar, then what it offers and takes. */
/** How many fields a plugin shows open among several plugins (v0.163). */
const FOLD_AFTER = 2

function PluginBlock({ plugin, folded }: { plugin: Plugin; folded: boolean }) {
  const { t, i18n } = useTranslation()
  const manifest = plugin.manifest
  const write = useWritePlugin(plugin.executable)
  // What its service was spent this month, as its runs said (v0.158).
  const quotas = useQuery(queries.pluginQuotas())
  const spent = quotas.data?.[plugin.executable]

  const newer = useQuery(queries.updates()).data?.find((one) => one.name === plugin.executable)

  const toggle = useAppMutation({
    mutationFn: (enabled: boolean) => setPluginEnabled(plugin.executable, enabled),
    failure: 'plugins.saveFailed',
    refresh: [keys.plugins, keys.checks],
    onSuccess: (_, enabled) => write((now) => ({ ...now, enabled })),
  })

  const state = !plugin.usable
    ? { status: 'bad' as const, label: t('plugins.state.unusable') }
    : plugin.enabled
      ? { status: 'good' as const, label: t('plugins.state.on') }
      : { status: 'neutral' as const, label: t('plugins.state.off') }

  const description =
    manifest === null
      ? null
      : inLanguage(i18n.language, manifest.description ?? '', manifest.descriptions)

  return (
    <li
      data-plugin={plugin.executable}
      className="flex flex-col gap-3 rounded-md border border-line bg-softer px-3.5 py-3"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="font-semibold text-text">{plugin.executable}</span>
        {manifest !== null && (
          <span className="font-mono text-xs text-dim tabular-nums">{manifest.version}</span>
        )}
        <StatusDot status={state.status} label={state.label} showLabel />
        {newer !== undefined && newer.url !== null && (
          <Button size="xs" onClick={() => void openExternal(newer.url!)}>
            {t('about.download', { version: newer.version })}
          </Button>
        )}
        <Switch
          className="ml-auto"
          checked={plugin.enabled}
          disabled={toggle.isPending}
          onCheckedChange={(enabled) => toggle.mutate(enabled)}
        >
          {t('plugins.enabled')}
        </Switch>
      </div>

      {description !== null && description !== '' && (
        <p className="text-sm text-dim">{description}</p>
      )}
      {spent?.map((unit) => (
        <p key={unit.unit} className="text-sm text-dim">
          {sayQuota(unit, t)}
        </p>
      ))}
      {/* Why it cannot run, said from the key the backend names (v0.112):
          until then the sentence came built, and in English. */}
      {plugin.reason !== null && (
        <p className="text-sm break-words text-bad">{sayReason(plugin.reason)}</p>
      )}

      {manifest !== null && manifest.commands.length > 0 && (
        <dl className="grid grid-cols-[minmax(0,14rem)_minmax(0,1fr)] gap-x-3 gap-y-0.5 text-sm">
          {manifest.commands.map((command) => (
            <div key={command.key} className="contents">
              <dt className="truncate text-text">
                {inLanguage(i18n.language, command.label, command.labels)}
              </dt>
              <dd className="text-dim">
                {t(`plugins.where.${command.target}`)}
                {command.batch === true && ` · ${t('plugins.batch')}`}
              </dd>
            </div>
          ))}
        </dl>
      )}

      {/* The account a plugin works on (v0.240), over its settings: nothing
          it offers runs until it is signed in. */}
      <ServiceAccount plugin={plugin} />

      {manifest !== null &&
        manifest.settings.length > 0 &&
        // Among several plugins a long form is folded to its heading
        // (v0.163): the list reads plugin by plugin, and a plugin's fields
        // open where they are asked for.
        (folded && manifest.settings.length > FOLD_AFTER ? (
          <details className="border-t border-line pt-3">
            <summary className="caption cursor-pointer">
              {t('plugins.settingsFolded', { count: manifest.settings.length })}
            </summary>
            <div className="mt-3 flex max-w-105 flex-col gap-3">
              {manifest.settings.map((setting) => (
                <SettingField key={setting.key} plugin={plugin} setting={setting} />
              ))}
            </div>
          </details>
        ) : (
          <div className="flex flex-col gap-3 border-t border-line pt-3">
            <h3 className="caption">{t('plugins.settings')}</h3>
            <div className="flex max-w-105 flex-col gap-3">
              {manifest.settings.map((setting) => (
                <SettingField key={setting.key} plugin={plugin} setting={setting} />
              ))}
            </div>
          </div>
        ))}

      {/* The platform it puts releases out on, and the open space's
          account there (v0.224). */}
      <PublisherAccount plugin={plugin} />

      {/* Where it lies, a press from the clipboard (v0.163). */}
      <Copyable
        className="self-start font-mono text-xs break-all text-faint"
        label={t('plugins.copyPath')}
        copiedLabel={t('plugins.pathCopied')}
      >
        {plugin.path}
      </Copyable>
    </li>
  )
}

/**
 * One setting, drawn from what the manifest says it is.
 *
 * Shows what a run would be told: what was set here, or the plugin's default.
 * A value set here can be taken back, and from then on follows the plugin's
 * default again, whatever its next release makes it.
 */
function SettingField({ plugin, setting }: { plugin: Plugin; setting: PluginSetting }) {
  const { t, i18n } = useTranslation()
  const label = inLanguage(i18n.language, setting.label, setting.labels)
  const help = inLanguage(i18n.language, setting.description ?? '', setting.descriptions)
  const isSet = plugin.settings[setting.key] !== undefined
  const value = plugin.settings[setting.key] ?? setting.default ?? null

  const write = useWritePlugin(plugin.executable)

  const save = useAppMutation({
    mutationFn: (next: JsonValue | null) => setPluginSetting(plugin.executable, setting.key, next),
    failure: 'plugins.saveFailed',
    refresh: [keys.plugins, keys.checks],
    onSuccess: (_, next) =>
      write((now) => {
        const settings = { ...now.settings }
        if (next === null) delete settings[setting.key]
        else settings[setting.key] = next
        return { ...now, settings }
      }),
  })

  const hint = help === '' ? undefined : help

  return (
    <div className="flex flex-col gap-1">
      <SettingControl
        setting={setting}
        label={label}
        hint={hint}
        value={value}
        busy={save.isPending}
        onSettle={(next) => save.mutate(next)}
        language={i18n.language}
      />
      {isSet && (
        <Button
          size="xs"
          variant="ghost"
          className="self-start"
          disabled={save.isPending}
          onClick={() => save.mutate(null)}
        >
          {t('plugins.backToDefault')}
        </Button>
      )}
    </div>
  )
}

/** The control a setting's type asks for. */
function SettingControl({
  setting,
  label,
  hint,
  value,
  busy,
  onSettle,
  language,
}: {
  setting: PluginSetting
  label: string
  hint: string | undefined
  value: JsonValue | null
  busy: boolean
  onSettle: (next: JsonValue) => void
  language: string
}) {
  switch (setting.type) {
    case 'boolean':
      return (
        <Field label={label} help={hint} beside>
          <Switch
            checked={value === true}
            disabled={busy}
            onCheckedChange={(checked) => onSettle(checked)}
          />
        </Field>
      )
    case 'number':
      return (
        <NumberSetting
          // Keyed by what stands: taking a value back puts the default in the box.
          key={String(value)}
          label={label}
          help={hint}
          stored={typeof value === 'number' ? value : null}
          min={setting.min}
          max={setting.max}
          step={setting.step}
          onSettle={onSettle}
        />
      )
    case 'choice':
      return (
        <FieldGroup label={label} help={hint}>
          <Select
            aria-label={label}
            value={typeof value === 'string' ? value : ''}
            onChange={onSettle}
            options={setting.options.map((option) => ({
              value: option.value,
              label: inLanguage(language, option.label, option.labels),
            }))}
          />
        </FieldGroup>
      )
    case 'file':
    case 'folder':
      return (
        <PathSetting
          key={String(value)}
          label={label}
          help={hint}
          stored={typeof value === 'string' ? value : ''}
          folder={setting.type === 'folder'}
          extensions={setting.type === 'file' ? (setting.extensions ?? []) : []}
          busy={busy}
          onSettle={onSettle}
        />
      )
    case 'text':
      return (
        <TextSetting
          key={String(value)}
          label={label}
          help={hint}
          stored={typeof value === 'string' ? value : ''}
          secret={setting.secret === true}
          onSettle={onSettle}
        />
      )
  }
}

/** A number, saved on leaving: each arrow press is not a save of its own. An
 *  emptied box is not a value, and goes back to what stands. */
function NumberSetting({
  label,
  help,
  stored,
  min,
  max,
  step,
  onSettle,
}: {
  label: string
  help: ReactNode
  stored: number | null
  min?: number
  max?: number
  step?: number
  onSettle: (next: number) => void
}) {
  const [draft, setDraft] = useState(stored)

  return (
    <Field label={label} help={help}>
      <div
        onBlur={() => {
          if (draft === null) {
            setDraft(stored)
            return
          }
          const held = toStep(draft, step, min, max)
          if (held !== draft) setDraft(held)
          if (held !== stored) onSettle(held)
        }}
      >
        <NumberField value={draft} min={min} max={max} step={step} onValueChange={setDraft} />
      </div>
    </Field>
  )
}

/** A line of text, saved on leaving or on Enter. A secret is typed unseen,
 *  and what stands of it comes as a mask: that it is set, never what. */
function TextSetting({
  label,
  help,
  stored,
  secret,
  onSettle,
}: {
  label: string
  help: ReactNode
  stored: string
  secret: boolean
  onSettle: (next: string) => void
}) {
  const [draft, setDraft] = useState(stored)
  const settle = () => {
    if (draft !== stored) onSettle(draft)
  }

  return (
    <Field label={label} help={help}>
      <Input
        type={secret ? 'password' : 'text'}
        autoComplete={secret ? 'off' : undefined}
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={settle}
        onKeyDown={(event) => {
          if (event.key === 'Enter') settle()
          if (event.key === 'Escape') setDraft(stored)
        }}
      />
    </Field>
  )
}

/** A path on this machine (v0.257, wish 10365): chosen in the system's
 *  dialog - a file's offering the endings its plugin reads - or written by
 *  hand, saved on leaving or on Enter. A path the dialog answers with is
 *  saved at once: the choice is the gesture. */
function PathSetting({
  label,
  help,
  stored,
  folder,
  extensions,
  busy,
  onSettle,
}: {
  label: string
  help: ReactNode
  stored: string
  folder: boolean
  extensions: string[]
  busy: boolean
  onSettle: (next: string) => void
}) {
  const { t } = useTranslation()
  const [draft, setDraft] = useState(stored)
  const settle = () => {
    if (draft !== stored) onSettle(draft)
  }
  const choose = async () => {
    try {
      const chosen = await open({
        directory: folder,
        title: label,
        defaultPath: draft.trim() === '' ? undefined : draft.trim(),
        filters: folder || extensions.length === 0 ? undefined : [{ name: label, extensions }],
      })
      if (typeof chosen !== 'string') return
      setDraft(chosen)
      if (chosen !== stored) onSettle(chosen)
    } catch (cause) {
      say.failed(cause)
    }
  }

  return (
    <FieldGroup label={label} help={help}>
      <div className="flex min-w-0 items-center gap-2">
        <Input
          aria-label={label}
          className="min-w-0 flex-1 font-mono text-xs"
          spellCheck={false}
          placeholder={folder ? t('plugins.path.noFolder') : t('plugins.path.noFile')}
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={settle}
          onKeyDown={(event) => {
            if (event.key === 'Enter') settle()
            if (event.key === 'Escape') setDraft(stored)
          }}
        />
        <Button
          size="sm"
          className="shrink-0"
          disabled={busy}
          onClick={() => {
            void choose()
          }}
        >
          {t('plugins.path.choose')}
        </Button>
      </div>
    </FieldGroup>
  )
}
