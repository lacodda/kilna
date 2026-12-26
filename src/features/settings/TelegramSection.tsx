import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Check, Clock, Info, TriangleAlert } from 'lucide-react'
import {
  newTelegramCode,
  sendTelegramWaiting,
  setTelegramSpace,
  setTelegramToken,
  tryTelegram,
  unbindTelegram,
} from '@/lib/api/telegram'
import type { TelegramCode, TelegramState } from '@/lib/api/types'
import { formatStamp } from '@/lib/format'
import { openExternal } from '@/lib/link'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useNow } from '@/lib/useNow'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { CopyButton } from '@/components/ui/copy-button'
import { Input } from '@/components/ui/input'
import { PasswordField } from '@/components/ui/password-field'
import { TelegramSources } from '@/features/settings/TelegramSources'

/** Where a bot is made and its token given out. */
const BOT_FATHER = 'https://t.me/BotFather'

/** What stands instead of a token that is kept: it never comes back out. */
const HIDDEN = 'x'.repeat(24)

/**
 * The Telegram bot (v2.0): its token, the one account it answers, what goes to
 * the phone and where what is sent from it lands. By the mockup of 24.12.
 *
 * A card is here only while there is something to do in it: before there is a
 * token there is no code to give, and before there is an account nothing to
 * wait for it.
 */
export function TelegramSection() {
  const { t } = useTranslation()
  const bot = useQuery(queries.telegram()).data
  if (bot === undefined) return null
  const isOn = bot.standing !== 'off'

  return (
    <div className="flex flex-col gap-3">
      <div role="note" className="flex items-start gap-3 rounded-lg bg-info-soft px-4 py-3 text-sm">
        <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-info" />
        <p>{t('telegram.note')}</p>
      </div>
      <div className="flex flex-wrap items-start gap-3">
        <div className="flex min-w-0 flex-[1_1_340px] flex-col gap-3">
          <BotCard bot={bot} />
          <TokenCard bot={bot} />
          {isOn && <CodeCard bot={bot} />}
          {bot.account !== null && <QueueCard waiting={bot.waiting} />}
          <SpaceCard chosen={bot.space_id} />
        </div>
        <div className="flex min-w-0 flex-[1_1_440px] flex-col gap-3">
          <Card title={t('telegram.sources.title')}>
            <Hint>{t('telegram.sources.hint')}</Hint>
            <TelegramSources chosen={bot.sources} />
          </Card>
          <QuietCard />
        </div>
      </div>
    </div>
  )
}

function Card({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section
      aria-label={title}
      className="flex flex-col gap-2 rounded-xl border border-line px-4 py-3 text-sm"
    >
      <h3 className="text-sm font-semibold">{title}</h3>
      {children}
    </section>
  )
}

function Hint({ children }: { children: ReactNode }) {
  return <p className="text-xs text-dim">{children}</p>
}

/** What the bot is doing, in one line; what is wrong comes before what is not. */
function standingOf(bot: TelegramState): { line: string; tone: 'good' | 'info' | 'warn' } {
  switch (bot.standing) {
    case 'tokenRefused':
    case 'takenElsewhere':
    case 'stopped':
    case 'unreachable':
      return { line: bot.standing, tone: 'warn' }
    case 'off':
    case 'starting':
      return { line: bot.standing, tone: 'info' }
    case 'working':
      return bot.account === null
        ? { line: 'unbound', tone: 'info' }
        : { line: 'bound', tone: 'good' }
  }
}

const TONES = {
  good: { icon: Check, ink: 'text-good' },
  info: { icon: Info, ink: 'text-info' },
  warn: { icon: TriangleAlert, ink: 'text-warn' },
} as const

function BotCard({ bot }: { bot: TelegramState }) {
  const { t } = useTranslation()
  const { account } = bot
  const { line, tone } = standingOf(bot)
  const { icon: Icon, ink } = TONES[tone]
  const trial = useAppMutation({
    mutationFn: tryTelegram,
    failure: 'telegram.trialFailed',
    refresh: [keys.telegram],
    onSuccess: () => say.ok(t('telegram.trialSent')),
  })
  const unbind = useAppMutation({
    mutationFn: unbindTelegram,
    failure: 'telegram.unbindFailed',
    refresh: [keys.telegram],
  })

  return (
    <Card title={t('telegram.bot')}>
      <div role="status" className="flex items-start gap-2">
        <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${ink}`} />
        <div className="flex flex-col gap-0.5">
          <span className="font-semibold">{t(`telegram.standing.${line}.title`)}</span>
          {tone !== 'good' && <Hint>{t(`telegram.standing.${line}.hint`)}</Hint>}
        </div>
      </div>
      {account !== null && (
        <>
          <p className="text-dim">
            {t('telegram.account')} <span className="font-mono text-text">{account.name}</span> ·{' '}
            {t('telegram.since', { when: formatStamp(account.bound_at) })}
          </p>
          <div className="flex flex-wrap gap-2">
            {bot.standing === 'working' && (
              <Button
                size="sm"
                variant="primary"
                disabled={trial.isPending}
                onClick={() => trial.mutate()}
              >
                {t('telegram.trial')}
              </Button>
            )}
            <Button size="sm" disabled={unbind.isPending} onClick={() => unbind.mutate()}>
              {t('telegram.unbind')}
            </Button>
          </div>
        </>
      )}
    </Card>
  )
}

function TokenCard({ bot }: { bot: TelegramState }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const [replacing, setReplacing] = useState(false)
  const [token, setToken] = useState('')
  const isKept = bot.standing !== 'off'
  const close = () => {
    setReplacing(false)
    setToken('')
  }
  const keep = useAppMutation({
    mutationFn: setTelegramToken,
    failure: 'telegram.tokenFailed',
    onSuccess: (next) => {
      client.setQueryData(keys.telegram, next)
      close()
    },
  })

  return (
    <Card title={t('telegram.token.title')}>
      {isKept && !replacing ? (
        <div className="flex flex-wrap gap-2">
          <Input
            readOnly
            type="password"
            value={HIDDEN}
            aria-label={t('telegram.token.kept')}
            className="min-w-0 flex-[1_1_160px]"
          />
          <Button onClick={() => setReplacing(true)}>{t('telegram.token.replace')}</Button>
        </div>
      ) : (
        <form
          className="flex flex-wrap gap-2"
          onSubmit={(event) => {
            event.preventDefault()
            if (token.trim() !== '') keep.mutate(token)
          }}
        >
          <div className="min-w-0 flex-[1_1_200px]">
            <PasswordField
              value={token}
              onValueChange={setToken}
              autoComplete="off"
              placeholder="123456789:AAE…"
              aria-label={t('telegram.token.title')}
              showLabel={t('telegram.token.show')}
              hideLabel={t('telegram.token.hide')}
              disabled={keep.isPending}
            />
          </div>
          <Button type="submit" variant="primary" disabled={token.trim() === '' || keep.isPending}>
            {t('telegram.token.save')}
          </Button>
          {isKept && (
            <Button variant="ghost" disabled={keep.isPending} onClick={close}>
              {t('dialog.cancel')}
            </Button>
          )}
        </form>
      )}
      <Hint>
        {t('telegram.token.hint')} <Out url={BOT_FATHER}>{t('telegram.token.father')}</Out>
      </Hint>
    </Card>
  )
}

/** A way out of the window, in the middle of a line. */
function Out({ url, children }: { url: string; children: ReactNode }) {
  return (
    <Button variant="link" className="text-[length:inherit]" onClick={() => void openExternal(url)}>
      {children}
    </Button>
  )
}

function CodeCard({ bot }: { bot: TelegramState }) {
  const { t } = useTranslation()
  const make = useAppMutation({
    mutationFn: newTelegramCode,
    failure: 'telegram.code.failed',
    refresh: [keys.telegram],
  })
  const isBound = bot.account !== null

  return (
    <Card title={t('telegram.code.title')}>
      {bot.code === null ? (
        <p className="text-dim">{t(isBound ? 'telegram.code.noneBound' : 'telegram.code.none')}</p>
      ) : (
        <Code key={bot.code.digits} code={bot.code} username={bot.username} />
      )}
      <Hint>{t(isBound ? 'telegram.code.hintBound' : 'telegram.code.hint')}</Hint>
      <div>
        <Button
          size="sm"
          variant={isBound || bot.code !== null ? 'ghost' : 'primary'}
          disabled={make.isPending}
          onClick={() => make.mutate()}
        >
          {t('telegram.code.make')}
        </Button>
      </div>
    </Card>
  )
}

/** The code, while its time runs. */
function Code({ code, username }: { code: TelegramCode; username: string | null }) {
  const { t } = useTranslation()
  const left = Math.ceil((new Date(code.until).getTime() - useNow(1000)) / 1000)
  if (left <= 0) return <p className="text-dim">{t('telegram.code.over')}</p>
  const clock = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="font-mono text-xl font-semibold tabular-nums">
          {code.digits.slice(0, 3)} {code.digits.slice(3)}
        </span>
        <CopyButton
          className="opacity-100"
          value={code.digits}
          label={t('telegram.code.copy')}
          copiedLabel={t('telegram.code.copied')}
        />
        <span role="timer" className="flex items-center gap-1.5 text-dim">
          <Clock aria-hidden className="size-4" />
          {t('telegram.code.left', { left: clock })}
        </span>
      </div>
      {username !== null && (
        <p>
          {t('telegram.code.send')}{' '}
          <Out url={`https://t.me/${username}`}>
            <span className="font-mono">@{username}</span>
          </Out>
        </p>
      )}
    </>
  )
}

function QueueCard({ waiting }: { waiting: number }) {
  const { t } = useTranslation()
  const send = useAppMutation({
    mutationFn: sendTelegramWaiting,
    failure: 'telegram.queue.failed',
    refresh: [keys.telegram],
  })
  return (
    <Card title={t('telegram.queue.title')}>
      {waiting === 0 ? (
        <p className="text-dim">{t('telegram.queue.empty')}</p>
      ) : (
        <div className="flex flex-wrap items-center gap-3">
          <span className="flex items-center gap-2">
            <Clock aria-hidden className="size-4 text-warn" />
            {t('telegram.queue.waiting', { count: waiting })}
          </span>
          <Button size="sm" disabled={send.isPending} onClick={() => send.mutate()}>
            {t('telegram.queue.send')}
          </Button>
        </div>
      )}
      <Hint>{t('telegram.queue.hint')}</Hint>
    </Card>
  )
}

function SpaceCard({ chosen }: { chosen: string | null }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const spaces = useQuery(queries.spaces()).data ?? []
  const choose = useAppMutation({
    mutationFn: setTelegramSpace,
    failure: 'telegram.space.failed',
    onSuccess: (next) => client.setQueryData(keys.telegram, next),
  })
  return (
    <Card title={t('telegram.space.title')}>
      <div className="flex flex-wrap items-center gap-2">
        <span>{t('telegram.space.goes')}</span>
        <Select
          aria-label={t('telegram.space.which')}
          className="w-56"
          value={chosen ?? ''}
          disabled={choose.isPending}
          placeholder={t('telegram.space.open')}
          options={spaces
            .filter((space) => space.trashed_at === null)
            .map((space) => ({ value: space.id, label: space.name }))}
          onChange={(id) => choose.mutate(id === '' ? null : id)}
        />
      </div>
      <Hint>{t('telegram.space.hint')}</Hint>
    </Card>
  )
}

/** The hours of Settings -> General: said here, and changed there. */
function QuietCard() {
  const { t } = useTranslation()
  const kept = useQuery(queries.background()).data
  if (kept === undefined) return null
  const { quiet } = kept
  return (
    <Card title={t('background.quiet.title')}>
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        {quiet === null ? (
          <span className="text-dim">{t('telegram.quiet.none')}</span>
        ) : (
          <span className="font-mono tabular-nums">
            {quiet.from} - {quiet.to}
          </span>
        )}
        <Link
          to="/settings/general"
          className="text-accent underline-offset-2 hover:underline focus-visible:underline"
        >
          {t('telegram.quiet.change')}
        </Link>
      </div>
      <Hint>{t('telegram.quiet.hint')}</Hint>
    </Card>
  )
}
