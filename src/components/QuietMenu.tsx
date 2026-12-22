import { useTranslation } from 'react-i18next'
import { BellOff } from 'lucide-react'
import type { Need } from '@/lib/api/types'
import { isQuiet, needKey, sayNeed, type NeedOwner } from '@/lib/readiness'
import { labelOf, useProfile } from '@/lib/useProfile'
import { useQuiet } from '@/lib/useQuiet'
import { NeedGlyph } from '@/components/NeedGlyph'
import { Button } from '@/components/ui/button'
import {
  Menu,
  MenuGroup,
  MenuGroupLabel,
  MenuItem,
  MenuPopup,
  MenuTrigger,
} from '@/components/ui/menu'

/**
 * "Do not remind me of this", on the warning itself (v0.268).
 *
 * A menu even for one gap: its heading says how far the answer reaches - every
 * work of the kind, not this one - before it is given. Draws nothing where
 * nothing is left to silence.
 */
export function QuietMenu({ gaps, owner }: { gaps: readonly Need[]; owner: NeedOwner }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const silence = useQuiet()
  const chased = gaps.filter((need) => !isQuiet(config, owner.work_kind, need))
  if (chased.length === 0) return null

  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            variant="icon"
            size="icon-xs"
            aria-label={t('quiet.button')}
            title={t('quiet.button')}
            disabled={silence.isPending}
          />
        }
      >
        <BellOff aria-hidden />
      </MenuTrigger>
      <MenuPopup align="end">
        <MenuGroup>
          <MenuGroupLabel>
            {t('quiet.about', { kind: labelOf(config.work_kinds, owner.work_kind) })}
          </MenuGroupLabel>
          {chased.map((need) => (
            <MenuItem
              key={needKey(need)}
              onClick={() => silence.mutate({ need, owner, quiet: true })}
            >
              <NeedGlyph need={need} className="size-3.5 shrink-0" />
              {sayNeed(need, config, owner, t, 'name')}
            </MenuItem>
          ))}
        </MenuGroup>
      </MenuPopup>
    </Menu>
  )
}
