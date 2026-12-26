import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { PenLine, Save, Sparkles } from 'lucide-react'
import { proseActionFor, reviewActionFor } from '@/lib/actions'
import { startTask } from '@/lib/api/assistant'
import type { Composition, TaskAbout } from '@/lib/api/types'
import { createVersion, setMainVersion } from '@/lib/api/versions'
import { isDraft } from '@/lib/commentary'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { draftOf, editStyleOf, keepLine, useStyleEditor } from '@/lib/styleEditor'
import { filedBlocks, pickOf } from '@/lib/styleLine'
import { say } from '@/lib/toast'
import { say as sayLabel, useProfile, useVocabulary, useWorkKind } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Loaded } from '@/components/Loaded'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { SkeletonList } from '@/components/ui/skeleton'
import { LineBench, type LineNow } from '@/features/styles/editor/LineBench'
import { useTaskStarted } from '@/lib/useChatLabel'

/**
 * A work's style on the bench (v1.31, ADR 0187). What it opens is a version,
 * and what it saves is the next one: the version read is never written over,
 * so every style a song was made with stays.
 */
export function VersionEditor({
  workId,
  composition,
}: {
  workId: string
  composition: Composition
}) {
  const { t } = useTranslation()
  const taskStarted = useTaskStarted()
  const { config } = useProfile()
  const kind = useWorkKind(workId)
  const draftRole = isDraft(useVocabulary(workId).version_roles, composition.role)
  const state = useStyleEditor()
  const work = useQuery(queries.work(workId))
  const [main, setMain] = useState(true)

  const versions = useQuery(queries.versions(workId))
  const lane = (versions.data ?? []).filter((one) => one.role === composition.role)
  // The version the role reads as: the main one, or the newest where none is.
  const standing = lane.find((one) => one.is_main || one.is_current) ?? lane[0] ?? null
  const version = lane.find((one) => one.id === state.version) ?? standing
  const read = useQuery({
    ...queries.styleLine(composition.key, version?.id ?? ''),
    enabled: version !== null,
  })
  const base = useMemo(() => (read.data ?? []).map(pickOf), [read.data])
  const name = draftOf(workId, version?.id ?? null)

  const number = Math.max(0, ...lane.map((one) => one.revision)) + 1
  const save = useAppMutation({
    mutationFn: async ({ text, phrases }: NonNullable<LineNow['written']>) => {
      const blocks = filedBlocks(phrases)
      const made = await createVersion(workId, {
        role: composition.role,
        body: text,
        make_current: draftRole && main,
        parent_version_id: version?.id,
        ...(Object.keys(blocks).length === 0 ? {} : { meta: { blocks } }),
      })
      if (!draftRole) {
        if (main) await setMainVersion(workId, made.id)
        // Where none was chosen the newest stands for the role: one saved to
        // be tried would take that place without a word.
        else if (standing !== null && !standing.is_main) await setMainVersion(workId, standing.id)
      }
      return made
    },
    failure: 'styleEditor.failed',
    refresh: refresh.version(workId),
    onSuccess: (made) => {
      keepLine(name, null)
      editStyleOf(workId, made.id)
      say.ok(t('styleEditor.saved', { number: made.revision }))
    },
  })

  const prose = proseActionFor(config, kind, composition.role)
  const review = reviewActionFor(config, kind)
  const ask = useAppMutation({
    mutationFn: ({ action, about }: { action: string; about: TaskAbout }) =>
      startTask(workId, action, about),
    refresh: [keys.activeTasks, keys.allChats],
    onSuccess: (started) => say.info(taskStarted(started)),
  })

  const tools = ({ written, dirty }: LineNow) => {
    const bricks = (written?.phrases ?? []).flatMap(({ brick_id }) => brick_id ?? [])
    const own = (written?.phrases.length ?? 0) - bricks.length
    return (
      <>
        {prose !== undefined && (
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={sayLabel(prose.label)}
            // It is written out of the dictionary's phrases, with what each
            // means: one the dictionary lacks says nothing to write from.
            title={
              own > 0
                ? `${sayLabel(prose.label)}. ${t('styleEditor.proseLeavesOut', { count: own })}`
                : sayLabel(prose.label)
            }
            disabled={bricks.length === 0 || ask.isPending}
            onClick={() =>
              ask.mutate({
                action: prose.key,
                about: { versionId: version?.id, styleBrickIds: bricks },
              })
            }
          >
            <PenLine aria-hidden />
          </Button>
        )}
        {review !== undefined && (
          <Button
            variant="icon"
            size="icon-sm"
            aria-label={t('styleEditor.review')}
            title={
              dirty || version === null ? t('styleEditor.reviewSaveFirst') : t('styleEditor.review')
            }
            disabled={dirty || version === null || ask.isPending}
            onClick={() => ask.mutate({ action: review.key, about: { versionId: version?.id } })}
          >
            <Sparkles aria-hidden />
          </Button>
        )}
      </>
    )
  }

  // A version that would not be read is said, not shown as an empty line.
  if (read.isError) {
    return (
      <Loaded query={read} plain>
        {() => null}
      </Loaded>
    )
  }
  return (
    <Loaded query={versions} plain fill skeleton={<SkeletonList rows={6} />}>
      {() => (
        <LineBench
          workId={workId}
          composition={composition}
          title={work.data?.title ?? ''}
          name={name}
          base={base}
          ready={version === null || read.isSuccess}
          comparable={version !== null}
          which={
            version === null ? (
              <span className="text-xs text-dim">{t('styleEditor.newVersion')}</span>
            ) : (
              <Select
                aria-label={t('styleEditor.version')}
                className="w-36"
                value={version.id}
                onChange={(id) => editStyleOf(workId, id)}
                options={lane.map((one) => ({
                  value: one.id,
                  label: `v${one.revision}${one.id === standing?.id ? ` · ${t('styleEditor.main')}` : ''}`,
                }))}
              />
            )
          }
          tools={tools}
          keep={({ line, written, dirty }) => (
            <>
              <Button
                variant="primary"
                disabled={!dirty || line.length === 0 || written === undefined || save.isPending}
                onClick={() => {
                  if (written !== undefined) save.mutate(written)
                }}
              >
                <Save aria-hidden />
                {t('styleEditor.save', { number })}
              </Button>
              <Checkbox checked={main} onCheckedChange={(on) => setMain(on)}>
                {t('styleEditor.makeMain')}
              </Checkbox>
            </>
          )}
        />
      )}
    </Loaded>
  )
}
