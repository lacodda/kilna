import { describe, expect, it } from 'vitest'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import { TELEGRAM_CHANGED } from '@/lib/api/telegram'
import type { TelegramSources, TelegramState } from '@/lib/api/types'
import { mockBackend } from '@/test/backend'
import { renderApp } from '@/test/render'
import { answersFor, studio } from '@/test/workspace'

const BOUND: TelegramState = {
  standing: 'working',
  username: 'made_up_bot',
  account: { name: '@mara_example', bound_at: '2026-12-20T10:00:00.000Z' },
  code: null,
  waiting: 0,
  sources: { notices: ['comments'], went_out: true },
  space_id: null,
}

const inFuture = (seconds: number) => new Date(Date.now() + seconds * 1000).toISOString()

/** The section over a bot that stands as told, and changes as it is told to. */
async function opened(standing: Partial<TelegramState>) {
  let bot: TelegramState = { ...BOUND, ...standing }
  const backend = mockBackend({
    ...answersFor(studio()),
    telegram_state: () => bot,
    set_telegram_token: () => (bot = { ...bot, standing: 'starting' }),
    new_telegram_code: () => {
      bot = { ...bot, code: { digits: '120456', until: inFuture(600) } }
      return bot.code
    },
    unbind_telegram: () => {
      bot = { ...bot, account: null }
      return null
    },
    try_telegram: () => null,
    send_telegram_waiting: () => null,
    set_telegram_sources: ({ wanted }) => {
      bot = { ...bot, sources: wanted as TelegramSources }
      return wanted
    },
    set_telegram_space: ({ space }) => (bot = { ...bot, space_id: space as string | null }),
  })
  renderApp('/settings/telegram')
  await screen.findByRole('region', { name: 'The bot' })
  return { backend, become: (next: Partial<TelegramState>) => (bot = { ...bot, ...next }) }
}

const card = (name: string) => within(screen.getByRole('region', { name }))

describe('the Telegram bot in the settings (v2.0)', () => {
  it('asks for a token first, and offers nothing a bot is needed for', async () => {
    const { backend } = await opened({ standing: 'off', username: null, account: null })
    expect(card('The bot').getByRole('status')).toHaveTextContent('There is no bot yet')
    expect(screen.queryByRole('region', { name: 'The code to bind by' })).toBeNull()
    expect(screen.queryByRole('region', { name: 'The queue' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Send a trial message' })).toBeNull()

    const token = card("The bot's token")
    expect(token.getByRole('button', { name: 'Save' })).toBeDisabled()
    const field = token.getByLabelText("The bot's token")
    expect(field).toHaveAttribute('type', 'password')
    fireEvent.change(field, { target: { value: '123456789:made-up' } })
    fireEvent.click(token.getByRole('button', { name: 'Save' }))
    await waitFor(() =>
      expect(backend.argsOf('set_telegram_token')).toEqual([{ token: '123456789:made-up' }]),
    )
    // Kept, it is not on the screen any more, in no shape of it.
    expect(await token.findByRole('button', { name: 'Replace the token' })).toBeInTheDocument()
    expect(document.body.innerHTML).not.toContain('made-up')
  })

  it('shows the code with its time running out, and none once it ran out', async () => {
    const { become } = await opened({ account: null })
    const code = card('The code to bind by')
    fireEvent.click(code.getByRole('button', { name: 'New code' }))
    expect(await code.findByText('120 456')).toBeInTheDocument()
    expect(code.getByRole('timer')).toHaveTextContent(/^(10:00|9:5\d) left$/)
    expect(code.getByRole('button', { name: '@made_up_bot' })).toBeInTheDocument()

    become({ code: { digits: '777888', until: inFuture(-1) } })
    await emit(TELEGRAM_CHANGED)
    expect(await code.findByText(/ran out/)).toBeInTheDocument()
    expect(code.queryByText('777 888')).toBeNull()
  })

  it('learns by itself that the account was bound', async () => {
    const { become } = await opened({ account: null })
    expect(card('The bot').getByRole('status')).toHaveTextContent('The bot waits for you')
    become({ account: BOUND.account })
    await emit(TELEGRAM_CHANGED)
    expect(await screen.findByText('The bot is bound')).toBeInTheDocument()
    expect(screen.getByText('@mara_example')).toBeInTheDocument()
  })

  it('sends a trial message and lets the account go', async () => {
    const { backend } = await opened({})
    fireEvent.click(screen.getByRole('button', { name: 'Send a trial message' }))
    await waitFor(() => expect(backend.argsOf('try_telegram')).toHaveLength(1))
    fireEvent.click(screen.getByRole('button', { name: 'Unbind' }))
    expect(await screen.findByText('The bot waits for you')).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'The queue' })).toBeNull()
  })

  it.each([
    ['tokenRefused', 'Telegram does not take the token'],
    ['takenElsewhere', 'Another program reads this bot'],
    ['stopped', 'The bot is stopped in Telegram'],
    ['unreachable', 'Telegram cannot be reached'],
  ] as const)('says what is wrong before that it is bound: %s', async (standing, said) => {
    await opened({ standing })
    expect(card('The bot').getByRole('status')).toHaveTextContent(said)
    expect(screen.queryByText('The bot is bound')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Send a trial message' })).toBeNull()
  })

  it('says what waits, and sends it on a press', async () => {
    const { backend } = await opened({ waiting: 3 })
    const queue = card('The queue')
    expect(queue.getByText('3 messages wait to be sent')).toBeInTheDocument()
    fireEvent.click(queue.getByRole('button', { name: 'Send now' }))
    await waitFor(() => expect(backend.argsOf('send_telegram_waiting')).toHaveLength(1))
  })

  it('chooses for the phone alone, one kind at a time', async () => {
    const { backend } = await opened({})
    const sources = card('What to send to Telegram')
    expect(sources.getByRole('switch', { name: 'Comments with no answer' })).toBeChecked()
    fireEvent.click(sources.getByRole('switch', { name: 'What the assistant proposed' }))
    await waitFor(() =>
      expect(backend.argsOf('set_telegram_sources').at(-1)).toEqual({
        wanted: { notices: ['comments', 'proposals'], went_out: true },
      }),
    )
    await waitFor(() =>
      expect(sources.getByRole('switch', { name: 'Comments with no answer' })).toBeEnabled(),
    )
    fireEvent.click(sources.getByRole('switch', { name: 'Comments with no answer' }))
    await waitFor(() =>
      expect(backend.argsOf('set_telegram_sources').at(-1)).toEqual({
        wanted: { notices: ['proposals'], went_out: true },
      }),
    )
    await waitFor(() =>
      expect(sources.getByRole('switch', { name: 'Releases that went out' })).toBeEnabled(),
    )
    fireEvent.click(sources.getByRole('switch', { name: 'Releases that went out' }))
    await waitFor(() =>
      expect(backend.argsOf('set_telegram_sources').at(-1)).toEqual({
        wanted: { notices: ['proposals'], went_out: false },
      }),
    )
  })

  it('has no quiet hours of its own: it leads to the ones there are', async () => {
    await opened({})
    const quiet = card('Quiet hours')
    expect(quiet.getByText('Not kept: messages come at any hour.')).toBeInTheDocument()
    expect(quiet.queryByRole('textbox')).toBeNull()
    expect(quiet.getByRole('link', { name: 'Change in General' })).toHaveAttribute(
      'href',
      '/settings/general',
    )
  })
})
