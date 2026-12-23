import { useEffect, useLayoutEffect, useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate, useParams } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import type { Composition, StyledWork } from '@/lib/api/types'
import { leaveTool } from '@/lib/dock'
import { queries } from '@/lib/query/queries'
import { editStyleOf, STYLE_EDITOR } from '@/lib/styleEditor'
import { useEntryState, useKeptScroll } from '@/lib/trail'
import { useProfile } from '@/lib/useProfile'
import { EmptyState } from '@/components/ui/empty-state'
import { Chip } from '@/components/ui/chip'
import { Frame, ListDetail, ListDetailBack, Pane } from '@/components/ui/frame'
import { Input } from '@/components/ui/input'
import { RowButton } from '@/components/ui/list-row'
import { SkeletonList } from '@/components/ui/skeleton'
import { Loaded } from '@/components/Loaded'
import { VersionEditor } from '@/features/styles/editor/VersionEditor'

/**
 * The style editor as a section of its own (v1.32): every work that has a
 * style to write, with the one it has, beside the bench - for an evening of
 * styles rather than one song. The open work is part of the address, so back
 * walks between songs.
 */
export function StyleSection() {
  const { config } = useProfile()
  const { workId } = useParams()
  // The same bench beside itself would be two hands on one line.
  useLayoutEffect(() => leaveTool(STYLE_EDITOR), [])
  const works = useQuery(queries.works())
  const kind = works.data?.find((one) => one.id === workId)?.kind
  const compositions = config.compose ?? []
  // One composition is the rule; a craft with two opens on the one the open
  // work is written by.
  const composition =
    compositions.find((one) => kind !== undefined && one.kinds.includes(kind)) ?? compositions[0]
  return composition === undefined ? null : (
    <Section key={composition.key} composition={composition} workId={workId} />
  )
}

function Section({ composition, workId }: { composition: Composition; workId?: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const styled = useQuery(queries.styledWorks(composition.key))
  const [text, setText] = useEntryState('styleSection.text', '')
  const [unwritten, setUnwritten] = useEntryState('styleSection.unwritten', false)
  const kept = useKeptScroll('styleSection')

  // What the editor keeps is of the work it is on: a version picked in one
  // song is not looked for in the next.
  useEffect(() => {
    if (workId !== undefined) editStyleOf(workId)
  }, [workId])

  const without = (styled.data ?? []).filter((one) => one.text === undefined).length
  const shown = useMemo(() => {
    const wanted = text.trim().toLowerCase()
    return (styled.data ?? []).filter(
      (one) =>
        (!unwritten || one.text === undefined) &&
        (one.title.toLowerCase().includes(wanted) ||
          (one.text ?? '').toLowerCase().includes(wanted)),
    )
  }, [styled.data, text, unwritten])
  const open = styled.data?.find((one) => one.work_id === workId)

  return (
    <Frame>
      <Loaded query={styled} plain fill skeleton={<SkeletonList rows={6} />}>
        {(all) =>
          all.length === 0 ? (
            <EmptyState title={t('styleEditor.none')} body={t('styleEditor.sectionNone')} />
          ) : (
            <ListDetail
              open={open !== undefined}
              list={
                <Pane
                  label={t('styleEditor.songs')}
                  viewportRef={kept}
                  head={
                    <>
                      <Input
                        className="min-w-0 flex-1"
                        value={text}
                        onChange={(event) => setText(event.target.value)}
                        placeholder={t('styleEditor.findSong')}
                        aria-label={t('styleEditor.findSong')}
                      />
                      {(without > 0 || unwritten) && (
                        <Chip pressed={unwritten} onPressedChange={setUnwritten} count={without}>
                          {t('styleEditor.unwritten')}
                        </Chip>
                      )}
                    </>
                  }
                >
                  {shown.length === 0 ? (
                    <p className="p-3 text-sm text-dim">{t('styleEditor.noSong')}</p>
                  ) : (
                    <ul className="flex flex-col gap-0.5">
                      {shown.map((one) => (
                        <li key={one.work_id}>
                          <Row
                            work={one}
                            selected={one.work_id === workId}
                            onOpen={() => void navigate(`/style-editor/${one.work_id}`)}
                          />
                        </li>
                      ))}
                    </ul>
                  )}
                </Pane>
              }
              detail={
                open === undefined ? (
                  <EmptyState title={t('styleEditor.pickSong')} className="flex-1" />
                ) : (
                  <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2 rounded-lg border border-line bg-bg p-4">
                    <ListDetailBack
                      label={t('styleEditor.songs')}
                      className="self-start"
                      onClick={() => void navigate('/style-editor')}
                    />
                    <VersionEditor
                      key={open.work_id}
                      workId={open.work_id}
                      composition={composition}
                    />
                  </div>
                )
              }
            />
          )
        }
      </Loaded>
    </Frame>
  )
}

function Row({
  work,
  selected,
  onOpen,
}: {
  work: StyledWork
  selected: boolean
  onOpen: () => void
}) {
  const { t } = useTranslation()
  return (
    <RowButton
      selected={selected}
      onClick={onOpen}
      description={
        work.text === undefined ? (
          <span className="text-warn">{t('styleEditor.notWritten')}</span>
        ) : (
          <span className="font-mono">{work.text}</span>
        )
      }
      end={work.versions > 1 ? `v${work.versions}` : undefined}
    >
      {work.title}
    </RowButton>
  )
}
