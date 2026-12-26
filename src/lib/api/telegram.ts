import { invoke } from '@tauri-apps/api/core'
import type { TelegramCode, TelegramSources, TelegramState } from '@/lib/api/types'

// The Telegram bot (v2.0, ADR 0300-0306): what it is told by the settings.

/** The event that says the bot is not how it was: it was bound, a message went
 *  out, the network is back. */
export const TELEGRAM_CHANGED = 'app:telegram'

export const telegramState = () => invoke<TelegramState>('telegram_state')
export const setTelegramToken = (token: string) =>
  invoke<TelegramState>('set_telegram_token', { token })
export const newTelegramCode = () => invoke<TelegramCode>('new_telegram_code')
export const unbindTelegram = () => invoke<void>('unbind_telegram')
export const tryTelegram = () => invoke<void>('try_telegram')
export const sendTelegramWaiting = () => invoke<void>('send_telegram_waiting')
export const setTelegramSources = (wanted: TelegramSources) =>
  invoke<TelegramSources>('set_telegram_sources', { wanted })
/** The space for what is sent from the phone; none is the one that is open. */
export const setTelegramSpace = (space: string | null) =>
  invoke<TelegramState>('set_telegram_space', { space })
