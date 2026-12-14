import { useCallback, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import type { Twin } from '@/lib/api/types'
import type { AlreadyThere } from '@/lib/bring'
import { Button } from '@/components/ui/button'
import { Dialog } from '@/components/AppDialog'

/** What the window asks about, and what to do with the answer. */
interface Asking {
  files: AlreadyThere[]
  again: (twin: Twin) => void
}

/**
 * Ask what to do with files the space already has, where the space asks
 * (v0.191): skip them, bring a copy all the same, or - for a file of
 * another work - link it in, a name of its own and no more bytes on the
 * disk. The answer is the person's for every file of the batch at once.
 *
 * `ask` opens it with the files and what to do once answered; `dialog` is
 * drawn wherever the caller's screen is.
 */
export function useTwinChoice(): {
  ask: (files: AlreadyThere[], again: (twin: Twin) => void) => void
  dialog: ReactNode
} {
  const [asking, setAsking] = useState<Asking | null>(null)
  const ask = useCallback((files: AlreadyThere[], again: (twin: Twin) => void) => {
    if (files.length > 0) setAsking({ files, again })
  }, [])
  const dialog = (
    <TwinDialog
      asking={asking}
      onAnswer={(twin) => {
        const now = asking
        setAsking(null)
        if (twin !== null && now !== null) now.again(twin)
      }}
    />
  )
  return { ask, dialog }
}

function TwinDialog({
  asking,
  onAnswer,
}: {
  asking: Asking | null
  onAnswer: (twin: Twin | null) => void
}) {
  const { t } = useTranslation()
  const files = asking?.files ?? []
  const [only] = files
  // A link joins a file of another work; a second name for a file the work
  // has is no use to anyone.
  const linkable = files.length > 0 && files.every((one) => one.elsewhere)
  return (
    <Dialog
      open={asking !== null}
      onOpenChange={(open) => {
        if (!open) onAnswer(null)
      }}
      title={
        files.length === 1 && only !== undefined
          ? t('twin.titleOne', { name: nameOf(only.source) })
          : t('twin.title', { count: files.length })
      }
      description={linkable ? t('twin.bodyLink') : t('twin.body')}
      footer={
        <>
          <Button variant="ghost" onClick={() => onAnswer(null)}>
            {t('twin.skip')}
          </Button>
          <Button onClick={() => onAnswer('copy')}>{t('twin.copy')}</Button>
          {linkable && (
            <Button variant="primary" onClick={() => onAnswer('link')}>
              {t('twin.link')}
            </Button>
          )}
        </>
      }
    >
      <ul className="flex max-h-64 flex-col gap-1.5 overflow-y-auto text-sm">
        {files.map((one) => (
          <li key={one.source} className="flex flex-col">
            <span className="truncate text-text">{nameOf(one.source)}</span>
            <span className="truncate text-xs text-dim">
              {one.elsewhere
                ? t('twin.inSpace', { name: one.name })
                : t('twin.inWork', { name: one.name })}
            </span>
          </li>
        ))}
      </ul>
    </Dialog>
  )
}

/** The last step of a path, or a pasted name as it is. */
function nameOf(source: string): string {
  return source.split(/[\\/]/).pop() ?? source
}
