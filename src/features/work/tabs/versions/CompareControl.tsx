import { useTranslation } from 'react-i18next'
import { Check, Diff, History, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuSeparator, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'

/** A version the open one can be compared with. */
export interface Candidate {
  id: string
  /** Its name, as the list gives it. */
  label: string
  revision: number
  /** Whether it is the one the open version is compared with by default:
   *  the version it was written from, or the revision below it. */
  previous: boolean
  /** Whether that default is the version it was written from (ADR 0055). */
  parent?: boolean
}

interface Props {
  /** The version standing beside the open one, if any. */
  againstId: string | null
  candidates: Candidate[]
  onPick: (id: string | null) => void
}

/**
 * Which version stands beside the open one: an icon of the version's bar, with
 * the list behind it - the version it was written from first (v1.38).
 *
 * The question asked most often of a history is "what did this revision
 * change", and it has a button of its own in the bar: the lines in and out
 * since that version, one press from both texts side by side. This is for any
 * other version; the ± on a row of the list does the same from the other side.
 * With two versions there is nothing to choose between, and the press compares
 * at once. A version with nothing else in its role has nothing to be compared
 * with, and the button is not drawn.
 */
export function CompareControl({ againstId, candidates, onPick }: Props) {
  const { t } = useTranslation()
  if (candidates.length === 0) return null
  const comparing = againstId !== null
  const face = { variant: comparing ? 'soft' : 'icon', size: 'icon-sm' } as const

  if (candidates.length === 1) {
    const only = candidates[0]!
    const name = comparing
      ? t('versions.stopComparing')
      : t('versions.compareWith', { name: only.label })
    return (
      <Button
        {...face}
        aria-pressed={comparing}
        title={name}
        aria-label={name}
        onClick={() => onPick(comparing ? null : only.id)}
      >
        <Diff aria-hidden />
      </Button>
    )
  }

  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            {...face}
            title={t('versions.compareMenu')}
            aria-label={t('versions.compareMenu')}
          />
        }
      >
        <Diff aria-hidden />
      </MenuTrigger>
      <MenuPopup align="end">
        {comparing && (
          <>
            <MenuAction icon={X} onClick={() => onPick(null)}>
              {t('versions.stopComparing')}
            </MenuAction>
            <MenuSeparator />
          </>
        )}
        {[...candidates]
          .sort((a, b) => Number(b.previous) - Number(a.previous))
          .map((candidate) => (
            <MenuAction
              icon={candidate.id === againstId ? Check : History}
              key={candidate.id}
              onClick={() => onPick(candidate.id)}
            >
              <span className="truncate">{candidate.label}</span>
              {candidate.previous && (
                <span className="ml-auto pl-3 text-xs text-faint">
                  {t(candidate.parent === true ? 'versions.parent' : 'versions.previous')}
                </span>
              )}
            </MenuAction>
          ))}
      </MenuPopup>
    </Menu>
  )
}
