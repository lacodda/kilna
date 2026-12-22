import { useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ChevronsUpDown, Plus, Settings2 } from 'lucide-react'
import { isUnseen } from '@/lib/notices'
import { queries } from '@/lib/query/queries'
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
import { NewSpaceDialog } from '@/features/spaces/NewSpaceDialog'
import { SpaceGlyph } from '@/features/spaces/look'
import { useOpenSpace } from '@/features/spaces/useOpenSpace'

interface Props {
  /** Icons only: the name and the chevron are dropped. */
  compact: boolean
}

/**
 * The spaces this machine knows, at the foot of the menu: the open one on the
 * button, the others - the newest opened first - one press away (ADR 0077).
 * Until v0.109 the same place switched profiles inside one database; a space
 * is a database of its own, so switching opens another without a restart.
 */
export function SpaceSwitcher({ compact }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const current = useQuery(queries.currentSpace())
  const spaces = useQuery(queries.spaces())
  const open = useOpenSpace()
  const [making, setMaking] = useState(false)
  const news = (useQuery(queries.notices()).data ?? []).filter(isUnseen)

  if (current.data === undefined) return null
  const here = current.data.space
  const elsewhere = news.filter((notice) => !notice.here).length
  const others = (spaces.data ?? []).filter(
    (space) => !space.open && space.trashed_at === null && space.reachable,
  )

  return (
    <>
      <Menu>
        <MenuTrigger
          render={
            <Button
              variant="ghost"
              className={compact ? 'size-9 justify-center p-0' : 'w-full justify-start gap-2 px-2'}
              aria-label={
                elsewhere === 0
                  ? t('spaces.switch', { name: here.name })
                  : `${t('spaces.switch', { name: here.name })} · ${t('notices.elsewhere', { count: elsewhere })}`
              }
              title={compact ? here.name : undefined}
            />
          }
        >
          <SpaceGlyph space={here} />
          {!compact && (
            <>
              <span className="min-w-0 flex-1 truncate text-left text-text">{here.name}</span>
              {elsewhere > 0 && (
                <span
                  className="shrink-0 text-xs text-warn"
                  title={t('notices.elsewhere', { count: elsewhere })}
                >
                  {t('notices.more', { count: elsewhere })}
                </span>
              )}
              <ChevronsUpDown aria-hidden className="size-3.5 text-dim" />
            </>
          )}
        </MenuTrigger>
        <MenuPopup align="start" side="top">
          {others.length > 0 && (
            <MenuGroup>
              <MenuGroupLabel>{t('spaces.recent')}</MenuGroupLabel>
              {others.map((space) => (
                <MenuAction
                  icon={<SpaceGlyph space={space} />}
                  key={space.id}
                  disabled={open.isPending}
                  onClick={() => open.mutate(space.id)}
                >
                  <span className="min-w-0 flex-1 truncate">{space.name}</span>
                  <SpaceNews count={news.filter((notice) => notice.space_id === space.id).length} />
                  <span className="text-dim">
                    {space.kind !== null ? t(`spaces.kinds.${space.kind}`) : ''}
                  </span>
                </MenuAction>
              ))}
            </MenuGroup>
          )}
          {others.length > 0 && <MenuSeparator />}
          <MenuAction icon={Plus} onClick={() => setMaking(true)}>
            {t('spaces.new')}
          </MenuAction>
          <MenuAction icon={Settings2} onClick={() => navigate('/settings/spaces')}>
            {t('spaces.manage')}
          </MenuAction>
        </MenuPopup>
      </Menu>
      <NewSpaceDialog open={making} onOpenChange={setMaking} />
    </>
  )
}

/** How many notices of a space nobody has seen; nothing at none. */
function SpaceNews({ count }: { count: number }) {
  const { t } = useTranslation()
  if (count === 0) return null
  return (
    <span className="text-xs text-warn" title={t('notices.fresh', { count })}>
      <span aria-hidden>{count}</span>
      <span className="sr-only">{t('notices.fresh', { count })}</span>
    </span>
  )
}
