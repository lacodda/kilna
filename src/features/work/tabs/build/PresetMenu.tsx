import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { BookmarkPlus, ChevronDown, Clapperboard, Trash2 } from 'lucide-react'
import {
  forgetTimeline,
  keepTimeline,
  laid,
  useTimelinePresets,
  type TimelinePreset,
} from '@/features/work/tabs/build/presets'
import { say } from '@/lib/toast'
import { PromptDialog } from '@/components/AppDialog'
import { MenuAction } from '@/components/MenuAction'
import { Button } from '@/components/ui/button'
import {
  Menu,
  MenuGroup,
  MenuGroupLabel,
  MenuPopup,
  MenuSeparator,
  MenuTrigger,
} from '@/components/ui/menu'
import type { Timeline } from '@/features/work/tabs/build/timeline'

/** The timelines kept under a name: one laid over this video, or this
 *  video's kept for the next ones (v1.36). */
export function PresetMenu({
  line,
  onChange,
}: {
  line: Timeline
  onChange: (patch: Timeline) => void
}) {
  const { t } = useTranslation()
  const presets = useTimelinePresets()
  const [naming, setNaming] = useState(false)
  const remove = (one: TimelinePreset) => {
    forgetTimeline(one.name)
    say.undoable(t('build.presets.removed', { name: one.name }), t('toast.undo'), () =>
      keepTimeline(one.name, one.line),
    )
  }
  return (
    <>
      <Menu>
        <MenuTrigger
          render={
            <Button size="xs" variant="ghost">
              {t('build.presets.title')}
              <ChevronDown aria-hidden />
            </Button>
          }
        />
        <MenuPopup align="end">
          {presets.map((one) => (
            <MenuAction key={one.name} icon={Clapperboard} onClick={() => onChange(laid(one))}>
              {one.name}
            </MenuAction>
          ))}
          {presets.length > 0 && <MenuSeparator />}
          <MenuAction icon={BookmarkPlus} onClick={() => setNaming(true)}>
            {t('build.presets.keep')}
          </MenuAction>
          {presets.length > 0 && (
            <>
              <MenuSeparator />
              <MenuGroup>
                <MenuGroupLabel>{t('build.presets.remove')}</MenuGroupLabel>
                {presets.map((one) => (
                  <MenuAction key={one.name} icon={Trash2} onClick={() => remove(one)}>
                    {one.name}
                  </MenuAction>
                ))}
              </MenuGroup>
            </>
          )}
        </MenuPopup>
      </Menu>
      <PromptDialog
        open={naming}
        onOpenChange={setNaming}
        title={t('build.presets.keep')}
        label={t('build.presets.name')}
        initialValue=""
        confirmLabel={t('build.presets.confirm')}
        onSubmit={(name) => {
          if (name.trim() === '') return
          keepTimeline(name.trim(), line)
          say.ok(t('build.presets.kept', { name: name.trim() }))
        }}
      />
    </>
  )
}
