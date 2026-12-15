import { useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { assistantStatus } from '@/lib/api/assistant'
import { seedDemo, welcomeSpace } from '@/lib/api/spaces'
import { createWork } from '@/lib/api/works'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Field, FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { StatusDot } from '@/components/ui/status-dot'
import { kindLook, SPACE_KINDS } from '@/features/spaces/look'
import { LookPicker } from '@/features/spaces/LookPicker'
import { madePath } from '@/features/work/tabs'

type Step = 'check' | 'space' | 'first'

/**
 * The first start of a new machine (v0.129, FR-16): kilna made a space so
 * the window has somewhere to stand, and this welcomes the person into it.
 * Whether Claude Code is here - the assistant waits without it, nothing else
 * does; what the space is made of, its name and look, and a demo to look
 * around in; then the first work, by hand. Put off with Later, it comes back
 * at the next start; answered, never again.
 */
export function WelcomeDialog() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const client = useQueryClient()
  const current = useQuery(queries.currentSpace())
  const space = current.data?.space
  const [later, setLater] = useState(false)
  const [step, setStep] = useState<Step>('check')
  const [done, setDone] = useState(false)

  // Once begun, the welcome stays until it is finished or put off: making
  // the space answers it on the backend, and the step after - the first
  // work - is still to come.
  const open = (space?.welcome === true || step !== 'check') && !later && !done
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) setLater(true)
      }}
      title={t(`welcome.${step}.title`)}
      description={t(`welcome.${step}.description`)}
      size="lg"
      dirty={step !== 'check'}
      // Each step's answer at the foot, where every dialog keeps it; the
      // forms are submitted from there by their ids.
      // Each step's buttons keyed by the step (v0.204). Unkeyed, React kept
      // the one button and changed its type under the press: Next became the
      // submit of the space's form while its click was still being handled,
      // and the browser submitted it - one press made a space of the kind
      // nobody picked and skipped the step that picks it.
      footer={
        step === 'check' ? (
          <Button key="check-next" variant="primary" onClick={() => setStep('space')}>
            {t('welcome.next')}
          </Button>
        ) : step === 'space' ? (
          <Button key="space-make" variant="primary" type="submit" form="welcome-space">
            {t('welcome.space.make')}
          </Button>
        ) : (
          <>
            <Button key="first-skip" onClick={() => setDone(true)}>
              {t('welcome.first.skip')}
            </Button>
            <Button key="first-make" variant="primary" type="submit" form="welcome-first">
              {t('welcome.first.make')}
            </Button>
          </>
        )
      }
    >
      {step === 'check' && <Check />}
      {step === 'space' && (
        <Shape
          kind={space?.kind ?? 'music'}
          onShaped={async (demo) => {
            navigate('/dashboard')
            // Fetched again, not reset (v0.204): the space is the same one,
            // only its shape changed. A reset emptied the workspace's answer,
            // the app stood its splash in its place, and the welcome went
            // with it - its step forgotten, the first work never asked for.
            await client.invalidateQueries()
            if (demo) {
              setDone(true)
              return
            }
            setStep('first')
          }}
        />
      )}
      {step === 'first' && (
        <First
          onMade={(path) => {
            setDone(true)
            navigate(path)
          }}
        />
      )}
    </Dialog>
  )
}

/** Whether Claude Code is on this machine: the assistant's runs are it. */
function Check() {
  const { t } = useTranslation()
  const status = useQuery({ queryKey: ['welcome', 'assistant'], queryFn: assistantStatus })
  const found = status.data?.available === true
  return (
    <div className="flex flex-col gap-3">
      {status.data === undefined ? (
        <p className="text-sm text-dim">{t('welcome.check.looking')}</p>
      ) : (
        <p className="flex items-center gap-2 text-sm">
          <StatusDot
            status={found ? 'good' : 'warn'}
            size="sm"
            label={found ? t('welcome.check.found') : t('welcome.check.missing')}
          />
          {found
            ? t('welcome.check.foundVersion', { version: status.data.version ?? '' })
            : t('welcome.check.missing')}
        </p>
      )}
      {!found && status.data !== undefined && (
        <p className="text-xs text-dim">{t('welcome.check.install')}</p>
      )}
    </div>
  )
}

/** What the space is made of, its name and look, and a demo or not. */
function Shape({
  kind: made,
  onShaped,
}: {
  kind: string
  onShaped: (demo: boolean) => Promise<void>
}) {
  const { t, i18n } = useTranslation()
  const types = useQuery(queries.spaceTypes()).data ?? []
  const [madeOf, setMadeOf] = useState<string>(made)
  const type = types.find((entry) => `type:${entry.id}` === madeOf)
  const kind = type?.kind ?? (madeOf.startsWith('type:') ? 'music' : madeOf)
  const [name, setName] = useState<string | null>(null)
  const shownName = name ?? type?.name ?? t(`spaces.kinds.${kind}`)
  const [look, setLook] = useState<{ colour: string | null; mark: string | null }>({
    colour: null,
    mark: null,
  })
  const [demo, setDemo] = useState(false)

  const shape = useAppMutation({
    mutationFn: async () => {
      await welcomeSpace({
        name: shownName.trim(),
        kind,
        colour: look.colour ?? kindLook(kind).colour,
        mark: look.mark ?? kindLook(kind).mark,
        ...(type === undefined ? {} : { type_id: type.id }),
      })
      if (demo) {
        const report = await seedDemo(i18n.resolvedLanguage ?? 'en')
        say.ok(t('welcome.demoAdded', { count: report.works }))
      }
    },
    failure: 'welcome.failed',
    onSuccess: () => void onShaped(demo),
  })

  return (
    <form
      id="welcome-space"
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault()
        if (shownName.trim() !== '' && !shape.isPending) shape.mutate()
      }}
    >
      <FieldGroup label={t('spaces.kind')} help={type?.description ?? t(`spaces.kindHint.${kind}`)}>
        <ChipGroup
          aria-label={t('spaces.kind')}
          value={[madeOf]}
          onValueChange={(next) => {
            const picked = next.find((entry) => entry !== madeOf)
            if (picked !== undefined) setMadeOf(picked)
          }}
        >
          {SPACE_KINDS.map((entry) => (
            <Chip key={entry} value={entry}>
              {t(`spaces.kinds.${entry}`)}
            </Chip>
          ))}
          {types.map((entry) => (
            <Chip key={entry.id} value={`type:${entry.id}`}>
              {entry.name}
            </Chip>
          ))}
        </ChipGroup>
      </FieldGroup>
      <Field label={t('spaces.name')}>
        <Input value={shownName} onChange={(event) => setName(event.target.value)} maxLength={80} />
      </Field>
      <LookPicker
        colour={look.colour ?? kindLook(kind).colour}
        mark={look.mark ?? kindLook(kind).mark}
        onChange={(next) => setLook({ ...look, ...next })}
      />
      <Checkbox checked={demo} onCheckedChange={(next) => setDemo(next === true)}>
        {t('welcome.space.demo')}
      </Checkbox>
      <p className="-mt-2 text-xs text-dim">{t('welcome.space.demoHint')}</p>
    </form>
  )
}

/** The first work, by hand: a title, and its kind - the space's first,
 *  unless another is picked (v0.203): a podcast may start from its show
 *  notes, a studio from a clip. */
function First({ onMade }: { onMade: (path: string) => void }) {
  const { t } = useTranslation()
  const [title, setTitle] = useState('')
  const config = useQuery(queries.workspace()).data?.profile?.config
  const kinds = config?.work_kinds ?? []
  const [picked, setPicked] = useState<string | null>(null)
  const kind = picked ?? kinds[0]?.key
  const make = useAppMutation({
    mutationFn: () => createWork({ kind: kind ?? 'song', title: title.trim() }),
    failure: 'welcome.failed',
    // Into the editor its kind starts in (v0.204).
    onSuccess: (work) =>
      onMade(config === undefined ? `/works/${work.id}` : madePath(config, work)),
  })
  return (
    <form
      id="welcome-first"
      className="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault()
        if (title.trim() !== '' && kind !== undefined && !make.isPending) make.mutate()
      }}
    >
      <Field label={t('welcome.first.titleLabel')}>
        <Input
          value={title}
          onChange={(event) => setTitle(event.target.value)}
          placeholder={t('welcome.first.placeholder')}
          maxLength={200}
        />
      </Field>
      {kinds.length > 1 && kind !== undefined && (
        <FieldGroup label={t('works.kind')} help={t('welcome.first.kindHint')}>
          <ChipGroup
            aria-label={t('works.kind')}
            value={[kind]}
            onValueChange={(next) => {
              const chosen = next.find((entry) => entry !== kind)
              if (chosen !== undefined) setPicked(chosen)
            }}
          >
            {kinds.map((entry) => (
              <Chip key={entry.key} value={entry.key}>
                {sayLabel(entry.label) || entry.key}
              </Chip>
            ))}
          </ChipGroup>
        </FieldGroup>
      )}
    </form>
  )
}
