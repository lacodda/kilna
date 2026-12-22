import { useCallback, useRef } from 'react'
import { useLocation, useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { History } from 'lucide-react'
import { openWorkId } from '@/lib/route'
import { JUMP } from '@/lib/trail'
import { useRecentWorks } from '@/lib/useRecentWorks'
import { RecentCover, RecentName } from '@/components/RecentFace'
import { Button } from '@/components/ui/button'
import { useCommand } from '@/components/ui/commands'
import { Menu, MenuPopup, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'

/**
 * The works opened lately, one press away from any screen (v0.245): a person
 * moves between the same three or four for days, and each way to the next
 * led through a list. The same list as the dashboard's, less the work that is
 * open - so the first row is the one before it, and Ctrl+Tab, Enter goes to
 * and fro between two.
 */
export function RecentMenu() {
  const { t } = useTranslation()
  const trigger = useRef<HTMLButtonElement>(null)
  // Where the keys were, for Escape to give them back: the text being typed.
  const before = useRef<Element>(null)
  // Pressed rather than opened: a menu pressed open by the keyboard stands on
  // its first row, so Enter after Ctrl+Tab is all it takes.
  const press = useCallback(() => {
    before.current = document.activeElement
    trigger.current?.click()
  }, [])
  useCommand({
    id: 'recent',
    label: t('keys.action.recent'),
    group: t('keys.group.moving'),
    icon: <History aria-hidden />,
    keys: 'Ctrl+Tab',
    whileTyping: true,
    run: press,
  })
  return (
    <Menu>
      <MenuTrigger
        ref={trigger}
        render={
          <Button
            variant="icon"
            size="icon-sm"
            title={t('shell.recent')}
            aria-label={t('keys.action.recent')}
          />
        }
      >
        <History aria-hidden />
      </MenuTrigger>
      <MenuPopup
        align="start"
        className="w-80"
        finalFocus={() => {
          const held = before.current
          before.current = null
          return held instanceof HTMLElement && held.isConnected && held !== document.body
            ? held
            : true
        }}
      >
        <Rows />
      </MenuPopup>
    </Menu>
  )
}

/** Drawn while the menu is open only: the list is read as it opens. */
function Rows() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { pathname } = useLocation()
  const here = openWorkId(pathname)
  const works = useRecentWorks().filter((work) => work.id !== here)
  if (works.length === 0) {
    return <p className="px-2 py-1.5 text-sm text-dim">{t('shell.recentNone')}</p>
  }
  return works.map((work) => (
    <MenuAction
      icon={<RecentCover work={work} />}
      key={work.id}
      onClick={() => void navigate(`/works/${work.id}`, { state: JUMP })}
    >
      <RecentName work={work} />
    </MenuAction>
  ))
}
