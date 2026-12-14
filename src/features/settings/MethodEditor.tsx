import { useMemo, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { Braces } from 'lucide-react'
import type { MethodEntity, PromptTemplate } from '@/lib/api/types'
import { methodMarks } from '@/lib/methodMarks'
import { queries } from '@/lib/query/queries'
import { skillName } from '@/lib/skills'
import { Button } from '@/components/ui/button'
import { MarkedTextarea } from '@/components/ui/marked-text'
import { RowButton } from '@/components/ui/list-row'
import { Popover, PopoverPopup, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'

/** No tools yet: one array, so the marks are not read again on every render. */
const NONE: MethodEntity[] = []

/**
 * A skill's method, typed as markdown and read as it is typed (FR-17): its
 * headings, its fenced blocks and its strong runs marked, and each name in
 * backticks marked for what it is - a tool of the MCP server, a skill of the
 * profile, or neither. The tools and skills a method may name are one press
 * away beside it, each with what it gives, and go in at the caret.
 *
 * What the server serves is asked of the server (`method_entities`), not
 * written here: a method that names `register` names a tool that exists.
 */
export function MethodEditor({
  value,
  onChange,
  skills,
  label,
  placeholder,
}: {
  value: string
  onChange: (value: string) => void
  /** The profile's skills, as a method may name them. */
  skills: readonly PromptTemplate[]
  label: string
  placeholder?: string
}) {
  const { t, i18n } = useTranslation()
  const { data: entities = NONE } = useQuery(queries.methodEntities())
  const area = useRef<HTMLTextAreaElement>(null)
  const [open, setOpen] = useState(false)
  const language = i18n.resolvedLanguage ?? 'en'

  const { marks, lineMarks } = useMemo(
    () =>
      methodMarks(
        value,
        new Set(entities.map((entity) => entity.name)),
        new Set(skills.map((skill) => skill.key)),
      ),
    [value, entities, skills],
  )

  // The name goes in at the caret, or over what is selected, and the caret
  // stands after it - as typing it would have left it.
  const insert = (name: string) => {
    const field = area.current
    const start = field?.selectionStart ?? value.length
    const end = field?.selectionEnd ?? start
    const word = `\`${name}\``
    onChange(value.slice(0, start) + word + value.slice(end))
    setOpen(false)
    requestAnimationFrame(() => {
      if (field === null) return
      field.focus()
      field.setSelectionRange(start + word.length, start + word.length)
    })
  }

  const reads = entities.filter((entity) => entity.mode === 'reads')
  const proposes = entities.filter((entity) => entity.mode === 'proposes')
  const records = entities.filter((entity) => entity.mode === 'records')

  return (
    <div className="flex flex-col gap-1.5">
      <div className="max-h-128 overflow-y-auto rounded-md border border-line bg-bg focus-within:border-accent">
        <MarkedTextarea
          ref={area}
          value={value}
          onChange={onChange}
          marks={marks}
          lineMarks={lineMarks}
          aria-label={label}
          placeholder={placeholder}
          className="block min-h-[6lh] w-full px-2.5 py-2 font-mono text-xs leading-relaxed placeholder:text-faint"
        />
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-2xs text-faint">
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger render={<Button size="xs" variant="ghost" />}>
            <Braces aria-hidden />
            {t('skills.entities.open')}
          </PopoverTrigger>
          <PopoverPopup size="lg" align="start" arrow={false} className="flex flex-col gap-2 p-3">
            <PopoverTitle className="text-sm">{t('skills.entities.title')}</PopoverTitle>
            <p className="text-xs text-dim">{t('skills.entities.hint')}</p>
            <div className="flex max-h-80 flex-col gap-3 overflow-y-auto">
              <EntityList title={t('skills.entities.reads')} entities={reads} onPick={insert} />
              <EntityList
                title={t('skills.entities.proposes')}
                entities={proposes}
                onPick={insert}
              />
              <EntityList title={t('skills.entities.records')} entities={records} onPick={insert} />
              <EntityList
                title={t('skills.entities.skills')}
                entities={skills.map((skill) => ({
                  name: skill.key,
                  about: skillName(skill, language),
                  mode: 'reads',
                }))}
                onPick={insert}
              />
            </div>
          </PopoverPopup>
        </Popover>
        <span className="flex items-center gap-1">
          <code className="method-entity rounded-sm bg-accent-soft px-0.5">`tool`</code>
          {t('skills.entities.legendTool')}
        </span>
        <span className="flex items-center gap-1">
          <code className="underline decoration-accent decoration-dotted underline-offset-[0.2em]">
            `skill`
          </code>
          {t('skills.entities.legendSkill')}
        </span>
      </div>
    </div>
  )
}

function EntityList({
  title,
  entities,
  onPick,
}: {
  title: string
  entities: readonly MethodEntity[]
  onPick: (name: string) => void
}) {
  const { t } = useTranslation()
  if (entities.length === 0) return null
  return (
    <section aria-label={title} className="flex flex-col gap-0.5">
      <h4 className="caption">{title}</h4>
      {entities.map((entity) => (
        <RowButton
          key={entity.name}
          className="py-1"
          title={t('skills.entities.insert', { name: entity.name })}
          description={entity.about}
          onClick={() => onPick(entity.name)}
        >
          <code className="font-mono text-xs">{entity.name}</code>
        </RowButton>
      ))}
    </section>
  )
}
