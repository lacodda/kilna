import { useTranslation } from 'react-i18next'
import { Check, Columns2, FileText, MessageSquareText, X } from 'lucide-react'
import { COMMENTARY, NOTHING } from '@/lib/besides'
import { Button } from '@/components/ui/button'
import {
  Menu,
  MenuGroup,
  MenuGroupLabel,
  MenuPopup,
  MenuSeparator,
  MenuTrigger,
} from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'

export interface BesideOption {
  /** `COMMENTARY`, or the key of a role. */
  key: string
  label: string
  /** Which version of it, or how many there are. */
  note: string
}

interface Props {
  options: readonly BesideOption[]
  /** The one standing there, or `NOTHING`. */
  value: string
  onPick: (key: string) => void
}

/**
 * What stands beside the text (v1.38): the review of it, the style prompt it
 * is sung to. With one thing to put there a press does it, and another takes
 * it away; with more there is a list.
 */
export function BesideControl({ options, value, onPick }: Props) {
  const { t } = useTranslation()
  if (options.length === 0) return null
  const shown = value !== NOTHING
  const face = { variant: shown ? 'soft' : 'icon', size: 'icon-sm' } as const

  if (options.length === 1) {
    const only = options[0]!
    const name = t('versions.besideOne', { name: only.label })
    return (
      <Button
        {...face}
        aria-pressed={shown}
        title={name}
        aria-label={name}
        onClick={() => onPick(shown ? NOTHING : only.key)}
      >
        <Columns2 aria-hidden />
      </Button>
    )
  }

  return (
    <Menu>
      <MenuTrigger
        render={<Button {...face} title={t('versions.beside')} aria-label={t('versions.beside')} />}
      >
        <Columns2 aria-hidden />
      </MenuTrigger>
      <MenuPopup align="end">
        <MenuGroup>
          <MenuGroupLabel>{t('versions.beside')}</MenuGroupLabel>
          {options.map((option) => (
            <MenuAction
              key={option.key}
              icon={
                option.key === value
                  ? Check
                  : option.key === COMMENTARY
                    ? MessageSquareText
                    : FileText
              }
              onClick={() => onPick(option.key)}
            >
              <span className="truncate">{option.label}</span>
              <span className="ml-auto pl-3 font-mono text-xs text-faint">{option.note}</span>
            </MenuAction>
          ))}
        </MenuGroup>
        {shown && (
          <>
            <MenuSeparator />
            <MenuAction icon={X} onClick={() => onPick(NOTHING)}>
              {t('versions.besideNothing')}
            </MenuAction>
          </>
        )}
      </MenuPopup>
    </Menu>
  )
}
