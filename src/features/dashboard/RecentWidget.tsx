import { useTranslation } from 'react-i18next'
import { useRecentWorks } from '@/lib/useRecentWorks'
import { RecentFace } from '@/components/RecentFace'
import { Button } from '@/components/ui/button'
import { Nothing } from '@/features/dashboard/Nothing'
import { usePanelPlace } from '@/features/dashboard/panelFrame'
import { Widget } from '@/features/dashboard/Widget'

/** How many stand: the way back is to the last few, and the search palette
 *  has all ten. */
const SHOWN = 4

/**
 * The works opened lately (v0.245): the quickest way on is back to what was
 * being done. Nothing at all until a work was opened.
 */
export function RecentWidget({ onSelect }: { onSelect: (workId: string) => void }) {
  const { t } = useTranslation()
  const { tools } = usePanelPlace()
  const works = useRecentWorks().slice(0, SHOWN)
  if (works.length === 0 && tools === null) return null
  return (
    <Widget title={t('dashboard.recent')} scroll={t('dashboard.recent')}>
      {works.length === 0 && <Nothing />}
      <ul className="-mx-1.5 flex flex-col gap-1">
        {works.map((work) => (
          <li key={work.id} className="min-w-0">
            <Button
              variant="ghost"
              className="h-auto w-full justify-start gap-2 px-1.5 py-1 font-normal"
              data-goes={`/works/${work.id}`}
              onClick={() => onSelect(work.id)}
            >
              <RecentFace work={work} />
            </Button>
          </li>
        ))}
      </ul>
    </Widget>
  )
}
