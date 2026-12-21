import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ChevronDown, ChevronRight, CloudDownload, Folder, RefreshCw } from 'lucide-react'
import { cloudFetch } from '@/lib/api/cloud'
import type { CloudMark as Mark, Transfer } from '@/lib/api/types'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame, Pane } from '@/components/ui/frame'
import { SkeletonList } from '@/components/ui/skeleton'
import { ConfirmAction } from '@/components/ConfirmAction'
import { Loaded } from '@/components/Loaded'
import { CloudMark } from '@/features/cloud/CloudMark'

/** A folder of the files outside the works, with what lies under it at
 *  any depth counted. */
interface Node {
  /** Its last step; the media folder itself has none. */
  name: string
  /** Its steps from the media folder, `/` between them. */
  path: string
  folders: Node[]
  /** The files lying in it, not below. */
  files: Mark[]
  /** Every file under it, at any depth. */
  all: Mark[]
}

/** The files as a tree of their folders: each level by name, folders
 *  before files, as a file manager draws one. */
function treeOf(marks: Mark[]): Node {
  const root: Node = { name: '', path: '', folders: [], files: [], all: [] }
  for (const mark of marks) {
    const steps = mark.relative.split('/')
    steps.pop()
    let node = root
    node.all.push(mark)
    for (const step of steps) {
      let next = node.folders.find((one) => one.name === step)
      if (next === undefined) {
        next = {
          name: step,
          path: node.path === '' ? step : `${node.path}/${step}`,
          folders: [],
          files: [],
          all: [],
        }
        node.folders.push(next)
      }
      next.all.push(mark)
      node = next
    }
    node.files.push(mark)
  }
  const order = (node: Node) => {
    node.folders.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }))
    node.folders.forEach(order)
  }
  order(root)
  return root
}

/** A path as transfers and marks both say it: one case, one slash. */
const placeOf = (path: string) => path.replaceAll('\\', '/').toLowerCase()

const nameOf = (mark: Mark) => mark.relative.slice(mark.relative.lastIndexOf('/') + 1)

/** A folder's files to bring back, asked about first: they may be
 *  hundreds, and the disk takes what they weigh. */
interface Asking {
  folder: string
  marks: Mark[]
}

/**
 * What the cloud holds of the open space outside its works' folders
 * (v0.262, wish 10270): pictures shared by many works, fonts, covers and
 * shorts a tool keeps. Taking stock records them, but no work's tiles show
 * them, so they could be neither seen nor brought back from kilna. Here
 * they stand as the tree of their folders, each file marked as a work's
 * tiles mark it, and a file - or everything under a folder that only the
 * cloud holds - comes back on a press.
 */
export function CloudOutsideView() {
  const { t, i18n } = useTranslation()
  const read = useQuery(queries.cloudOutside())
  const outside = read.data
  const transfers = useQuery({ ...queries.cloudTransfers(), enabled: outside?.on === true }).data
  const going = useMemo(() => {
    const found = new Map<string, Transfer>()
    for (const transfer of transfers ?? []) {
      if (transfer.path !== undefined) found.set(placeOf(transfer.path), transfer)
    }
    return found
  }, [transfers])
  const tree = useMemo(() => treeOf(outside?.marks ?? []), [outside])
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set())
  const [asking, setAsking] = useState<Asking | null>(null)

  const bringBack = useAppMutation({
    mutationFn: (marks: Mark[]) =>
      cloudFetch(
        marks.map((mark) => mark.path),
        i18n.language,
      ),
    failure: 'cloud.fetchFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (asked) => {
      setAsking(null)
      say.ok(t('cloudOutside.askedDown', { count: asked.count, size: formatBytes(asked.bytes) }))
    },
  })

  /** What a press brings back: what only the cloud holds and is not on
   *  its way already. */
  const fetchable = (marks: Mark[]) =>
    marks.filter((mark) => mark.standing === 'onlyThere' && !going.has(placeOf(mark.path)))

  const toggle = (path: string) =>
    setOpen((was) => {
      const next = new Set(was)
      if (next.has(path)) next.delete(path)
      else next.add(path)
      return next
    })

  const folderRow = (node: Node, depth: number) => {
    const shown = open.has(node.path)
    const bytes = node.all.reduce((sum, mark) => sum + mark.size, 0)
    const only = node.all.filter((mark) => mark.standing === 'onlyThere').length
    const asked = fetchable(node.all)
    return (
      <li key={`d:${node.path}`}>
        <div className="flex items-center gap-2 py-0.5 pr-3" style={{ paddingLeft: indent(depth) }}>
          <Button
            variant="ghost"
            size="sm"
            aria-expanded={shown}
            className="min-w-0 flex-1 justify-start"
            onClick={() => toggle(node.path)}
          >
            {shown ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />}
            <Folder aria-hidden className="text-dim" />
            <span className="truncate text-text">{node.name}</span>
            <span className="shrink-0 text-xs font-normal text-dim">
              {t('cloudOutside.files', { count: node.all.length, size: formatBytes(bytes) })}
              {only > 0 && <> · {t('cloudOutside.onlyThere', { count: only })}</>}
            </span>
          </Button>
          {asked.length > 0 && (
            <Button
              size="xs"
              variant="ghost"
              disabled={bringBack.isPending}
              aria-label={t('cloudOutside.downloadFolder', {
                count: asked.length,
                folder: node.path,
              })}
              onClick={() => setAsking({ folder: node.path, marks: asked })}
            >
              <CloudDownload aria-hidden />
              {t('cloudOutside.downloadAll', { count: asked.length })}
            </Button>
          )}
        </div>
        {shown && <ul aria-label={node.path}>{rowsOf(node, depth + 1)}</ul>}
      </li>
    )
  }

  const fileRow = (mark: Mark, depth: number) => {
    const transfer = going.get(placeOf(mark.path))
    const name = nameOf(mark)
    return (
      <li
        key={`f:${mark.path}`}
        className="flex min-h-8 items-center gap-2 py-0.5 pr-3"
        // A file sits where a folder's name begins, past its chevron.
        style={{ paddingLeft: `calc(${indent(depth)} + 1.75rem)` }}
      >
        <span className="min-w-0 flex-1 truncate text-sm text-text">{name}</span>
        <span className="shrink-0 font-mono text-xs text-dim">{formatBytes(mark.size)}</span>
        <CloudMark standing={mark.standing} transfer={transfer} />
        {mark.standing === 'onlyThere' && transfer === undefined && (
          <Button
            size="xs"
            variant="ghost"
            disabled={bringBack.isPending}
            aria-label={t('cloudOutside.downloadNamed', { name })}
            onClick={() => bringBack.mutate([mark])}
          >
            <CloudDownload aria-hidden />
            {t('cloud.download')}
          </Button>
        )}
      </li>
    )
  }

  const rowsOf = (node: Node, depth: number) => [
    ...node.folders.map((folder) => folderRow(folder, depth)),
    ...node.files.map((mark) => fileRow(mark, depth)),
  ]

  const askingBytes = asking?.marks.reduce((sum, mark) => sum + mark.size, 0) ?? 0
  return (
    <Frame
      head={
        <>
          <p className="text-sm text-faint">{t('cloudOutside.hint')}</p>
          <Button
            size="sm"
            variant="soft"
            className="ml-auto"
            disabled={read.isFetching}
            onClick={() => void read.refetch()}
          >
            <RefreshCw aria-hidden className={read.isFetching ? 'animate-spin' : undefined} />
            {read.isFetching ? t('cloudOutside.reading') : t('cloudOutside.readAgain')}
          </Button>
        </>
      }
    >
      <Loaded
        query={read}
        fill
        skeleton={<SkeletonList rows={5} />}
        isEmpty={(data) => !data.on || !data.root || data.marks.length === 0}
        emptyState={
          <EmptyState
            title={
              outside?.on === false
                ? t('cloudOutside.noCloud')
                : outside?.root === false
                  ? t('storage.noRoot')
                  : t('cloudOutside.noneTitle')
            }
            body={outside?.on === true && outside.root ? t('cloudOutside.noneBody') : undefined}
            className="flex-1"
          />
        }
      >
        {() => (
          <Pane label={t('nav.cloudOutside')}>
            <ul className="flex flex-col py-1.5" aria-label={t('nav.cloudOutside')}>
              {rowsOf(tree, 0)}
            </ul>
          </Pane>
        )}
      </Loaded>
      <ConfirmAction
        open={asking !== null}
        onOpenChange={(next) => {
          if (!next) setAsking(null)
        }}
        title={t('cloudOutside.downloadTitle', {
          count: asking?.marks.length ?? 0,
          size: formatBytes(askingBytes),
        })}
        description={t('cloudOutside.downloadBody', { folder: asking?.folder ?? '' })}
        actionLabel={t('cloud.download')}
        pending={bringBack.isPending}
        onConfirm={() => {
          if (asking !== null) bringBack.mutate(asking.marks)
        }}
      />
    </Frame>
  )
}

/** How far a row of `depth` stands in: a step per level. */
const indent = (depth: number) => `${0.75 + depth * 1.25}rem`
