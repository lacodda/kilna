import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import type { ScoredWork } from '@/lib/api/types'
import { standingOf } from '@/lib/comments'
import { queries } from '@/lib/query/queries'
import { Loaded } from '@/components/Loaded'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { Widget } from '@/features/dashboard/Widget'

/** How many stand before the rest are a count. */
const SHOWN = 5

/** The comments nobody has answered yet (v1.19), newest first, each a way to
 *  itself in the inbox. One with an answer drafted is not among them. */
export function CommentsWidget({ works }: { works: readonly ScoredWork[] }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const open = useQuery(queries.commentsMatching({ state: 'open' }))
  return (
    <Widget
      title={t('dashboard.comments')}
      scroll={t('dashboard.comments')}
      aside={
        <Button variant="link" className="text-xs" onClick={() => void navigate('/comments')}>
          {t('dashboard.commentsAll')}
        </Button>
      }
    >
      <Loaded query={open} plain skeleton={<Skeleton className="h-4 w-full" />}>
        {(comments) => {
          const waiting = comments.filter((comment) => standingOf(comment) === 'waiting')
          if (waiting.length === 0) {
            return <p className="text-sm text-faint">{t('dashboard.commentsNone')}</p>
          }
          return (
            <>
              <ul className="flex flex-col">
                {waiting.slice(0, SHOWN).map((comment) => {
                  const about = works.find((work) => work.work_id === comment.work_id)?.title
                  return (
                    <li
                      key={comment.id}
                      className="flex min-w-0 items-baseline gap-2 border-b border-line py-1.5 text-sm first:pt-0 last:border-b-0"
                    >
                      <Button
                        variant="link"
                        title={comment.body}
                        data-goes={`/comments/${comment.id}`}
                        onClick={() => void navigate(`/comments/${comment.id}`)}
                        className="min-w-0 flex-1 justify-start text-text"
                      >
                        <span className="truncate">{comment.body}</span>
                      </Button>
                      <span className="max-w-2/5 shrink-0 truncate text-xs text-dim">
                        {about ?? comment.channel}
                      </span>
                    </li>
                  )
                })}
              </ul>
              {waiting.length > SHOWN && (
                <p className="text-xs text-dim">
                  {t('dashboard.more', { count: waiting.length - SHOWN })}
                </p>
              )}
            </>
          )
        }}
      </Loaded>
    </Widget>
  )
}
