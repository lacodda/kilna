import { invoke } from '@tauri-apps/api/core'
import i18n from '@/i18n'
import type {
  ChosenFind,
  FindsKept,
  FindsSurvey,
  PluginFound,
  PluginRead,
  PluginWrote,
} from './types'

// Bringing in and taking out through a plugin (v1.40, ADR 0217).

/** Run an importing command: what it found in `place`, or at its service.
 *  Nothing is written. */
export const readThroughPlugin = (
  executable: string,
  command: string,
  place: string | null,
  run: string,
) =>
  invoke<PluginRead>('read_through_plugin', {
    executable,
    command,
    place,
    run,
    language: i18n.language,
  })

/** Whose each row is, and what bringing it in would do; `kind` is what a new
 *  work becomes when its row names none, `null` to be told what kilna takes
 *  to be meant. */
export const surveyFinds = (found: readonly PluginFound[], kind: string | null) =>
  invoke<FindsSurvey>('survey_finds', { found, kind })

/** Bring in the rows chosen, as one gesture. */
export const bringFinds = (
  executable: string,
  chosen: readonly ChosenFind[],
  kind: string | null,
) => invoke<FindsKept>('bring_finds', { executable, chosen, kind })

/** Hand an exporting command the works of the space, to write in `place` or
 *  at its service. */
export const writeThroughPlugin = (
  executable: string,
  command: string,
  place: string | null,
  run: string,
) =>
  invoke<PluginWrote>('write_through_plugin', {
    executable,
    command,
    place,
    run,
    language: i18n.language,
  })
