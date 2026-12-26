import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { Layers } from 'lucide-react'
import type { BaseChoice, Label } from '@/lib/api/types'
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
import { ProfileTools } from '@/features/settings/ProfileTools'

/**
 * What the profile stands on (v1.40, ADR 0209): the shipped profile it grew
 * from, which it goes on following wherever its owner has said nothing of
 * their own - and the way to stand it on another.
 */
export function ProfileFootingPanel({ dirty }: { dirty: boolean }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const base = useQuery(queries.profileBase(profile.id)).data
  const [changing, setChanging] = useState(false)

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
              : t('editor.base.title', { name: t(`spaces.kinds.${base.key}`) })}
          </h3>
          <p className="text-xs text-dim">
            {base === null ? t('editor.base.none') : t('editor.base.follows')}
          </p>
        </div>
        <ProfileTools dirty={dirty}>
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
  const change = useAppMutation({
    mutationFn: (key: string) => changeProfileBase(profile.id, key),
    refresh: refresh.profileBase,
    failure: 'toast.baseChangeFailed',
    onSuccess: (moved) => {
      say.ok(t('editor.base.changed', { name: t(`spaces.kinds.${moved.key}`) }))
      onClose()
    },
  })
  const now = choices.data?.find((one) => one.current)?.key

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
          disabled={picked === null || picked === now || change.isPending}
          onClick={() => {
            if (picked !== null) change.mutate(picked)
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
            value={picked ?? now}
            onValueChange={setPicked}
          >
            {all.map((choice) => (
              <Radio key={choice.key} value={choice.key} disabled={choice.stranded.length > 0}>
                <span className="flex flex-col">
                  <span className="text-sm font-medium">
                    {t(`spaces.kinds.${choice.key}`)}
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
  if (choice.current) return t(`spaces.kindHint.${choice.key}`)
  const said = [
    choice.brings.length > 0 && t('editor.base.brings', { kinds: names(choice.brings) }),
    choice.drops.length > 0 && t('editor.base.drops', { kinds: names(choice.drops) }),
    t('editor.base.skills', { more: choice.brings_actions, less: choice.drops_actions }),
  ].filter((one) => one !== false)
  return said.join(' · ')
}
