import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import { Link } from 'react-router'
import { save } from '@tauri-apps/plugin-dialog'
import {
  ArrowLeft,
  AudioLines,
  ChevronDown,
  Copy,
  FileDown,
  ImageDown,
  Link2,
  Package,
  Pencil,
  Star,
  Trash2,
} from 'lucide-react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import type { FolderMove, MetaField, ProfileConfig, Work } from '@/lib/api/types'
import { exportParcel, parcelFileName, workMarkdown, writeTextFile } from '@/lib/api/data'
import { moveWorkFolders, workFolderMoves } from '@/lib/api/folders'
import { updateWork } from '@/lib/api/works'
import { useBlindJudging } from '@/lib/blindJudging'
import { useCardView } from '@/features/work/cardView'
import { coverStyle } from '@/lib/cover'
import { fieldText } from '@/lib/fieldValue'
import { formatDay, formatTotal } from '@/lib/format'
import { useCovers } from '@/lib/useCovers'
import { useWayBack } from '@/shell/useWayBack'
import { Neighbours } from '@/features/work/Neighbours'
import { cn } from '@/lib/utils'
import { nameOf } from '@/lib/media'
import { COVER_DROP, useCarry } from '@/features/work/coverCarry'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { announceEdited } from '@/lib/edited'
import { wordOf } from '@/lib/overview'
import { KindTile } from '@/components/KindTile'
import { workLink } from '@/lib/wikilink'
import { say } from '@/lib/toast'
import {
  fieldsFor,
  hasDoors,
  labelOf,
  say as sayLabel,
  useProfile,
  vocabularyOf,
} from '@/lib/useProfile'
import { useStar } from '@/lib/useStar'
import { onCopyFailure } from '@/lib/copyFailure'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Dialog } from '@/components/AppDialog'
import { Copyable } from '@/components/ui/copyable'
import { CopyButton } from '@/components/ui/copy-button'
import { Input } from '@/components/ui/input'
import { RowMenu } from '@/components/RowMenu'
import { useArmReceiver } from '@/features/receiver/useArmReceiver'
import { WorkRepeatMark } from '@/components/RepeatMark'
import { StagePicker } from '@/components/StagePicker'
import { VibePicker } from '@/components/VibePicker'
import { CollectionPicker } from '@/features/collections/CollectionPicker'
import { KindPicker, StatusPicker } from '@/features/work/StandingPickers'
import { FamilyStrip } from '@/features/work/FamilyStrip'
import { QuotaMark } from '@/features/work/QuotaMark'
import { useListening } from '@/features/listen/useListening'
import { WorkPlayer } from '@/features/work/player'
import { TabBar } from '@/features/work/TabBar'
import type { Tab, TabCount } from '@/features/work/tabs'
import { TagBar } from '@/features/work/TagBar'
import { useMakePublication } from '@/features/work/useMakePublication'

interface Props {
  work: Work
  /** The tabs this work draws, and the numbers beside them; the card knows both. */
  tabs: readonly Tab[]
  counts: Partial<Record<Tab, TabCount>>
  /** Deleting the work, from the header's menu. */
  onDelete: () => void
  /**
   * The open tab is scrolled down its content (v0.196): the cover, the chips
   * and the fields fold away, and the name, the actions and the tabs stand.
   */
  folded?: boolean
  /** Open a folded header by hand: a tab of text opens with it folded. */
  onUnfold?: () => void
}

/** The band's cover is drawn the window wide and forty pixels tall: the
 *  largest small copy there is, not the original (v0.259, ADR 0154). */
const COVER_BAND = 768

/**
 * The top of a work's card: what this is, at a glance, and the way between
 * its tabs.
 *
 * It stands still (the owner's call, 20.09). Until v0.75.2 the cover scrolled
 * away and the rest stuck to the top of a card that scrolled as one page;
 * now nothing here moves, and the open tab under it takes the rest of the
 * window and scrolls inside itself. The cover is a band rather than a banner
 * for the same reason: every pixel it takes, it takes from every tab.
 *
 * The cover is a gradient derived from the work's id (see `lib/cover`) until
 * real covers arrive; it is what makes one card distinguishable from another
 * before a single word is read.
 */
/**
 * The way back, named by where it leads (v0.194): the calendar for a work
 * opened from the calendar, another work's title for one opened from it,
 * the catalogue for one opened by a search or from outside. It walks back
 * through the history, so the place is found as it was left.
 */
function BackLink() {
  const { t } = useTranslation()
  const back = useWayBack()
  return (
    <Link
      to={back.to}
      onClick={back.onClick}
      aria-label={back.label === '' ? undefined : t('nav.backTo', { place: back.label })}
      className="absolute top-1.75 left-3 inline-flex max-w-[calc(100%-1.5rem)] items-center gap-1.5 rounded-md bg-black/35 px-2.5 py-0.75 text-sm text-white/90 no-underline backdrop-blur-sm transition-colors hover:bg-black/50 hover:text-white/100"
    >
      <ArrowLeft aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate">{back.label}</span>
    </Link>
  )
}

export function CardHeader({ work, tabs, counts, onDelete, folded = false, onUnfold }: Props) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const cover = useCovers(COVER_BAND).get(work.id)
  // Folding is a height, so it can be eased; not under reduced motion.
  const easing =
    'transition-[height,grid-template-rows] duration-160 ease-out motion-reduce:transition-none'

  return (
    <header className="shrink-0 overflow-hidden ring-in rounded-t-xl border border-b-0 border-line bg-raise">
      {/* The cover: what tells one card from another at a glance, before a
          word is read. The way back sits on it because that is the one place
          on the card that carries nothing else. A picture of the work carried
          from the Files tab is let go on it to become the cover (v0.189).
          A band of 40 px (v0.204): at 56 the header ended a quarter of the
          way down a window of 800, with three labels nearer a third, and the
          Overview it heads began below it. The way back is what sets its
          height now. */}
      <div
        data-folded={folded ? '' : undefined}
        inert={folded}
        className={cn('relative overflow-hidden', folded ? 'h-0' : 'h-10', easing)}
        style={coverStyle(work.id, cover)}
        {...{ [COVER_DROP]: work.id }}
      >
        <CoverDropMark workId={work.id} />
        <BackLink />
      </div>

      {/* The name on a line of its own, and under it one row of chips: what
          the work is and where it stands, then what its author says about it
          this week and for good - the mockup's order. The kind and the
          verdict sat on the name's line until v0.80, where they read as part
          of the title. */}
      <div className="px-4 pt-2.25">
        <div className="flex flex-wrap items-center gap-x-2.25 gap-y-1.5">
          <KindTile config={config} kind={work.kind} className="size-6" />
          <Title work={work} />

          {/* Pushed to the end of the row: the actions are what you reach
              for, not what tells you whose card this is. The way to the
              next work of the list stands before them (v0.196). */}
          <span className="ml-auto flex items-center gap-2">
            {/* What folded away is one press from coming back (v0.199): a
                tab of text opens with the header folded. */}
            {folded && onUnfold !== undefined && (
              <Button
                variant="icon"
                size="icon-sm"
                title={t('card.showDetails')}
                aria-label={t('card.showDetails')}
                onClick={onUnfold}
              >
                <ChevronDown aria-hidden />
              </Button>
            )}
            <Neighbours workId={work.id} />
            <HeaderActions work={work} onDelete={onDelete} />
          </span>
        </div>

        {/* What folds while the tab is read down: the chips and the fields.
            The player stays - a song playing is stopped from here. */}
        <div className={cn('grid', folded ? 'grid-rows-[0fr]' : 'grid-rows-[1fr]', easing)}>
          <div inert={folded} className="min-h-0 overflow-hidden ring-in">
            <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
              <Standing work={work} />
              <TagBar work={work} />
            </div>

            <MetaStrip work={work} />
          </div>
        </div>
        <WorkPlayer work={work} />
      </div>

      <div className="flex min-w-0">
        <TabBar workId={work.id} tabs={tabs} counts={counts} />
        <FamilyStrip work={work} />
      </div>
    </header>
  )
}

/**
 * What the cover says while a picture of the work is carried over the card:
 * that it can be let go here, and - with the pointer on it - that letting go
 * makes it the cover. Nothing at any other time.
 */
function CoverDropMark({ workId }: { workId: string }) {
  const { t } = useTranslation()
  const { carried, over } = useCarry()
  // A file that cannot be the cover - a sound, the cover itself - is carried
  // past the cover without it lighting (v0.202).
  if (carried?.workId !== workId || carried.wear === undefined) return null
  return (
    <span
      aria-hidden
      className={cn(
        'pointer-events-none absolute inset-1 flex items-center justify-center rounded-md border-2 border-dashed px-2 text-center text-sm font-semibold text-text transition-colors',
        over ? 'border-accent bg-bg/85' : 'border-accent/70 bg-bg/55',
      )}
    >
      {over ? t('files.carry.letGo') : t('files.carry.here')}
    </span>
  )
}

/**
 * What the work is and where it stands: its kind, its status, the verdict of
 * its last score, and the collection it belongs to. The verdict is a chip
 * that says rather than does - it is changed on the Score tab. The kind, the
 * status and the collection are decided here as much as anywhere, so their
 * chips are pickers (the collection's since v0.92, the other two since
 * v0.166, when the fields widget stopped repeating them).
 */
function Standing({ work }: { work: Work }) {
  const { t, i18n } = useTranslation()
  const profile = useProfile()
  const { hiding } = useBlindJudging()
  const vocabulary = vocabularyOf(profile.config, work.kind)
  const doorless = !hasDoors(profile.config, work.kind)

  // The tier and total belong here rather than only on the Score tab: they are
  // the verdict, and the verdict is what someone opens a card to check.
  const score = useQuery(queries.latestScore(work.id))
  // A song's status is its publications' fact (ADR 0047), so the chip says
  // which one: asked only of a work that goes out through what is made from it.
  const publications = useQuery({ ...queries.publications(work.id), enabled: doorless })
  // And a publication says what it goes out for: the song is one click away
  // from its clip, its audio, its short - the way back the mockup draws.
  const links = useQuery({ ...queries.links(work.id), enabled: !doorless })
  const donor = links.data?.sources[0]

  const latest = score.data ?? null
  const status = vocabulary.statuses.find((s) => s.key === work.status)
  const said = status === undefined ? work.status : sayLabel(status.label)

  // The basis beside the word only when the word is that fact - "Released ·
  // as audio Jul 22". A status someone set by hand, "shelved", stands on no
  // publication even while one is out, and saying one beside it would read
  // as the reason for it.
  const basis = publications.data?.basis ?? null
  const standsOn =
    basis !== null && status?.derive === (basis.released ? 'released' : 'scheduled') ? basis : null

  return (
    <>
      <KindPicker work={work} />
      {choicesOf(profile.config, work).map(({ field, option }) => (
        <Chip key={field.key}>
          {t('work.choice', { field: sayLabel(field.label), value: option })}
        </Chip>
      ))}
      <StatusPicker
        work={work}
        title={
          standsOn === null
            ? undefined
            : t(standsOn.released ? 'publications.outAs' : 'publications.bookedAs', {
                title: standsOn.title,
                day: formatDay(standsOn.day),
              })
        }
      >
        {standsOn === null
          ? said
          : t('work.standsOn', {
              status: said,
              kind: wordOf(labelOf(profile.config.work_kinds, standsOn.kind), i18n.language),
              day: formatDay(standsOn.day),
            })}
      </StatusPicker>

      {/* The guard's mark beside where the work stands (ADR 0054): a song
          its own, a publication its song's - a clip repeats what its song
          says. The findings themselves are on the overview. */}
      <WorkRepeatMark workId={work.id} look="badge" />
      {/* And the space's rules it breaks, the same way (v0.179). */}
      <QuotaMark work={work} />

      {donor !== undefined && (
        <Link
          to={`/works/${donor.source_id}`}
          className="truncate text-xs text-dim hover:text-text hover:underline"
        >
          {t('work.madeFrom', { title: donor.source_title })}
        </Link>
      )}

      {/* Held back while this card is judged blind: it is the verdict the
          mode exists to hide, one line above the scales. */}
      {latest !== null && !hiding && (
        <Chip variant="accent">
          {latest.tier !== null && `${labelOf(vocabulary.tiers, latest.tier)} · `}
          <span className="font-mono tabular-nums">{formatTotal(latest.total)}</span>
        </Chip>
      )}

      <CollectionPicker work={work} />
    </>
  )
}

/**
 * The choice fields of the work's kind that hold an answer - the variant of
 * an audio release: what kind of thing this one is, said beside the kind,
 * by the answer's label rather than its key.
 */
function choicesOf(config: ProfileConfig, work: Work): { field: MetaField; option: string }[] {
  return fieldsFor(config, work.kind)
    .filter((field) => field.type === 'choice')
    .flatMap((field) => {
      const option = fieldText(field, work.meta[field.key])
      return option === null ? [] : [{ field, option }]
    })
}

/**
 * The name, and the three things done to it: rename in place, copy it, copy
 * the id — with the star beside them.
 *
 * Renaming turns the heading into a box of the same height, so the header
 * does not move under the cursor: Enter saves, Escape cancels, and
 * leaving the box saves what was typed — the same bargain as every field on
 * the Scenes tab. The dialog it replaces was one click and one dialog more
 * than a name deserves. The id is copied by clicking it: it is here to be
 * pasted into a script or told to an agent, not read.
 */
function Title({ work }: { work: Work }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const [draft, setDraft] = useState<string | null>(null)
  const star = useStar(work.id)
  const starred = work.bookmarked_at !== null

  // The folders the rename left under the old title, while the offer to
  // move them stands - with the title they are named by.
  const [moving, setMoving] = useState<{ before: string; moves: FolderMove[] } | null>(null)

  const rename = useAppMutation({
    mutationFn: (next: string) => updateWork(work.id, { title: next }),
    failure: 'toast.workSaveFailed',
    onSuccess: (updated) => {
      client.setQueryData(keys.work(work.id), updated)
      announceEdited({
        client,
        message: t('toast.workRenamed'),
        refresh: [...refresh.words, keys.journal],
      })
    },
  })

  // A folder named by the title (a kind's template that reads {title}, or a
  // made work's that reads {origin.title}) would stay under the old one:
  // offered to move with it (v0.172). Asked rather than done - the folder is
  // the person's, on their disk, and kilna's undo does not reach it. So the
  // look follows the title however it changed - renamed here, an undo of a
  // rename, a plugin's - and an undone rename offers the folder back
  // (v0.218); before, the folder stayed under the name taken back. A look
  // that fails offers nothing: the title stands.
  const seen = useRef({ id: work.id, title: work.title })
  useEffect(() => {
    const before = seen.current
    seen.current = { id: work.id, title: work.title }
    if (before.id !== work.id || before.title === work.title) return
    let current = true
    workFolderMoves(work.id, before.title)
      .then((moves) => {
        // An offer for a title since changed again is no offer: it would
        // move the folder to a name the work no longer has.
        if (current) setMoving(moves.length > 0 ? { before: before.title, moves } : null)
      })
      .catch(() => undefined)
    return () => {
      current = false
    }
  }, [work.id, work.title])

  const move = useAppMutation({
    mutationFn: (before: string) => moveWorkFolders(work.id, before),
    failure: 'folder.moveFailed',
    refresh: [keys.folders],
    onSuccess: (moved) => {
      setMoving(null)
      const files = moved.filter((one) => one.file).length
      const folders = moved.length - files
      say.ok(
        [
          folders > 0 ? t('folder.moved', { count: folders }) : '',
          files > 0 ? t('folder.renamedFiles', { count: files }) : '',
        ]
          .filter((said) => said !== '')
          .join(' '),
      )
    },
  })

  const commit = () => {
    const next = (draft ?? '').trim()
    setDraft(null)
    // An empty box or an unchanged name is a cancel, not an error: nothing was
    // asked for, so nothing is said about it.
    if (next === '' || next === work.title) return
    rename.mutate(next)
  }

  // The tick only after the clipboard confirms — the rule from v0.28: telling
  // someone a copy succeeded when it did not is worse than saying nothing.
  // Both copies below draw and announce their own tick; only a refusal is
  // raised here, as a toast, with what to do about it.
  const refused = onCopyFailure(t)

  // `group`: the title's copy button shows while the name's row is pointed at.
  return (
    <span className="group inline-flex min-w-0 items-center gap-1">
      {draft === null ? (
        <h1 className="truncate text-xl font-[650] tracking-tight">{work.title}</h1>
      ) : (
        <Input
          autoFocus
          value={draft}
          aria-label={t('work.title')}
          title={t('work.renameHint')}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={commit}
          onKeyDown={(event) => {
            if (event.key === 'Enter') commit()
            if (event.key === 'Escape') setDraft(null)
          }}
          className="w-80 max-w-full text-lg font-[650] tracking-tight"
        />
      )}
      {draft === null && (
        <>
          <Button
            variant="icon"
            size="icon-sm"
            title={t('work.rename')}
            aria-label={t('work.rename')}
            onClick={() => setDraft(work.title)}
          >
            <Pencil aria-hidden />
          </Button>
          <CopyButton
            value={work.title}
            label={t('work.copyTitle')}
            copiedLabel={t('work.copied')}
            title={t('work.copyTitle')}
            onCopy={refused}
          />
          <Copyable
            value={work.id}
            label={t('work.copyId')}
            copiedLabel={t('work.copied')}
            title={t('work.copyIdHint')}
            onCopy={refused}
          >
            {work.id.slice(0, 8)}
          </Copyable>
          <Button
            variant="icon"
            size="icon-sm"
            aria-pressed={starred}
            title={t(starred ? 'work.unstar' : 'work.star')}
            aria-label={t(starred ? 'work.unstar' : 'work.star')}
            disabled={star.isPending}
            onClick={() => star.mutate(!starred)}
            className={starred ? 'text-warn hover:text-warn' : undefined}
          >
            <Star aria-hidden className={starred ? 'fill-current' : undefined} />
          </Button>

          {/* Beside the star, because the two are the same kind of thing: what
              the author says about the work by hand, as against everything
              else on this header, which is derived from what happened. */}
          <StagePicker workId={work.id} percent={work.stage} />
          {/* What it feels like, beside how far along it is (FR-02): the
              third thing the author says of the work by hand. */}
          <WorkVibe work={work} />
        </>
      )}

      {/* The folders the old title named, and where the new one puts them. */}
      <Dialog
        open={moving !== null}
        onOpenChange={(open) => {
          if (!open) setMoving(null)
        }}
        title={followTitle(t, moving?.moves ?? [])}
        description={followBody(t, moving?.moves ?? [])}
        footer={
          <Button
            variant="primary"
            disabled={move.isPending}
            onClick={() => {
              if (moving !== null) move.mutate(moving.before)
            }}
          >
            {(moving?.moves ?? []).every((one) => one.file)
              ? t('folder.renameConfirm')
              : t('folder.moveConfirm')}
          </Button>
        }
      >
        <ul aria-label={t('folder.moveList')} className="flex flex-col gap-3 text-sm">
          {followGroups(moving?.moves ?? []).map((group) => (
            <li key={group.key} className="flex min-w-0 flex-col gap-0.5">
              <span className="font-semibold">{group.title}</span>
              {group.folder === null ? (
                group.moves.map((one) => (
                  <span key={one.from} className="flex min-w-0 flex-col gap-0.5">
                    <span className="selectable font-mono text-xs break-all text-dim">
                      {one.from}
                    </span>
                    <span className="selectable font-mono text-xs break-all">→ {one.to}</span>
                  </span>
                ))
              ) : (
                <>
                  <span className="selectable font-mono text-xs break-all text-dim">
                    {group.folder}
                  </span>
                  {group.moves.map((one) => (
                    <span key={one.from} className="selectable font-mono text-xs break-all">
                      {nameOf(one.from)} → {nameOf(one.to)}
                    </span>
                  ))}
                </>
              )}
            </li>
          ))}
        </ul>
      </Dialog>
    </span>
  )
}

type FollowGroup = {
  key: string
  title: string
  /** The folder a group's files are renamed in - said once, so each line
   *  is only the name before and after. Null for folders that move: their
   *  whole path changes. */
  folder: string | null
  moves: FolderMove[]
}

/** The moves after a rename, as the dialog lists them: a folder that moves
 *  stands on its own, and the files of one work renamed in one folder stand
 *  together under that folder. */
function followGroups(moves: readonly FolderMove[]): FollowGroup[] {
  const groups: FollowGroup[] = []
  for (const one of moves) {
    const folder = one.file ? parentOf(one.from) : null
    const key = folder === null ? one.from : `${one.title}\n${folder}`
    const same = folder === null ? undefined : groups.find((group) => group.key === key)
    if (same !== undefined) same.moves.push(one)
    else groups.push({ key, title: one.title, folder, moves: [one] })
  }
  return groups
}

/** The folder a path lies in, as the path writes it. */
function parentOf(path: string): string {
  return path.slice(0, path.length - nameOf(path).length).replace(/[\\/]+$/, '')
}

/** What the question after a rename asks: to move folders, to rename the
 *  files of a shared folder (v0.191), or both. */
function followTitle(t: TFunction, moves: readonly FolderMove[]): string {
  const files = moves.filter((one) => one.file).length
  if (files === 0) return t('folder.moveTitle', { count: moves.length })
  if (files === moves.length) return t('folder.renameFilesTitle', { count: files })
  return t('folder.moveAndRenameTitle')
}

function followBody(t: TFunction, moves: readonly FolderMove[]): string {
  const files = moves.filter((one) => one.file).length
  if (files === 0) return t('folder.moveBody')
  if (files === moves.length) return t('folder.renameFilesBody')
  return `${t('folder.moveBody')} ${t('folder.renameFilesBody')}`
}

/**
 * What you can do to the work from its header, beyond the name's own row:
 * copy a link to the card, make another kind of work from this one, delete it.
 *
 * Delete lived in a footer under the open tab, which was the bottom of a card
 * that scrolled as one page. The card no longer scrolls, and a button at the
 * foot of whichever tab is open is a button that is somewhere else on every
 * tab. The deletion is undoable from its toast, as it always was.
 */
function HeaderActions({ work, onDelete }: { work: Work; onDelete: () => void }) {
  const { t } = useTranslation()

  // A work of another kind made from this one — a clip from a song. One entry
  // per kind that can be made, so the menu says what can be made rather than
  // opening a dialog to ask; the same gesture as the overview's Make menu.
  const make = useMakePublication(work)
  // The armed receiver (v0.156): the next file the generator saves in
  // Downloads is this work's track, or its cover.
  const arm = useArmReceiver()
  const listening = useListening()

  // The space the link names, and the scheme it is written in (v0.203).
  const current = useQuery(queries.currentSpace())

  // The tick only after the clipboard confirms — the rule from v0.28: telling
  // someone a copy succeeded when it did not is worse than saying nothing.
  const copy = (value: string) => {
    navigator.clipboard.writeText(value).then(
      () => say.ok(t('work.copied')),
      (cause: unknown) => say.failedTo(t('work.copyFailed'), cause),
    )
  }

  // The work going out by itself (v0.113): its page - the one the export
  // writes, which kilna reads back - to a file or the clipboard, and the
  // whole of it with its files in one `.kilna.zip` for another space.
  const saveMarkdown = async () => {
    try {
      const page = await workMarkdown(work.id)
      const path = await save({
        defaultPath: page.fileName,
        filters: [{ name: 'Markdown', extensions: ['md'] }],
      })
      if (path === null) return
      await writeTextFile(path, page.markdown)
      say.ok(t('work.markdownSaved', { path }))
    } catch (cause) {
      say.failedTo(t('work.markdownFailed'), cause)
    }
  }
  const copyMarkdown = async () => {
    try {
      const page = await workMarkdown(work.id)
      await navigator.clipboard.writeText(page.markdown)
      say.ok(t('work.markdownCopied'))
    } catch (cause) {
      say.failedTo(t('work.copyFailed'), cause)
    }
  }
  const pack = async () => {
    try {
      const path = await save({
        defaultPath: await parcelFileName(work.id),
        filters: [{ name: 'kilna', extensions: ['zip'] }],
      })
      if (path === null) return
      const packed = await exportParcel(work.id, path)
      say.ok(t('work.packed', { files: packed.files, path: packed.path }))
      // Said apart, and only when it happened: a parcel short of a file is
      // how someone finds out the file is gone.
      if (packed.missing > 0) say.warn(t('work.packedMissing', { count: packed.missing }))
    } catch (cause) {
      say.failedTo(t('work.packFailed'), cause)
    }
  }

  return (
    <RowMenu
      label={work.title}
      actions={[
        {
          key: 'link',
          icon: Link2,
          label: t('work.copyLink'),
          // The address of the card: routing is real (ADR 0006), so this is
          // a link that opens the work rather than a note of where it lives -
          // from a note, a message or a browser, as it names the space
          // (v0.203). Until the space is read, the in-app form a body follows.
          onSelect: () =>
            copy(
              current.data === undefined
                ? `kilna://work/${work.id}`
                : workLink(current.data.link_scheme, current.data.space.name, work.id),
            ),
        },
        {
          key: 'markdown',
          icon: FileDown,
          label: t('work.saveMarkdown'),
          onSelect: () => void saveMarkdown(),
        },
        {
          key: 'markdownCopy',
          icon: Copy,
          label: t('work.copyMarkdown'),
          onSelect: () => void copyMarkdown(),
        },
        { key: 'pack', icon: Package, label: t('work.pack'), onSelect: () => void pack() },
        ...listening.actions({ workId: work.id, title: work.title }),
        {
          key: 'waitAudio',
          icon: AudioLines,
          label: t('receiver.waitAudio'),
          onSelect: () => arm.mutate({ workId: work.id, role: 'final_audio' }),
        },
        {
          key: 'waitCover',
          icon: ImageDown,
          label: t('receiver.waitCover'),
          onSelect: () => arm.mutate({ workId: work.id, role: 'final_cover' }),
        },
        ...make.kinds.map((kind) => ({
          key: `derive:${kind.key}`,
          icon: kind.icon,
          label: kind.label,
          onSelect: () => make.make(kind.key),
        })),
        {
          key: 'delete',
          icon: Trash2,
          label: t('work.delete'),
          onSelect: onDelete,
          tone: 'danger',
        },
      ]}
    />
  )
}

function MetaStrip({ work }: { work: Work }) {
  const profile = useProfile()
  const { view } = useCardView()

  // Off unless this machine asked for it. Switched rather than deleted: the
  // strip is the fastest way to compare a tempo against a mood for whoever
  // works that way, and the fields themselves are untouched either way.
  if (!view.metaStrip) return null

  // The fields of this work's kind: the variant of an audio release is no
  // field of a song's, even when an old value is still in its meta. A choice
  // reads as its answer's label, not the key it is stored by (`fieldText`).
  const filled = fieldsFor(profile.config, work.kind)
    // A paragraph belongs on the Overview tab, not here. The strip is the
    // reference line you glance at — a premise printed in full took half the
    // screen above the tabs and pushed the work out of sight, which is the
    // opposite of what a header carrying the title is for.
    .filter((field) => field.type !== 'multiline' && field.type !== 'list' && field.type !== 'arc')
    .flatMap((field) => {
      const text = fieldText(field, work.meta[field.key])
      return text === null ? [] : [{ field, text }]
    })
  if (filled.length === 0) return null

  return (
    <div className="mt-2 flex flex-wrap gap-x-5.5 gap-y-1.5">
      {filled.map(({ field, text }) => {
        return (
          // Each field is capped in width and truncated. A craft writes what it
          // likes into these — a mood can be a sentence, a vocal note a whole
          // line — and seven of them at full length grew the header to 387px,
          // pushing the work itself off screen. The full value is a hover away
          // and edited on the Overview tab.
          <span key={field.key} className="min-w-0 max-w-56" title={text}>
            <label className="block caption">{sayLabel(field.label)}</label>
            <b className="block truncate font-mono text-sm font-medium">{text}</b>
          </span>
        )
      })}
    </div>
  )
}

/**
 * The work's vibe in its header. What a work with none of its own shows -
 * the one of what it was made from - is asked for this work alone (v0.169):
 * until then it was read off the catalogue's row, and a card opened before
 * the catalogue answered drew no mark it takes from its song.
 */
function WorkVibe({ work }: { work: Work }) {
  const shown = useQuery(queries.shownVibe(work.id)).data
  return <VibePicker workId={work.id} own={work.vibe} shown={shown} />
}
