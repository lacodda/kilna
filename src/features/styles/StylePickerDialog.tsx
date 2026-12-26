import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ArrowUp, X } from 'lucide-react'
import { thumbSrc } from '@/lib/api/assets'
import type { StyleBrick } from '@/lib/api/types'
import { isWordsForm, styleName } from '@/lib/styleBrick'
import { queries } from '@/lib/query/queries'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { styleIconOf } from '@/lib/styleIcon'
import { useDebounced } from '@/lib/useDebounced'
import { Button } from '@/components/ui/button'
import { Dialog } from '@/components/AppDialog'
import { Input } from '@/components/ui/input'
import { EmptyState } from '@/components/ui/empty-state'
import { RowButton } from '@/components/ui/list-row'

/**
 * Picking the styles an action builds its prompt from.
 *
 * Opened by an action whose template reads `{styles}`, before the run starts:
 * which parts a picture is built from is the question being asked, and it is a
 * different answer every time, so it is not kept on the work.
 *
 * **The order is the answer too.** The picked list is a list, not a set: the
 * first is the spine of the picture and the last is a detail, and the prompt
 * carries them that way. So picked styles show in the order they were picked
 * and can be moved, rather than snapping back into the dictionary's order.
 */
export function StylePickerDialog({
  open,
  onOpenChange,
  onStart,
  actionLabel,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Start the action with these styles, in this order. */
  onStart: (styleBrickIds: string[]) => void
  actionLabel: string
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const types = styleTypesOf(config)

  const [picked, setPicked] = useState<string[]>([])
  const [text, setText] = useState('')
  const query = useDebounced(text, 200)

  // Only what can go into a prompt: a draft is unfinished by definition, and a
  // picker quietly full of things nobody has touched is how a dictionary rots.
  const bricks = useQuery(queries.readyStyleBricks(query))

  const byId = useMemo(
    () => new Map((bricks.data ?? []).map((one) => [one.id, one])),
    [bricks.data],
  )
  const labelOfType = useMemo(
    () => new Map(types.map((one) => [one.key, sayLabel(one.label)])),
    [types],
  )

  // A retired type builds nothing any more: its work is the constructor's.
  const retired = new Set(
    types.filter((one) => one.retired !== undefined && one.retired !== null).map((one) => one.key),
  )
  // A phrase is written into a text, and rules are what one is written by:
  // neither is ever built into a picture (v0.94, v1.40).
  const words = new Set(types.filter((one) => isWordsForm(one.form)).map((one) => one.key))
  const available = (bricks.data ?? []).filter(
    (one) => !picked.includes(one.id) && !retired.has(one.type_key) && !words.has(one.type_key),
  )
  const chosen = picked
    .map((id) => byId.get(id))
    .filter((one): one is StyleBrick => one !== undefined)

  const move = (from: number, to: number) => {
    if (to < 0 || to >= picked.length) return
    const next = [...picked]
    const [taken] = next.splice(from, 1)
    if (taken === undefined) return
    next.splice(to, 0, taken)
    setPicked(next)
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={actionLabel}
      description={t('styles.pickBody')}
      size="lg"
      footer={
        <Button
          variant="primary"
          disabled={picked.length === 0}
          onClick={() => {
            onStart(picked)
          }}
        >
          {t('styles.buildFrom', { count: picked.length })}
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        {chosen.length > 0 && (
          <ol className="flex flex-col gap-1.5">
            {chosen.map((one, index) => {
              const Icon = styleIconOf(types.find((type) => type.key === one.type_key))
              return (
                <li
                  key={one.id}
                  className="flex items-center gap-2 rounded-lg border border-line bg-raise px-2 py-1.5"
                >
                  <span className="w-4 shrink-0 text-center text-xs text-faint tabular-nums">
                    {index + 1}
                  </span>
                  <Icon aria-hidden className="size-4 shrink-0 text-dim" />
                  <span className="min-w-0 flex-1 truncate text-sm">
                    <span className="text-faint">
                      {labelOfType.get(one.type_key) ?? one.type_key} ·{' '}
                    </span>
                    {styleName(one)}
                  </span>
                  {/* Buttons rather than a drag handle: two or three parts is
                      the usual number, and a drag surface for three rows is
                      more machinery than the job needs. */}
                  <span className="flex shrink-0 items-center">
                    <Button
                      size="icon-sm"
                      variant="icon"
                      aria-label={t('styles.moveUp')}
                      disabled={index === 0}
                      onClick={() => move(index, index - 1)}
                    >
                      <ArrowUp aria-hidden />
                    </Button>
                    <Button
                      size="icon-sm"
                      variant="icon"
                      aria-label={t('styles.unpick')}
                      onClick={() => setPicked(picked.filter((id) => id !== one.id))}
                    >
                      <X aria-hidden />
                    </Button>
                  </span>
                </li>
              )
            })}
          </ol>
        )}

        <Input
          value={text}
          onChange={(event) => setText(event.target.value)}
          placeholder={t('styles.search')}
          aria-label={t('styles.search')}
        />

        {available.length === 0 ? (
          <EmptyState
            title={picked.length > 0 ? t('styles.allPicked') : t('styles.noneReady')}
            body={picked.length > 0 ? undefined : t('styles.noneReadyBody')}
            className="min-h-40"
          />
        ) : (
          <ul className="flex max-h-72 flex-col gap-1 overflow-y-auto">
            {available.map((one) => {
              const Icon = styleIconOf(types.find((type) => type.key === one.type_key))
              return (
                <li key={one.id}>
                  <RowButton
                    onClick={() => setPicked([...picked, one.id])}
                    start={
                      <>
                        <Cover brick={one} />
                        <Icon aria-hidden className="ml-2" />
                      </>
                    }
                    description={one.description ?? undefined}
                  >
                    <span className="font-normal text-faint">
                      {labelOfType.get(one.type_key) ?? one.type_key} ·{' '}
                    </span>
                    {styleName(one)}
                  </RowButton>
                </li>
              )
            })}
          </ul>
        )}
      </div>
    </Dialog>
  )
}

/** The first reference, small: a style is recognised by what it looks like. */
function Cover({ brick }: { brick: StyleBrick }) {
  const references = useQuery({
    ...queries.styleReferences(brick.id),
    enabled: brick.reference_count > 0,
  })
  const cover = references.data?.[0]
  if (cover === undefined) return <span className="size-8 shrink-0 rounded bg-soft" />
  return (
    <img
      src={thumbSrc(cover.path, 32)}
      alt=""
      className="size-8 shrink-0 rounded object-cover"
      draggable={false}
    />
  )
}
