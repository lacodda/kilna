import { invoke } from '@tauri-apps/api/core'
import i18n from '@/i18n'
import type { CheckAnswer, CheckAsked } from './types'

// What plugins say of a work before it goes out (v1.40, ADR 0218).

/** What each command has said of the work, and whether it still holds. Runs
 *  nothing. */
export const workChecks = (workId: string, asked: readonly CheckAsked[]) =>
  invoke<CheckAnswer[]>('work_checks', { workId, asked })

/** Ask one command about the work, and keep what it says. */
export const runCheck = (workId: string, asked: CheckAsked, run: string) =>
  invoke<CheckAnswer>('run_check', { workId, asked, run, language: i18n.language })
