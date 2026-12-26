import { useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import {
  BellOff,
  BookOpen,
  CalendarClock,
  ChartNoAxesColumn,
  CircleQuestionMark,
  Clapperboard,
  CloudOff,
  DatabaseBackup,
  Download,
  FilePenLine,
  ListVideo,
  MessagesSquare,
  ScrollText,
  Settings2,
  Shapes,
  Sparkles,
  TriangleAlert,
  Wallet,
  X,
  type LucideIcon,
} from 'lucide-react'
import { quietNotices, seeNotices } from '@/lib/api/notices'
import type { Notice, NoticeSource } from '@/lib/api/types'
import { formatMoment } from '@/lib/format'
import { isProposal, isUnseen, noticeRoute, noticeWords } from '@/lib/notices'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useAssistant } from '@/lib/useAssistant'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { NotificationBell } from '@/components/ui/notification-bell'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { StatusDot } from '@/components/ui/status-dot'
import { QuietMenu } from '@/components/QuietMenu'
import { useDismissProposal } from '@/features/assistant/useDismissProposal'
import { lackingOf } from '@/features/journal/JournalFeed'
import { useOpenSpaceAt } from '@/features/spaces/useOpenSpace'

const ICONS: Record<NoticeSource, LucideIcon> = {
  comments: MessagesSquare,
  questions: CircleQuestionMark,
  proposals: Sparkles,
  canon: BookOpen,
  drafts: FilePenLine,
  cloud: CloudOff,
  releases: CalendarClock,
  budget: Wallet,
  history: TriangleAlert,
  copies: DatabaseBackup,
  packs: Shapes,
  updates: Download,
  methods: ScrollText,
  builds: Clapperboard,
  playlists: ListVideo,
  numbers: ChartNoAxesColumn,
}

/** What a line is asks for its colour: an answer, a look, or nothing. */
const GROUND: Record<Notice['group'], string> = {
  waiting: 'bg-accent-soft text-accent',
  failed: 'bg-warn-soft text-warn',
  news: 'bg-info-soft text-info',
}

type Filter = 'all' | Notice['group']

/**
 * The bell in the title bar: everything that asks to be looked at, in one
 * shape, from every space of the machine (v1.11, ADR 0168).
 *
 * A line leads to where the thing is dealt with. Seen, it stays while the
 * thing stands - a comment is not answered by having been noticed - and only
 * stops lighting the bell. Ordinary edits are not here: they are the
 * history's, one press away in the foot.
 */
export function Bell() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const assistant = useAssistant()
  const enter = useOpenSpaceAt()
  const [open, setOpen] = useState(false)
  const [scope, setScope] = useState<'here' | 'all'>('all')
  const [filter, setFilter] = useState<Filter>('all')

  // Kept current by the backend's event and by every write of this window.
  const notices = useQuery(queries.notices()).data ?? []
  const elsewhere = notices.some((notice) => !notice.here)
  const scoped = notices.filter((notice) => scope === 'all' || !elsewhere || notice.here)
  const groups = (['waiting', 'failed', 'news'] as const)
    .map((group) => ({ group, count: scoped.filter((one) => one.group === group).length }))
    // A group that ran empty under the filter stays, so it can be left.
    .filter(({ group, count }) => count > 0 || filter === group)
  const shown = scoped.filter((notice) => filter === 'all' || notice.group === filter)

  const see = useAppMutation({
    mutationFn: (seen: readonly Notice[]) => seeNotices(seen.map(({ id, at }) => ({ id, at }))),
    failure: 'toast.loadFailed',
  })
  const dismiss = useDismissProposal([keys.pendingProposals, keys.transcripts])
  const quieted = { refresh: [keys.quietedNotices], failure: 'notices.quietFailed' }
  const unmute = useAppMutation({
    mutationFn: (source: NoticeSource) => quietNotices(source, false),
    ...quieted,
  })
  const mute = useAppMutation({
    mutationFn: (source: NoticeSource) => quietNotices(source, true),
    ...quieted,
    onSuccess: (_, source) =>
      say.undoable(
        t('notices.quieted', { source: t(`notices.source.${source}`) }),
        t('notices.hearAgain'),
        () => unmute.mutate(source),
      ),
  })

  const goTo = (notice: Notice) => {
    setOpen(false)
    if (isUnseen(notice)) see.mutate([notice])
    const route = noticeRoute(notice)
    const chat = notice.chat_id
    const openChat = () => {
      if (route === null && chat !== undefined) assistant.open(chat)
    }
    // The queue answers a proposal of any space, so the window stays in its own.
    if (notice.here || isProposal(notice)) {
      if (route !== null) void navigate(route)
      openChat()
    } else {
      // The promise, not a callback of `mutate`: the bell is drawn anew in the
      // space it opens, and its callback would go with it.
      enter
        .mutateAsync({ id: notice.space_id, route: route ?? '/dashboard' })
        .then(openChat, () => {})
    }
  }

  return (
    <NotificationBell
      count={notices.filter(isUnseen).length}
      label={t('notices.title')}
      title={t('notices.title')}
      // The panel is a place of its own over whatever screen is open, as a
      // dialog is, so its heading is the second level - after the screen's
      // own outline it would otherwise skip one wherever the screen has no
      // heading of the second level.
      level={2}
      open={open}
      onOpenChange={setOpen}
      // What is listed, and nothing the filter hides.
      markAllLabel={shown.some(isUnseen) ? t('notices.seeAll') : undefined}
      onMarkAll={() => see.mutate(shown.filter(isUnseen))}
      busy={see.isPending}
      seeAllLabel={t('notices.history')}
      onSeeAll={() => void navigate('/journal')}
      emptyLabel={t('notices.nothing')}
    >
      {notices.length > 0 && (
        <div className="sticky top-0 z-10 -mx-3 flex flex-wrap items-center gap-1.5 border-b border-line bg-raise px-3 py-2">
          {elsewhere && (
            <SegmentedControl
              aria-label={t('notices.from')}
              value={scope}
              onValueChange={(value) => setScope(value as 'here' | 'all')}
            >
              <Segment value="here">{t('notices.here')}</Segment>
              <Segment value="all">{t('notices.everywhere')}</Segment>
            </SegmentedControl>
          )}
          <ChipGroup
            aria-label={t('notices.which')}
            value={[filter]}
            onValueChange={(value) => setFilter((value[0] as Filter | undefined) ?? 'all')}
          >
            <Chip value="all" count={scoped.length}>
              {t('notices.group.all')}
            </Chip>
            {groups.map(({ group, count }) => (
              <Chip key={group} value={group} count={count}>
                {t(`notices.group.${group}`)}
              </Chip>
            ))}
          </ChipGroup>
          <Button
            variant="icon"
            size="icon-xs"
            className="ml-auto"
            title={t('notices.settings')}
            aria-label={t('notices.settings')}
            onClick={() => {
              setOpen(false)
              void navigate('/settings/reminders')
            }}
          >
            <Settings2 aria-hidden />
          </Button>
        </div>
      )}
      {notices.length > 0 &&
        (shown.length === 0 ? (
          <p className="py-3 text-sm text-dim">{t('notices.nothing')}</p>
        ) : (
          <ul>
            {shown.map((notice) => (
              <NoticeLine
                key={notice.id}
                notice={notice}
                onOpen={() => goTo(notice)}
                onMute={() => mute.mutate(notice.source)}
                onDismiss={
                  // Refusing needs nothing read that the line does not say;
                  // accepting is done while looking at what is proposed.
                  isProposal(notice)
                    ? () => dismiss.mutate({ message: notice.message_id!, space: notice.space_id })
                    : undefined
                }
              />
            ))}
          </ul>
        ))}
    </NotificationBell>
  )
}

function NoticeLine({
  notice,
  onOpen,
  onMute,
  onDismiss,
}: {
  notice: Notice
  onOpen: () => void
  onMute: () => void
  onDismiss: (() => void) | undefined
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const Icon = ICONS[notice.source]
  const unseen = isUnseen(notice)
  const { title, detail } = noticeWords(notice, t, config)
  // A warning of the open space knows which need it is about: it is silenced
  // need by need, for the kind of work (v0.268), rather than whole.
  const lacking = notice.here && notice.entry !== undefined ? lackingOf(notice.entry) : null
  return (
    <li className="flex items-start gap-2.5 border-b border-line py-2 last:border-b-0">
      <span
        aria-hidden
        className={cn(
          'mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-md',
          GROUND[notice.group],
        )}
      >
        <Icon className="size-4" />
      </span>
      <Button
        variant="ghost"
        className="h-auto min-w-0 flex-1 flex-col items-start gap-0 rounded-md border-transparent px-1 py-0 text-left font-normal whitespace-normal"
        onClick={onOpen}
      >
        <span className={cn('text-sm', unseen ? 'font-semibold text-text' : 'text-dim')}>
          {title}
        </span>
        {detail !== null && <span className="text-xs text-dim">{detail}</span>}
        <span className="text-xs text-faint">
          {!notice.here && `${notice.space} · `}
          <time dateTime={notice.at}>{formatMoment(notice.at)}</time>
          {unseen &&
            notice.fresh < notice.count &&
            ` · ${t('notices.fresh', { count: notice.fresh })}`}
        </span>
      </Button>
      {unseen && <StatusDot status="info" label={t('notices.unseen')} className="mt-2" />}
      <span className="flex shrink-0">
        {onDismiss !== undefined && (
          <Button
            variant="icon"
            size="icon-xs"
            title={t('assistant.dismiss')}
            aria-label={t('assistant.dismiss')}
            onClick={onDismiss}
          >
            <X aria-hidden />
          </Button>
        )}
        {lacking !== null ? (
          <QuietMenu {...lacking} />
        ) : (
          <Button
            variant="icon"
            size="icon-xs"
            title={t('notices.mute')}
            aria-label={t('notices.mute')}
            onClick={onMute}
          >
            <BellOff aria-hidden />
          </Button>
        )}
      </span>
    </li>
  )
}
