import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import i18n from '@/i18n'
import type {
  BuildSources,
  Endings,
  FileSubject,
  JsonValue,
  Plugin,
  KeptTake,
  PluginBatchReport,
  PluginMonthQuota,
  PluginProgress,
  PluginReply,
  WorkTakes,
} from '@/lib/api/types'

// Plugins: programs beside kilna that act on a work.

/** Where a plugin's command is offered: a release, a work's head, a work's Cuts
 *  tab, its Score tab, its Cover tab (v0.158), a trial of an experiment's
 *  board (v0.231), the space's own data (v1.40), or a work's checklist before it
 *  goes out (v1.40). */
export type PluginTarget =
  'release' | 'work' | 'cuts' | 'score' | 'cover' | 'trial' | 'import' | 'export' | 'check'

/** A target that is a row of the space, run by a button on it. */
export type RowTarget = Exclude<PluginTarget, 'import' | 'export' | 'check'>

export const listPlugins = () => invoke<Plugin[]>('list_plugins')

/** Where a plugin is put to be found; made if it is not there yet. */
export const pluginsFolder = () => invoke<string>('plugins_folder')

/** Turn a plugin on or off. What was set for it stays. */
export const setPluginEnabled = (executable: string, enabled: boolean) =>
  invoke<void>('set_plugin_enabled', { executable, enabled })

/** Set one setting of a plugin; null puts it back to the plugin's default. */
export const setPluginSetting = (executable: string, key: string, value: JsonValue | null) =>
  invoke<void>('set_plugin_setting', { executable, key, value })

/** Run a command. `run` names this run, so its progress can be told from
 *  another's and it can be stopped (v0.101). The plugin is told the window's
 *  language, and speaks it back (v0.176). */
export const runPlugin = (
  executable: string,
  command: string,
  target: RowTarget,
  id: string,
  run: string,
) =>
  invoke<PluginReply>('run_plugin', {
    executable,
    command,
    target,
    id,
    run,
    language: i18n.language,
  })

/** Run a command on files from disk rather than on a work (v0.176): the
 *  Tools screen's render of a picture over a track, into a work or a file,
 *  and its measure of the track. What it returns as fields comes back in the
 *  reply and is kept nowhere. */
export const runPluginOnFiles = (
  executable: string,
  command: string,
  files: FileSubject,
  run: string,
) =>
  invoke<PluginReply>('run_plugin_on_files', {
    executable,
    command,
    files,
    run,
    language: i18n.language,
  })

/** What a work's simple video is built from: its picture and its track (v0.149). */
export const buildSources = (workId: string) => invoke<BuildSources>('build_sources', { workId })
/** How long a track plays, in seconds, as its own file says it; `null` when
 *  the file does not. */
export const trackLength = (path: string) => invoke<number | null>('track_length', { path })

/** The endings a simple video's picture and track can have (v0.176). */
export const buildEndings = () => invoke<Endings>('build_endings')

/** Stop a run before it finishes. */
export const cancelPlugin = (run: string) => invoke<void>('cancel_plugin', { run })

/** Hear every run's progress, as the plugins write it. */
export const onPluginProgress = (
  handler: (progress: PluginProgress) => void,
): Promise<UnlistenFn> =>
  listen<PluginProgress>('plugin-progress', (event) => handler(event.payload))

/** The takes a plugin offered on a work itself, waiting and kept, with the
 *  length they are held against (v0.231). */
export const workTakes = (workId: string) => invoke<WorkTakes>('work_takes', { workId })

/** Keep a take (v0.155; v0.231): one only at its service is fetched first,
 *  by its plugin, as the run `run` - followed and stopped as any run. */
export const keepTake = (id: string, run: string) =>
  invoke<KeptTake>('keep_take', { id, run, language: i18n.language })

/** Let a take go (v0.231). Undone with Ctrl+Z. */
export const dismissTake = (id: string) => invoke<void>('dismiss_take', { id })

/** One batch command over many works at once (v0.155): up to `parallelism`
 *  runs at a time, followed as the batch `batch` (v0.178, `batches`),
 *  stopped by `cancelPlugin`. */
export const runPluginBatch = (
  executable: string,
  command: string,
  ids: readonly string[],
  parallelism: number,
  batch: string,
) =>
  invoke<PluginBatchReport>('run_plugin_batch', {
    executable,
    command,
    ids,
    parallelism,
    batch,
    language: i18n.language,
  })

/** What each plugin's service was spent this month, by executable, one count
 *  per unit it spends in (v0.158; v0.231). */
export const pluginQuotas = () => invoke<Record<string, PluginMonthQuota[]>>('plugin_quotas')
