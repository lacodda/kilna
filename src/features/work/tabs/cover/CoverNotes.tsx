import { useContext } from 'react'
import { useTranslation } from 'react-i18next'
import { AlertTriangle, Copy, FolderOpen } from 'lucide-react'
import type { TFunction } from 'i18next'
import type { ContractFix, CoverProblem, CoverReference } from '@/lib/api/types'
import { copiesAsPicture, copyPicture } from '@/lib/copyPicture'
import { problemWords } from '@/lib/coverPlace'
import { reveal } from '@/lib/openFile'
import { shownAsset } from '@/lib/shown'
import { ProfileContext } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Panel, SectionLabel } from '@/components/ui/panel'
import { Picture, Pictures } from '@/components/Pictures'

/**
 * What the constructor has to say about a cover: a part that is chosen and
 * cannot be used as it is - a hero with no description, a slot with nothing
 * in it, a mark with no file to lay over, a brick the picture cannot take
 * by its contract (v0.134). A brick left out by its contract is still
 * chosen; `onFix` makes the one change that lets it in, beside the words
 * saying why. A place is named by its type's label (v0.175).
 */
export function CoverProblems({
  problems,
  onFix,
}: {
  problems: CoverProblem[]
  onFix?: (fix: ContractFix) => void
}) {
  const { t } = useTranslation()
  const types = useContext(ProfileContext)?.config.style_types ?? []
  if (problems.length === 0) return null
  return (
    <ul aria-label={t('cover.problems')} className="flex flex-col gap-1">
      {problems.map((problem, index) => (
        <li key={index} className="flex items-start gap-1.5 text-xs text-warn">
          <AlertTriangle aria-hidden className="mt-0.5 size-3.5 shrink-0" />
          <span className="min-w-0 flex-1">{problemWords(problem, types, t)}</span>
          {onFix !== undefined && 'fix' in problem && (
            <Button size="xs" variant="soft" onClick={() => onFix(problem.fix)}>
              {fixLabel(t, problem.fix)}
            </Button>
          )}
        </li>
      ))}
    </ul>
  )
}

/** What a fix's button says. */
function fixLabel(t: TFunction, fix: ContractFix): string {
  switch (fix.kind) {
    case 'crop':
      return t('cover.fix.crop', { crop: t(`cover.crop.${fix.crop}`) })
    case 'subject':
      return t('cover.fix.subject', { subject: t(`cover.subject.${fix.subject}`) })
    case 'ground':
      return t(`cover.fix.ground.${fix.ground}`)
    case 'depth':
      return t('cover.fix.depth', { depth: t(`cover.depth.${fix.depth}`) })
    case 'movingCamera':
      return t('cover.fix.movingCamera')
    case 'remove':
      return t('cover.fix.remove')
  }
}

/**
 * The files that go to the generator with the prompt: the hero's likeness,
 * the mark to draw in the picture's style, the style's references. A
 * generator's page takes them dropped on it or pasted, so each goes there
 * from here (v0.247): carried out of the window with the mouse, or copied.
 */
export function CoverReferences({ references }: { references: CoverReference[] }) {
  const { t } = useTranslation()
  const most = useContext(ProfileContext)?.config.cover_references ?? null
  if (references.length === 0) return null
  const shown = references.map((reference) => shownAsset(reference.asset))
  // A hero's picture says whose likeness it is: with several heroes they go
  // in the order the prompt names them (v0.254).
  const captionOf = (reference: CoverReference | undefined) => {
    const role = t(`cover.references.role.${reference?.role ?? 'style'}`)
    return reference?.of == null ? role : `${role} · ${reference.of}`
  }
  return (
    <Panel className="flex flex-col gap-2 p-3">
      <header className="flex flex-wrap items-baseline gap-2">
        <SectionLabel>{t('cover.references.title')}</SectionLabel>
        <span className="text-2xs text-faint">{t('cover.references.hint')}</span>
        {most !== null && (
          // The generator's limit, as the profile says it (v0.254): the
          // pictures past it are not taken.
          <span
            className={cn(
              'ml-auto text-2xs',
              references.length > most ? 'font-semibold text-warn' : 'text-faint',
            )}
          >
            {t('cover.references.of', { handed: references.length, most })}
          </span>
        )}
      </header>
      <Pictures entries={shown} caption={(one) => captionOf(references[shown.indexOf(one)])}>
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(5.5rem,1fr))] gap-2">
          {references.map((reference) => {
            const entry = shownAsset(reference.asset)
            return (
              <li
                key={`${reference.role}:${reference.asset.id}`}
                className="flex min-w-0 flex-col gap-1"
              >
                <Picture of={entry} across={176} className="aspect-square w-full" />
                <span className="flex items-center">
                  <span className="min-w-0 flex-1 truncate text-2xs text-faint">
                    {captionOf(reference)}
                  </span>
                  {copiesAsPicture(entry) && (
                    <Button
                      variant="icon"
                      size="icon-xs"
                      aria-label={t('picture.copy')}
                      title={t('picture.copy')}
                      onClick={() => void copyPicture(entry)}
                    >
                      <Copy />
                    </Button>
                  )}
                  <Button
                    variant="icon"
                    size="icon-xs"
                    aria-label={t('cover.references.show')}
                    title={t('cover.references.show')}
                    onClick={() => reveal(entry.path)}
                  >
                    <FolderOpen />
                  </Button>
                </span>
              </li>
            )
          })}
        </ul>
      </Pictures>
    </Panel>
  )
}
