import { useTranslation } from 'react-i18next'
import { History } from 'lucide-react'
import { useRecentWorks } from '@/lib/useRecentWorks'
import { RecentFace } from '@/components/RecentFace'
import { Button } from '@/components/ui/button'
import { SectionLabel } from '@/components/ui/panel'

/**
 * The works opened lately (v0.245), ten at most: the quickest way on is back
 * to what was being done. First on the screen, and low - four short rows at
 * 1200 pixels, five at the narrowest - so the week under it is still seen
 * without scrolling. Nothing at all until a work was opened.
 */
export function RecentWorks({ onSelect }: { onSelect: (workId: string) => void }) {
  const { t } = useTranslation()
  const works = useRecentWorks()
  if (works.length === 0) return null
  return (
    <section className="flex flex-col gap-2">
      <SectionLabel>
        <History aria-hidden className="size-3.5" />
        {t('dashboard.recent')}
      </SectionLabel>
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(10.5rem,1fr))] gap-1">
        {works.map((work) => (
          <li key={work.id} className="min-w-0">
            <Button
              variant="ghost"
              className="h-auto w-full justify-start gap-2 p-1.5 font-normal"
              data-goes={`/works/${work.id}`}
              onClick={() => onSelect(work.id)}
            >
              <RecentFace work={work} />
            </Button>
          </li>
        ))}
      </ul>
    </section>
  )
}
