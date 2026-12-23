import { useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { GitBranch, Save } from 'lucide-react'
import { createTrial, updateTrial } from '@/lib/api/trials'
import type { Composition, TrialBoard } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { editTrial, keepLine } from '@/lib/styleEditor'
import { pickOf } from '@/lib/styleLine'
import { say } from '@/lib/toast'
import { opening } from '@/lib/trials'
import { useProfile } from '@/lib/useProfile'
import { Loaded } from '@/components/Loaded'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { SkeletonList } from '@/components/ui/skeleton'
import { LineBench, type LineNow } from '@/features/styles/editor/LineBench'

/** The text of an experiment's trial on the bench (v1.32). */
export function TrialEditor({ workId, trialId }: { workId: string; trialId: string }) {
  const { config } = useProfile()
  const board = useQuery(queries.trialBoard(workId))
  return (
    <Loaded query={board} plain fill skeleton={<SkeletonList rows={6} />}>
      {(data) => {
        const composition = config.compose?.find((one) => one.key === data.composition)
        const card = data.trials.find((one) => one.trial.id === trialId)
        return composition === undefined || card === undefined ? (
          <NothingOpen />
        ) : (
          <Editor composition={composition} card={card} />
        )
      }}
    </Loaded>
  )
}

/** Where there is no text to build: nothing was opened, or it is gone. */
export function NothingOpen() {
  const { t } = useTranslation()
  return (
    <EmptyState title={t('styleEditor.none')} body={t('styleEditor.noneHint')} className="m-auto" />
  )
}

function Editor({
  composition,
  card,
}: {
  composition: Composition
  card: TrialBoard['trials'][number]
}) {
  const { t } = useTranslation()
  const { trial } = card
  const read = useQuery(queries.textLine(composition.key, trial.work_id, trial.body))
  const base = useMemo(() => (read.data ?? []).map(pickOf), [read.data])
  const name = `trial:${trial.id}`
  const refresh = [keys.trialBoard(trial.work_id)]
  // What was heard was heard of these words: once there is something to say
  // of a trial, another text is another trial, and the first thing offered.
  const heard = card.takes.length > 0 || trial.outcome.trim() !== '' || trial.verdict !== null

  type Written = NonNullable<LineNow['written']>
  const bricksOf = ({ phrases }: Written) => phrases.flatMap(({ brick_id }) => brick_id ?? [])
  const save = useAppMutation({
    mutationFn: (written: Written) =>
      updateTrial(trial.id, { body: written.text, bricks: bricksOf(written) }),
    failure: 'trials.saveFailed',
    refresh,
    onSuccess: () => {
      keepLine(name, null)
      say.ok(t('styleEditor.trialSaved'))
    },
  })
  const vary = useAppMutation({
    mutationFn: (written: Written) =>
      createTrial({
        work_id: trial.work_id,
        series: trial.series,
        parent_id: trial.id,
        body: written.text,
        bricks: bricksOf(written),
      }),
    failure: 'trials.createFailed',
    refresh,
    onSuccess: (made) => {
      keepLine(name, null)
      editTrial(trial.work_id, made.id)
      say.ok(t('styleEditor.trialVaried'))
    },
  })

  if (read.isError) {
    return (
      <Loaded query={read} plain>
        {() => null}
      </Loaded>
    )
  }
  return (
    <LineBench
      workId={trial.work_id}
      composition={composition}
      title={trial.angle.trim() || opening(trial.body, 48) || t('styleEditor.trial')}
      name={name}
      base={base}
      ready={read.isSuccess}
      comparable={base.length > 0}
      which={<span className="truncate text-xs text-dim">{trial.series}</span>}
      keep={({ line, written, dirty }) => {
        const off =
          !dirty || line.length === 0 || written === undefined || save.isPending || vary.isPending
        const ways = [
          <Button
            key="save"
            variant={heard ? 'ghost' : 'primary'}
            disabled={off}
            title={heard ? t('styleEditor.trialHeard') : undefined}
            onClick={() => {
              if (written !== undefined) save.mutate(written)
            }}
          >
            <Save aria-hidden />
            {t('styleEditor.saveTrial')}
          </Button>,
          <Button
            key="vary"
            variant={heard ? 'primary' : 'ghost'}
            disabled={off}
            onClick={() => {
              if (written !== undefined) vary.mutate(written)
            }}
          >
            <GitBranch aria-hidden />
            {t('styleEditor.varyTrial')}
          </Button>,
        ]
        return heard ? ways.reverse() : ways
      }}
    />
  )
}
