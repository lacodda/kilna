import { Navigate, NavLink, useParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { SectionNav } from '@/components/ui/section-nav'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { SimpleVideoTool } from '@/features/tools/SimpleVideoTool'
import { useKeptScroll } from '@/lib/trail'
import { useRendererState } from '@/features/work/tabs/build/useBuild'

/**
 * The tools that work on files from disk rather than on the space's works
 * (v0.176, FR-15): one for now - a simple video from a picture and a track,
 * rendered into a work or into any file.
 *
 * Laid out as Settings is, a list of tools beside the open one, each its own
 * address: a second tool is a row more, not a new screen.
 */
export const TOOLS = ['simple-video'] as const
export type Tool = (typeof TOOLS)[number]

/** What each tool is called in the list, and the line under its name. */
const WORDS: Record<Tool, { name: string; hint: string }> = {
  'simple-video': { name: 'tools.simpleVideo.name', hint: 'tools.simpleVideo.hint' },
}

function isTool(value: string | undefined): value is Tool {
  return value !== undefined && (TOOLS as readonly string[]).includes(value)
}

export function ToolsView() {
  const { t } = useTranslation()
  const { tool } = useParams()
  // How far down the tool was, for the way back and the rail (v0.197).
  const kept = useKeptScroll('tools.tool')
  // A tool whose plugin is missing or off says so in the list, before it is
  // opened (v0.197): it looked as ready as any other.
  const { renderer, known } = useRendererState()
  const off = (entry: Tool) => entry === 'simple-video' && known && renderer === undefined

  if (!isTool(tool)) return <Navigate to={`/tools/${TOOLS[0]}`} replace />

  return (
    <Frame>
      <ListDetail
        open
        width="rail"
        list={
          <Pane label={t('tools.title')} bodyClassName="flex flex-col gap-4 p-1.5">
            <SectionNav
              label={t('tools.title')}
              labelHidden
              activeId={tool}
              items={TOOLS.map((entry) => ({
                id: entry,
                label: <span className="font-semibold text-text">{t(WORDS[entry].name)}</span>,
                description: off(entry) ? t('tools.pluginOff') : t(WORDS[entry].hint),
              }))}
              // A link, so the back button walks between tools and one can
              // be opened by address.
              render={(item) => <NavLink to={`/tools/${item.id}`} />}
            />
          </Pane>
        }
        detail={
          <Pane
            key={tool}
            label={t(WORDS[tool].name)}
            viewportRef={kept}
            bodyClassName="flex flex-col gap-3 px-4.5 py-4"
          >
            <SimpleVideoTool />
          </Pane>
        }
      />
    </Frame>
  )
}
