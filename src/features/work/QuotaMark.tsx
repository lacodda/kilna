import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Work } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import { keepsQuotas } from '@/lib/quota'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { statusBadgeVariants } from '@/components/ui/status-dot'
import { QuotaReportDialog } from '@/features/canon/QuotaReportDialog'

/**
 * How many of the space's rules the work breaks, beside where it stands
 * (v0.179, FR-20 20.2): pressed, it opens the report that names them.
 *
 * Drawn only while there is something to read. A work that holds every rule
 * says nothing, as it does of repeats, and a craft whose cards keep no
 * quotas is never asked.
 */
export function QuotaMark({ work }: { work: Work }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const [open, setOpen] = useState(false)
  const subject = { work_id: work.id }
  const report = useQuery({ ...queries.quotas(subject), enabled: keepsQuotas(config) })
  const findings = report.data?.findings ?? []
  if (findings.length === 0 && !open) return null

  const status = findings.some((one) => one.severity === 'error') ? 'bad' : 'warn'
  return (
    <>
      <Button
        variant="link"
        title={t('quota.openOfWork')}
        onClick={() => setOpen(true)}
        className={cn(statusBadgeVariants({ status }), 'shrink-0')}
      >
        <span aria-hidden className="inline-block size-1.5 shrink-0 rounded-full bg-current" />
        {t('quota.broken', { count: findings.length })}
      </Button>
      {open && (
        <QuotaReportDialog
          open
          onOpenChange={setOpen}
          subject={subject}
          title={t('quota.titleCollection', { title: work.title })}
        />
      )}
    </>
  )
}
