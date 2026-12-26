import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, type QueryKey } from '@tanstack/react-query'
import { open } from '@tauri-apps/plugin-dialog'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { startTask } from '@/lib/api/assistant'
import { previewBoardTask, startBoardTask } from '@/lib/api/boards'
import { startCardTask } from '@/lib/api/canon'
import { startCommentTask } from '@/lib/api/comments'
import { previewCoverTask, startCoverTask } from '@/lib/api/ideas'
import { previewReleaseTask, startReleaseTask } from '@/lib/api/releases'
import { previewPhrasesTask, startPhrasesTask, startStyleTask } from '@/lib/api/styles'
import { previewLabTask, startLabTask } from '@/lib/api/trials'
import type {
  CardRequest,
  ComposedTask,
  IdeaRequest,
  PhraseAsked,
  PhraseBatch,
  PhrasesPreview,
  PromptTemplate,
  StartedTask,
  TrialRequest,
} from '@/lib/api/types'
import { humanError } from '@/lib/errors'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Dialog } from '@/components/AppDialog'
import { Field, FieldGroup } from '@/components/ui/field'
import { Textarea } from '@/components/ui/textarea'
import { useTaskStarted } from '@/lib/useChatLabel'

/**
 * What a task is aimed at: a work (on one of its versions, scenes or prompt
 * blocks), a style brick being described, or a comment being answered. The
 * three are composed and started by different commands, and only a work's
 * task takes reference files.
 */
export type TaskTarget =
  | {
      on: 'work'
      workId: string
      versionId?: string
      /** The version the first is compared with, for an action about two. */
      againstId?: string
      sceneId?: string
      /** One prompt block of that scene, when the action is aimed at one. */
      block?: string
    }
  | { on: 'style'; id: string }
  | { on: 'comment'; id: string }
  /** A card of the canon: its facts gathered, or its description written. */
  | { on: 'card'; id: string }
  /** A release: what it goes out under, written (v0.86). */
  | { on: 'release'; id: string }
  /** A publication's board: ideas for its cover, as asked (v0.89). */
  | { on: 'cover'; workId: string; request: IdeaRequest }
  /** Phrases the dictionary does not know, to be explained (v0.94). */
  | { on: 'phrases'; composition: string; phrases: PhraseAsked[] }
  /** An experiment's board: trials, as asked (v0.95). */
  | { on: 'lab'; workId: string; request: TrialRequest }
  /** A board of a work's conception: cards, as asked (v0.99). */
  | { on: 'board'; workId: string; board: string; request: CardRequest }

interface Props {
  open: boolean
  onOpenChange: (open: boolean) => void
  target: TaskTarget
  action: PromptTemplate
  /** What must be stored before the task reads it - a steer typed into a
   *  style, a reply typed under a comment. Run before the task starts. */
  before?: () => Promise<unknown>
  onStarted: (started: StartedTask) => void
}

/** The paths typed in the box, one per line, blanks dropped. */
const pathsOf = (text: string): string[] =>
  text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '')

/**
 * What a task would send, before it is sent.
 *
 * The text is composed by the backend with the very call that starts a task,
 * so what is shown here is what goes — the message with the work's text
 * filled in and the instruction appended, and the method the run is briefed
 * with. Reference files are named by path; the run is given leave to read
 * their folders and told to read them before answering. A path that is not
 * a file is refused here, in the preview, rather than by a run ten minutes
 * later.
 *
 * A style's and a comment's task are previewed the same way since v0.79:
 * each screen that starts one offers to read it first, as a work's action
 * bar does.
 *
 * A list of phrases longer than one run takes goes as several (v1.39), and
 * each of them can be read: the first alone was shown before, over a button
 * that started them all.
 */
export function TaskPreviewDialog({
  open: isOpen,
  onOpenChange,
  target,
  action,
  before,
  onStarted,
}: Props) {
  const { t, i18n } = useTranslation()
  const taskStarted = useTaskStarted()
  const [attachmentsText, setAttachmentsText] = useState('')
  // What the preview is composed against: set when the box is left, so a
  // half-typed path is not sent to be checked keystroke by keystroke.
  const [attachments, setAttachments] = useState<string[]>([])
  // What this run may read besides its prompt: a work's files, when the setting
  // opens them. A run that reads the web is given none of them.
  const sightOf = 'workId' in target && action.web !== true ? target.workId : null
  const sight =
    useQuery({
      ...queries.runSight(sightOf ?? ''),
      enabled: isOpen && sightOf !== null,
    }).data ?? []

  const read =
    target.on === 'work'
      ? queries.taskPreview(target.workId, action.key, {
          versionId: target.versionId,
          againstId: target.againstId,
          sceneId: target.sceneId,
          block: target.block,
          attachments,
        })
      : target.on === 'style'
        ? queries.styleTaskPreview(target.id, action.key)
        : target.on === 'card'
          ? queries.cardTaskPreview(target.id, action.key)
          : target.on === 'release'
            ? {
                queryKey: keys.taskPreview(['release', target.id, action.key]),
                queryFn: () => previewReleaseTask(target.id, action.key),
              }
            : target.on === 'cover'
              ? {
                  queryKey: keys.taskPreview(['cover', target.workId, action.key, target.request]),
                  queryFn: () => previewCoverTask(target.workId, action.key, target.request),
                }
              : target.on === 'phrases'
                ? {
                    queryKey: keys.taskPreview([
                      'phrases',
                      target.composition,
                      action.key,
                      target.phrases,
                    ]),
                    queryFn: (): Promise<ComposedTask | PhrasesPreview> =>
                      previewPhrasesTask(target.composition, target.phrases, action.key),
                  }
                : target.on === 'lab'
                  ? {
                      queryKey: keys.taskPreview([
                        'lab',
                        target.workId,
                        action.key,
                        target.request,
                      ]),
                      queryFn: () => previewLabTask(target.workId, action.key, target.request),
                    }
                  : target.on === 'board'
                    ? {
                        queryKey: keys.taskPreview([
                          'board',
                          target.workId,
                          action.key,
                          target.request,
                        ]),
                        queryFn: () => previewBoardTask(target.workId, action.key, target.request),
                      }
                    : queries.commentTaskPreview(target.id, action.key, i18n.language)
  const preview = useQuery<ComposedTask | PhrasesPreview>({
    ...(read as { queryKey: QueryKey; queryFn: () => Promise<ComposedTask | PhrasesPreview> }),
    enabled: isOpen,
    staleTime: 0,
    retry: false,
  })
  const inBatches =
    preview.data !== undefined && 'batches' in preview.data ? preview.data : undefined
  const batches = inBatches?.batches ?? []
  const [turned, setTurned] = useState(0)
  const at = Math.min(turned, Math.max(0, batches.length - 1))
  const composed =
    preview.data === undefined
      ? undefined
      : 'batches' in preview.data
        ? preview.data.batches[at]?.composed
        : preview.data

  const start = useAppMutation({
    mutationFn: async () => {
      await before?.()
      switch (target.on) {
        case 'work':
          return startTask(target.workId, action.key, {
            versionId: target.versionId,
            againstId: target.againstId,
            sceneId: target.sceneId,
            block: target.block,
            attachments: pathsOf(attachmentsText),
          })
        case 'style':
          return startStyleTask(target.id, action.key)
        case 'comment':
          return startCommentTask(target.id, action.key, i18n.language)
        case 'card':
          return startCardTask(target.id, action.key)
        case 'release':
          return startReleaseTask(target.id, action.key)
        case 'cover':
          return startCoverTask(target.workId, action.key, target.request)
        case 'phrases': {
          // Explained in batches (v0.175): the first one started is the
          // chat to open, and what waits for a slot is said.
          const tasks = await startPhrasesTask(target.composition, target.phrases, action.key)
          if (tasks.queued > 0) {
            say.info(
              t('assistant.batchQueued', { started: tasks.started.length, queued: tasks.queued }),
            )
          }
          return tasks.started.at(0) ?? null
        }
        case 'lab':
          return startLabTask(target.workId, action.key, target.request)
        case 'board':
          return startBoardTask(target.workId, action.key, target.board, target.request)
      }
    },
    refresh: [keys.activeTasks, keys.allChats],
    onSuccess: (started) => {
      if (started === null) {
        onOpenChange(false)
        return
      }
      say.info(taskStarted(started))
      onStarted(started)
    },
  })

  const choose = async () => {
    const chosen = await open({ multiple: true, title: t('assistant.attachChoose') })
    const picked = chosen === null ? [] : Array.isArray(chosen) ? chosen : [chosen]
    if (picked.length === 0) return
    const next = [...pathsOf(attachmentsText), ...picked.filter((p) => typeof p === 'string')]
    const unique = next.filter((path, index) => next.indexOf(path) === index)
    setAttachmentsText(unique.join('\n'))
    setAttachments(unique)
  }

  // A backend refusal is an object; String() of it read "[object Object]".
  const problem = preview.error === null ? null : humanError(preview.error)

  return (
    <Dialog
      open={isOpen}
      onOpenChange={onOpenChange}
      title={t('assistant.previewTitle', { label: sayLabel(action.label) })}
      description={t('assistant.previewHint')}
      size="xl"
      footer={
        <>
          {inBatches !== undefined && batches.length > 1 && (
            <p className="mr-auto text-xs text-dim">
              <WhenTheyStart preview={inBatches} />
            </p>
          )}
          <Button
            variant="primary"
            disabled={start.isPending || preview.isError || preview.isPending}
            onClick={() => {
              start.mutate()
            }}
          >
            {batches.length > 1
              ? t('assistant.batches.start', { count: batches.length })
              : t('assistant.previewStart')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        {problem !== null && (
          <p role="alert" className="text-sm text-bad">
            {problem}
          </p>
        )}
        {batches.length > 1 && <BatchPager batches={batches} at={at} onTurn={setTurned} />}
        {composed !== undefined && (
          <>
            <FieldGroup label={t('assistant.previewMessage')}>
              <pre className="selectable whitespace-pre-wrap rounded-xl border border-line bg-soft px-3 py-2 font-mono text-xs">
                {composed.prompt}
              </pre>
            </FieldGroup>
            {composed.method !== undefined && (
              <details className="flex flex-col gap-1">
                <summary className="cursor-pointer caption">{t('assistant.previewMethod')}</summary>
                <pre className="selectable mt-1 whitespace-pre-wrap rounded-xl border border-line bg-soft px-3 py-2 font-mono text-xs">
                  {composed.method}
                </pre>
              </details>
            )}
          </>
        )}
        {/* What the person opened to runs, said before this one starts: the
            same paths its brief will name. */}
        {sight.length > 0 && (
          <FieldGroup label={t('assistant.sightTitle')} help={t('assistant.sightHint')}>
            <ul className="selectable flex flex-col gap-0.5 font-mono text-xs break-all text-dim">
              {sight.map((path) => (
                <li key={path}>{path}</li>
              ))}
            </ul>
          </FieldGroup>
        )}
        {/* Reference files travel with a work's task only: a style is
            described from its own references, a reply from its comment. */}
        {target.on === 'work' && (
          <>
            <Field label={t('assistant.attachments')} help={t('assistant.attachmentsHint')}>
              <Textarea
                autoResize
                maxRows={6}
                rows={2}
                className="font-mono text-xs"
                value={attachmentsText}
                placeholder={t('assistant.attachmentsPlaceholder')}
                onChange={(event) => setAttachmentsText(event.target.value)}
                onBlur={(event) => setAttachments(pathsOf(event.target.value))}
              />
            </Field>
            <div>
              <Button size="sm" onClick={() => void choose()}>
                {t('assistant.attachChoose')}
              </Button>
            </div>
          </>
        )}
      </div>
    </Dialog>
  )
}

/** Which of the batches is read, and a step to the next. */
function BatchPager({
  batches,
  at,
  onTurn,
}: {
  batches: readonly PhraseBatch[]
  at: number
  onTurn: (at: number) => void
}) {
  const { t } = useTranslation()
  const batch = batches[at]!
  return (
    <div
      role="group"
      aria-label={t('assistant.batches.title')}
      className="flex min-w-0 items-center gap-1.5 rounded-xl border border-line bg-soft px-2 py-1.5 text-xs"
    >
      <Button
        size="icon-sm"
        variant="icon"
        title={t('assistant.batches.previous')}
        aria-label={t('assistant.batches.previous')}
        disabled={at === 0}
        onClick={() => onTurn(at - 1)}
      >
        <ChevronLeft aria-hidden />
      </Button>
      <span className="shrink-0 font-semibold tabular-nums" aria-live="polite">
        {t('assistant.batches.at', { at: at + 1, of: batches.length })}
      </span>
      <Button
        size="icon-sm"
        variant="icon"
        title={t('assistant.batches.next')}
        aria-label={t('assistant.batches.next')}
        disabled={at === batches.length - 1}
        onClick={() => onTurn(at + 1)}
      >
        <ChevronRight aria-hidden />
      </Button>
      <span className="min-w-0 truncate text-dim">
        {t('assistant.batches.phrases', { count: batch.phrases })},{' '}
        <span className="font-mono">{batch.first}</span> -{' '}
        <span className="font-mono">{batch.last}</span>
      </span>
    </div>
  )
}

/** How many runs the phrases are, and which of them wait for a slot. */
function WhenTheyStart({ preview }: { preview: PhrasesPreview }) {
  const { t } = useTranslation()
  const runs = preview.batches.length
  const now = Math.min(preview.slots, runs)
  const phrases = preview.batches.reduce((sum, batch) => sum + batch.phrases, 0)
  return (
    <>
      {t('assistant.batches.phrases', { count: phrases })}
      {', '}
      {t('assistant.batches.runs', { count: runs })}:{' '}
      {[
        now > 0 ? t('assistant.batches.now', { count: now }) : null,
        runs > now ? t('assistant.batches.wait', { count: runs - now }) : null,
      ]
        .filter((part) => part !== null)
        .join(', ')}
      .
    </>
  )
}
