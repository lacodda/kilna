import { useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { ArrowRight } from 'lucide-react'
import { renameChosen } from '@/lib/api/folders'
import type { Renaming } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import type { FileEntry } from '@/lib/fileList'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Field } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { NumberField } from '@/components/ui/number-field'
import { Dialog } from '@/components/AppDialog'

/** Whether a character is one no file name on Windows may hold: a mark
 *  the system keeps for paths and patterns, or a control character. */
const unfitChar = (char: string) => '<>:"/\\|?*'.includes(char) || char.charCodeAt(0) < 32

/** Whether a name is no name a file can take. */
const isUnfit = (name: string) => Array.from(name).some(unfitChar) || /[. ]$/.test(name)

/** A work's title as a name a file can take: what no file name may hold
 *  taken out, the spaces it leaves closed up. */
export function fitName(title: string): string {
  return Array.from(title, (char) => (unfitChar(char) ? ' ' : char))
    .join('')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/[. ]+$/, '')
}

/** One file of the plan, and why it cannot be renamed when it cannot. */
export interface Planned extends Renaming {
  /** Another file of its folder is called so already. */
  taken: boolean
}

/** A file's own name on the disk, and its ending with the dot - kept as the
 *  file has it, `.PNG` too. */
function partsOf(relative: string): { folder: string; name: string; ending: string } {
  const cut = relative.lastIndexOf('/')
  const name = relative.slice(cut + 1)
  const dot = name.lastIndexOf('.')
  return {
    folder: cut < 0 ? '' : relative.slice(0, cut),
    name,
    ending: dot > 0 ? name.slice(dot) : '',
  }
}

/**
 * What each file chosen would be called: `name` and its number in the
 * order the tab shows them, padded so they sort as they count - a single
 * file takes the name alone. Each keeps its ending and its folder. A file
 * already called what it would be is left out; one whose new name another
 * file of its folder has - `held`, by folder and lowercase name - is
 * marked, since the rename would be refused.
 */
export function planOf(
  files: FileEntry[],
  name: string,
  from: number,
  held: ReadonlySet<string>,
): Planned[] {
  const stem = name.trim()
  const width = String(from + files.length - 1).length
  const plan: Planned[] = []
  files.forEach((file, index) => {
    if (file.relative === undefined) return
    const { folder, name: was, ending } = partsOf(file.relative)
    const number = files.length === 1 ? '' : ` ${String(from + index).padStart(width, '0')}`
    const becomes = `${stem}${number}${ending}`
    if (becomes === was) return
    const toRelative = folder === '' ? becomes : `${folder}/${becomes}`
    plan.push({
      from: file.path,
      to: `${file.path.slice(0, file.path.length - was.length)}${becomes}`,
      from_relative: file.relative,
      to_relative: toRelative,
      // A name differing only in case is the same file on Windows: taken
      // unless it is this file's own.
      taken: becomes.toLowerCase() !== was.toLowerCase() && held.has(toRelative.toLowerCase()),
    })
  })
  return plan
}

/** Every name the work's folder holds, by folder and lowercase: a file on
 *  the disk, and one only the cloud holds, whose place it will come back
 *  to. */
export function heldNames(entries: FileEntry[]): Set<string> {
  return new Set(
    entries
      .filter((entry) => entry.lies === 'folder' && entry.relative !== undefined)
      .map((entry) => (entry.relative ?? '').toLowerCase()),
  )
}

/**
 * Files chosen together named again at once (v0.263, wish 10057): a name
 * and the number to count from, each file as it is called and as it would
 * be, and one gesture - one undo - for all of them. Naming by the space's
 * template is the other dialog; this one is for files the template does not
 * name, or names otherwise than wanted.
 */
export function RenameChosen({
  workId,
  title,
  files,
  held,
  open,
  onOpenChange,
  onRenamed,
}: {
  workId: string
  /** The work's title: the name offered first. */
  title: string
  /** The files to name, in the order the tab shows them. */
  files: FileEntry[]
  /** Every name the folder holds (`heldNames`). */
  held: ReadonlySet<string>
  open: boolean
  onOpenChange: (open: boolean) => void
  onRenamed: () => void
}) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const [name, setName] = useState(() => fitName(title))
  const [from, setFrom] = useState<number | null>(1)
  // Each opening starts from the work's title again.
  const [was, setWas] = useState(open)
  if (open !== was) {
    setWas(open)
    if (open) {
      setName(fitName(title))
      setFrom(1)
    }
  }

  const stem = name.trim()
  const unfit = isUnfit(name)
  const plan = stem === '' || unfit ? [] : planOf(files, stem, from ?? 1, held)
  const taken = plan.filter((one) => one.taken).length

  const rename = useAppMutation({
    mutationFn: (renamings: Renaming[]) => renameChosen(workId, renamings),
    failure: 'files.rename.failed',
    onSuccess: (count) => {
      onOpenChange(false)
      onRenamed()
      announceEdited({
        client,
        message: t('files.rename.done', { count }),
        refresh: [keys.folderFor(workId), keys.assetsFor(workId), keys.covers],
      })
    },
  })

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      size="lg"
      title={t('files.rename.title', { count: files.length })}
      description={t('files.rename.body')}
      footer={
        <Button
          variant="primary"
          disabled={plan.length === 0 || taken > 0 || rename.isPending}
          onClick={() =>
            rename.mutate(
              plan.map(({ from: path, to, from_relative, to_relative }) => ({
                from: path,
                to,
                from_relative,
                to_relative,
              })),
            )
          }
        >
          {t('files.rename.confirm', { count: plan.length })}
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-start gap-3">
          <Field
            label={t('files.rename.name')}
            error={
              unfit ? t('files.rename.unfit') : stem === '' ? t('files.rename.empty') : undefined
            }
            className="min-w-60 flex-1"
          >
            <Input value={name} onChange={(event) => setName(event.target.value)} />
          </Field>
          {files.length > 1 && (
            <Field label={t('files.rename.from')} className="w-32">
              <NumberField value={from} onValueChange={setFrom} min={0} max={99999} />
            </Field>
          )}
        </div>
        {taken > 0 && (
          <p role="alert" className="text-sm text-bad">
            {t('files.rename.taken', { count: taken })}
          </p>
        )}
        {plan.length === 0 && stem !== '' && !unfit ? (
          <p className="text-sm text-dim">{t('files.rename.nothing')}</p>
        ) : (
          plan.length > 0 && (
            <ul
              aria-label={t('naming.list')}
              className="flex max-h-80 flex-col gap-1 overflow-y-auto"
            >
              {plan.map((one) => (
                <li
                  key={one.from}
                  className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 text-sm"
                >
                  <span className="truncate font-mono text-xs text-dim" title={one.from_relative}>
                    {one.from_relative}
                  </span>
                  <ArrowRight aria-label={t('naming.becomes')} className="size-3.5 text-faint" />
                  <span
                    className={cn(
                      'truncate font-mono text-xs',
                      one.taken ? 'text-bad line-through' : 'text-text',
                    )}
                    title={one.taken ? t('files.rename.takenOne') : one.to_relative}
                  >
                    {one.to_relative}
                  </span>
                </li>
              ))}
            </ul>
          )
        )}
      </div>
    </Dialog>
  )
}
