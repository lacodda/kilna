import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { Layers } from 'lucide-react'
import type { BaseChoice, FollowedType, Label } from '@/lib/api/types'
import { pinProfileType, takeProfileType } from '@/lib/api/spaces'
import { changeProfileBase } from '@/lib/api/workspace'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Loaded } from '@/components/Loaded'
import { Button } from '@/components/ui/button'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { Switch } from '@/components/ui/switch'
import { ProfileTools } from '@/features/settings/ProfileTools'

/**
 * What the profile stands on (v1.40, ADR 0209): the type the space was made
 * of, or the shipped profile it grew from, which it goes on following
 * wherever its owner has said nothing of their own - and the way to stand it
 * on another.
 */
export function ProfileFootingPanel({ dirty }: { dirty: boolean }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const base = useQuery(queries.profileBase(profile.id)).data
  const [changing, setChanging] = useState(false)
  const kind = base == null ? '' : t(`spaces.kinds.${base.key}`)
  const type = base?.follows ?? null

  return (
    <div className="flex items-start gap-3 rounded-xl border border-line p-3">
      <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-soft text-dim">
        <Layers aria-hidden className="size-4" />
      </span>
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <div className="flex flex-col gap-0.5">
          <h3 className="text-sm font-semibold">
            {base == null
              ? profile.name
              : type === null
                ? t('editor.base.title', { name: kind })
                : t('editor.base.titleType', { name: type.name, kind })}
          </h3>
          <p className="text-xs text-dim">
            {base === null
              ? t('editor.base.none')
              : type === null
                ? t('editor.base.follows')
                : t(type.gone ? 'editor.base.typeGone' : 'editor.base.followsType')}
          </p>
        </div>
        {type !== null && !type.gone && <Following type={type} dirty={dirty} />}
        <ProfileTools dirty={dirty} type={type?.gone === false ? type : null}>
          <Button
            size="sm"
            disabled={dirty}
            title={dirty ? t('editor.base.saveFirst') : undefined}
            onClick={() => setChanging(true)}
          >
            {t('editor.base.change')}
          </Button>
        </ProfileTools>
      </div>
      {changing && <ChangeBaseDialog onClose={() => setChanging(false)} />}
    </div>
  )
}

/** Whether the space goes on following its type, and, when it did not take
 *  what the type has now, the way to take it. */
function Following({ type, dirty }: { type: FollowedType; dirty: boolean }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const pin = useAppMutation({
    mutationFn: (pinned: boolean) => pinProfileType(profile.id, pinned),
    refresh: refresh.profileBase,
    failure: 'editor.base.pinFailed',
  })
  const take = useAppMutation({
    mutationFn: takeProfileType,
    refresh: refresh.profileBase,
    failure: 'editor.base.takeFailed',
    onSuccess: () => say.ok(t('editor.base.taken', { name: type.name })),
  })
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <Switch
        checked={!type.pinned}
        disabled={dirty || pin.isPending}
        onCheckedChange={(on) => pin.mutate(!on)}
      >
        {t('editor.base.keepUp')}
      </Switch>
      {type.waits && (
        <span className="flex items-center gap-2 text-xs text-dim">
          {t('editor.base.typeNewer')}
          <Button size="sm" disabled={dirty || take.isPending} onClick={() => take.mutate()}>
            {t('editor.base.take')}
          </Button>
        </span>
      )}
    </div>
  )
}

/** A base by one word: a type by its id, a shipped profile by its key. */
const nameOfChoice = (choice: BaseChoice) => choice.type_id ?? choice.key

/**
 * Stand the profile on another base. Each says what comes with it and what
 * goes; one without a kind of work the space has works of cannot be picked,
 * and says which. An undo takes the whole of it back.
 */
function ChangeBaseDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const choices = useQuery(queries.profileBases(profile.id))
  const [picked, setPicked] = useState<string | null>(null)
  const titleOf = (choice: BaseChoice) =>
    choice.type_id === undefined ? t(`spaces.kinds.${choice.key}`) : choice.name
  const change = useAppMutation({
    mutationFn: (choice: BaseChoice) =>
      changeProfileBase(profile.id, choice.key, choice.type_id ?? null),
    refresh: refresh.profileBase,
    failure: 'toast.baseChangeFailed',
    onSuccess: (_, choice) => {
      say.ok(t('editor.base.changed', { name: titleOf(choice) }))
      onClose()
    },
  })
  const now = choices.data?.find((one) => one.current)
  const next = choices.data?.find((one) => nameOfChoice(one) === picked)

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('editor.base.changeTitle')}
      description={t('editor.base.changeHint')}
      size="lg"
      footer={
        <Button
          variant="primary"
          disabled={next === undefined || next === now || change.isPending}
          onClick={() => {
            if (next !== undefined) change.mutate(next)
          }}
        >
          {t('editor.base.confirm')}
        </Button>
      }
    >
      <Loaded query={choices}>
        {(all) => (
          <RadioGroup
            aria-label={t('editor.base.changeTitle')}
            value={picked ?? (now === undefined ? undefined : nameOfChoice(now))}
            onValueChange={setPicked}
          >
            {all.map((choice) => (
              <Radio
                key={nameOfChoice(choice)}
                value={nameOfChoice(choice)}
                disabled={choice.stranded.length > 0}
              >
                <span className="flex flex-col">
                  <span className="text-sm font-medium">
                    {titleOf(choice)}
                    {choice.type_id !== undefined && (
                      <span className="font-normal text-dim"> · {t('editor.base.yourType')}</span>
                    )}
                    {choice.current && (
                      <span className="font-normal text-dim"> · {t('editor.base.current')}</span>
                    )}
                  </span>
                  <span className="text-xs text-dim">
                    <WhatChanges choice={choice} />
                  </span>
                </span>
              </Radio>
            ))}
          </RadioGroup>
        )}
      </Loaded>
    </Dialog>
  )
}

/** What standing on a base would change, in a line. */
function WhatChanges({ choice }: { choice: BaseChoice }) {
  const { t } = useTranslation()
  const names = (labels: readonly Label[]) => labels.map((label) => sayLabel(label)).join(', ')
  if (choice.stranded.length > 0) {
    return t('editor.base.stranded', { kinds: names(choice.stranded) })
  }
  if (choice.current) {
    return choice.type_id === undefined ? t(`spaces.kindHint.${choice.key}`) : choice.description
  }
  const said = [
    choice.brings.length > 0 && t('editor.base.brings', { kinds: names(choice.brings) }),
    choice.drops.length > 0 && t('editor.base.drops', { kinds: names(choice.drops) }),
    choice.brings_actions + choice.drops_actions > 0 &&
      t('editor.base.skills', { more: choice.brings_actions, less: choice.drops_actions }),
  ].filter((one) => one !== false)
  return said.length === 0 ? t('editor.base.same') : said.join(' · ')
}
