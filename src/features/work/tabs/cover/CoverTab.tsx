import { fixCover } from '@/lib/coverFix'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Maximize2, Minimize2 } from 'lucide-react'
import { useQuery } from '@tanstack/react-query'
import type { Work } from '@/lib/api/types'
import { useOneOpen } from '@/lib/folded'
import { queries } from '@/lib/query/queries'
import { useEntryState, WALKED } from '@/lib/trail'
import { SkeletonList } from '@/components/ui/skeleton'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Button } from '@/components/ui/button'
import { Frame } from '@/components/ui/frame'
import { Scroll } from '@/components/Scroll'
import { Loaded } from '@/components/Loaded'
import { ReleaseMetaStatus } from '@/features/work/ReleaseMetaStatus'
import { ConceptColumn } from '@/features/work/tabs/cover/ConceptColumn'
import { CoverProblems, CoverReferences } from '@/features/work/tabs/cover/CoverNotes'
import { CoverPromptBar, CoverPrompts } from '@/features/work/tabs/cover/CoverPrompts'
import { Neighbours } from '@/features/work/Neighbours'
import { CoverResult } from '@/features/work/tabs/cover/CoverResult'
import { isCoverPicture } from '@/lib/coverPictures'
import { CoverStage } from '@/features/work/tabs/cover/CoverStage'
import { IdeaBoard } from '@/features/work/tabs/cover/IdeaBoard'
import { Shortlist } from '@/features/work/tabs/cover/Shortlist'
import { Stage } from '@/components/Stage'
import { RedrawBadge } from '@/features/work/tabs/cover/RedrawBadge'
import { coverHoldsAnything, useCoverEdit } from '@/features/work/tabs/cover/useCoverEdit'
import { PluginBar } from '@/features/work/PluginBar'

interface Props {
  work: Work
}

type View = 'ideas' | 'constructor'

/**
 * The Cover tab of a publication: the board of ideas (v0.89) and the
 * constructor (v0.88, ADR 0049), one switch between them as in the mockup.
 *
 * A cover with nothing in it opens on the ideas - "Make…" lands here with
 * ideas on the way - and one that holds anything opens on the constructor,
 * where its prompt is. An idea taken in from the board shows in the
 * constructor at once.
 *
 * The constructor is laid out as the mockup's: a fixed column of choices,
 * the rest for what they make. Every choice is saved as it is made and the
 * prompt is written on the Rust side from what is saved, so the stage and the
 * prompt always say the same thing - and an agent reading the work over MCP
 * gets the same words.
 *
 * Where the release meta is being written stands on top of both: "Make…"
 * lands a new publication here, and the job it started is the first thing to
 * see.
 *
 * The constructor takes the whole window as the text does (v0.146): under the
 * card's header and tabs it had half a laptop's screen, the choices a few
 * rows of it. On the stage it keeps everything it holds - the stage is a
 * portal, so only its place changes - and Escape brings it back.
 */
export function CoverTab({ work }: Props) {
  const { t } = useTranslation()
  const [format, setFormat] = useState<string | null>(null)
  const [view, show] = useState<View>(() =>
    coverHoldsAnything(work.cover) ? 'constructor' : 'ideas',
  )
  const edit = useCoverEdit(work)
  const cover = useQuery(queries.coverView(work.id, format))
  const board = useQuery(queries.coverBoard(work.id))
  const pictured = (useQuery(queries.assets(work.id)).data ?? []).some(isCoverPicture)
  // Kept through a walk: going over covers on the whole window, the next one
  // comes up on it too (v0.235).
  const [staged, setStaged] = useEntryState(`${WALKED}cover.staged`, false)
  const [openPart, setOpenPart] = useOneOpen('cover.made', null)
  const promptShown = openPart === 'prompt'
  const showPrompt = (shown: boolean) => setOpenPart(shown ? 'prompt' : null)

  const stageButton = (
    <Button
      variant={staged ? 'soft' : 'icon'}
      size="icon-sm"
      aria-pressed={staged}
      title={staged ? t('cover.unstage') : t('cover.stage')}
      aria-label={staged ? t('cover.unstage') : t('cover.stage')}
      onClick={() => setStaged(!staged)}
      className="shrink-0"
    >
      {staged ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
    </Button>
  )

  // The shortlist at the button's left (v1.4), under the card and on the
  // whole window alike: as wide as the row has left, and no wider.
  const tools = (
    <div className="ml-auto flex min-w-40 flex-1 items-center justify-end gap-1.5">
      {board.data !== undefined && (
        <Shortlist workId={work.id} board={board.data} cover={work.cover} />
      )}
      {stageButton}
    </div>
  )

  const constructorPane = (
    <div className="flex min-h-0 min-w-0 flex-1 gap-2.5">
      <div className="flex min-h-0 w-98 shrink-0 flex-col">
        <ConceptColumn
          cover={work.cover}
          view={cover.data}
          change={edit.change}
          onAllIdeas={() => {
            setStaged(false)
            show('ideas')
          }}
        />
      </div>
      {/* One line of the prompt that stands, and one scroll under it
          (v0.234): what the cover looks like and what came back. */}
      <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2">
        <Loaded query={cover} skeleton={<SkeletonList rows={4} secondary={false} />} plain fill>
          {(data) => {
            // Words written by hand are the prompt: there is no reading it
            // apart from writing it.
            const shown = promptShown || !data.built
            return (
              <>
                <CoverPromptBar
                  cover={work.cover}
                  view={data}
                  change={edit.change}
                  workId={work.id}
                  kind={work.kind}
                  shown={shown}
                  onShown={data.built ? showPrompt : undefined}
                />
                <Scroll
                  label={t('cover.made')}
                  className="min-h-0 min-w-0 flex-1"
                  contentClassName="@container flex flex-col gap-2.5 p-0.5"
                >
                  <CoverProblems
                    problems={data.problems}
                    onFix={(fix) => edit.change((cover) => fixCover(cover, fix))}
                  />
                  {shown && <CoverPrompts cover={work.cover} view={data} change={edit.change} />}
                  {/* A picture that came back is what there is to look at,
                      and goes first; until there is one, the sketch is. */}
                  <div className="grid items-start gap-2.5 @4xl:grid-cols-2">
                    {pictured && <CoverResult key="result" work={work} view={data} />}
                    <CoverStage
                      key="stage"
                      view={data}
                      mark={work.cover.mark}
                      onFormat={setFormat}
                    />
                    {!pictured && <CoverResult key="result" work={work} view={data} />}
                  </div>
                  {/* A picture generator's command (v0.158): its pictures land
                      beside the cover, to choose from. */}
                  <PluginBar target="cover" id={work.id} />
                  <CoverReferences references={data.references} />
                </Scroll>
              </>
            )
          }}
        </Loaded>
      </div>
    </div>
  )

  return (
    <Frame>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2.5">
        <ReleaseMetaStatus work={work} />
        <div className="flex shrink-0 flex-wrap items-center gap-2.5">
          <SegmentedControl
            aria-label={t('ideas.views')}
            value={view}
            onValueChange={(next) => show(next as View)}
          >
            <Segment value="ideas">
              {t('ideas.title')}
              <span className="font-mono text-2xs text-faint">
                {(board.data?.ideas.length ?? 0) + (board.data?.siblings.length ?? 0)}
              </span>
            </Segment>
            <Segment value="constructor">{t('ideas.constructor')}</Segment>
          </SegmentedControl>
          <span className="text-2xs text-faint">
            {view === 'ideas' ? t('ideas.noMaster') : t('ideas.savedAsMade')}
          </span>
          <RedrawBadge work={work} />
          {view === 'constructor' && !staged && tools}
        </div>

        {view === 'ideas' ? (
          <Loaded query={board} skeleton={<SkeletonList rows={3} secondary={false} />} plain fill>
            {(data) => <IdeaBoard work={work} board={data} onTaken={() => show('constructor')} />}
          </Loaded>
        ) : staged ? (
          <Stage onClose={() => setStaged(false)}>
            <div className="flex shrink-0 items-center gap-2.5 pb-2">
              <Neighbours workId={work.id} />
              <b className="min-w-0 truncate text-sm font-semibold">{work.title}</b>
              <RedrawBadge work={work} />
              <span className="text-2xs text-faint">{t('ideas.savedAsMade')}</span>
              {tools}
            </div>
            {constructorPane}
          </Stage>
        ) : (
          constructorPane
        )}
      </div>
    </Frame>
  )
}
