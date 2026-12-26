import { Switch } from '@/components/ui/switch'
import { useTranslation } from 'react-i18next'
import type { CanonSection, Kind, Lens, NoteKind, SectionShape } from '@/lib/api/types'
import { say as sayLabel } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'
import { KeyedList } from '@/features/settings/KeyedList'
import { LabelInput } from '@/features/settings/LabelInput'
import type { ProblemsAt } from '@/features/settings/useProfileProblems'

const SHAPES: SectionShape[] = [
  'facts',
  'slots',
  'details',
  'palette',
  'marks',
  'branding',
  'quotas',
  'bank',
  'styles',
  'bans',
  'playlists',
  'relations',
  'appearances',
]

/** Who reads a section beside the work itself, which reads every one. */
const LENSES: Lens[] = ['cover', 'public']

/** A kind of note that may become a card: one kept as a page among the
 *  notes - not a row of a bank, an entry of the library, a long document or
 *  material a work is made from, each of which is read its own way. */
function plain(kind: NoteKind): boolean {
  return (
    (kind.sections ?? []).length === 0 &&
    kind.line !== true &&
    kind.library !== true &&
    kind.document !== true &&
    kind.material !== true
  )
}

/**
 * The structure of the canon (v0.129, FR-16): each kind of card and the
 * sections a card of it is filled in by - their words, their hints, the
 * shape each section holds, who reads it beside the work, and for a section
 * of relations the kinds of card it gathers; the kinds of relation the cards
 * are tied by; and a plain kind of note made a card (v0.203). A kind of note
 * with no sections is a plain note, not a card: it stands under the cards
 * with the press that makes it one.
 */
export function CanonEditor({
  kinds,
  relationKinds,
  onChange,
  onRelationKinds,
  problemsAt,
}: {
  kinds: NoteKind[]
  relationKinds: Kind[]
  onChange: (kinds: NoteKind[]) => void
  onRelationKinds: (kinds: Kind[]) => void
  problemsAt: ProblemsAt
}) {
  const { t } = useTranslation()
  const cards = kinds.filter((kind) => (kind.sections ?? []).length > 0)
  const plainKinds = kinds.filter(plain)
  const shapes = SHAPES.map((shape) => ({ value: shape, label: t(`editor.canon.shape.${shape}`) }))
  // A plain kind made a card starts with one section of facts, named in the
  // window's language; its notes move to the Canon screen.
  const makeCard = (key: string) =>
    onChange(
      kinds.map((kind) =>
        kind.key === key
          ? {
              ...kind,
              sections: [{ key: 'facts', label: t('editor.canon.shape.facts'), shape: 'facts' }],
            }
          : kind,
      ),
    )

  const setSections = (key: string, sections: CanonSection[]) =>
    onChange(kinds.map((kind) => (kind.key === key ? { ...kind, sections } : kind)))

  return (
    <section className="flex flex-col gap-5">
      <p className="text-xs text-dim">{t('editor.canon.hint')}</p>
      {cards.length === 0 && <p className="text-xs text-dim">{t('editor.canon.none')}</p>}
      {/* The kinds of card, named, put in order and added to (v1.40). One is
          not taken out: its cards would be left without their sections. Off,
          it is offered no more. */}
      <KeyedList<NoteKind>
        at="note_kinds"
        label={t('editor.canon.kinds')}
        help={t('editor.canon.kindsHint')}
        entries={cards}
        onChange={(next) => onChange(inPlace(kinds, next))}
        make={(key) => ({
          key,
          label: key,
          sections: [{ key: 'facts', label: t('editor.canon.shape.facts'), shape: 'facts' }],
        })}
        addLabel={t('editor.canon.addKind')}
        taken={kinds.map((kind) => kind.key)}
        removable={false}
      >
        {(kind, set) => (
          <>
            <LabelInput
              className="flex-1"
              label={kind.label}
              onChange={(label) => set({ label: label ?? '' })}
              aria-label={t('editor.wordOf', { key: kind.key })}
            />
            <Switch
              checked={kind.off !== true}
              onCheckedChange={(on) => set({ off: on ? undefined : true })}
              aria-label={t('editor.canon.kindOfferedOf', { kind: sayLabel(kind.label) })}
            >
              {t('editor.canon.kindOffered')}
            </Switch>
          </>
        )}
      </KeyedList>
      {cards.map((kind) => (
        <div key={kind.key} className="flex flex-col gap-1.5">
          <KeyedList<CanonSection>
            boxed
            at={`note_kinds/${kind.key}/sections`}
            label={t('editor.canon.sectionsOf', { kind: sayLabel(kind.label) })}
            entries={kind.sections ?? []}
            onChange={(sections) => setSections(kind.key, sections)}
            make={(key) => ({ key, label: key, shape: 'facts' })}
            addLabel={t('editor.canon.addSection')}
            problems={(key) => problemsAt(['noteKind', kind.key], ['section', key])}
            below={(section, set) => (
              <>
                <LabelInput
                  optional
                  label={section.hint}
                  placeholder={t('editor.canon.sectionHint')}
                  aria-label={t('editor.canon.sectionHintOf', {
                    key: section.key,
                    kind: sayLabel(kind.label),
                  })}
                  onChange={(hint) => set({ hint })}
                />
                {/* Who reads the section beside the work (v0.203): a cover,
                    a public text. None: the work alone. */}
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="text-xs text-dim">{t('editor.canon.readBy')}</span>
                  <ChipGroup
                    multiple
                    aria-label={t('editor.canon.lensesOf', {
                      key: section.key,
                      kind: sayLabel(kind.label),
                    })}
                    value={(section.lenses ?? []).filter((lens) => lens !== 'work')}
                    onValueChange={(next) =>
                      set({ lenses: next.length === 0 ? undefined : (next as Lens[]) })
                    }
                  >
                    {LENSES.map((lens) => (
                      <Chip key={lens} value={lens}>
                        {t(`editor.canon.lens.${lens}`)}
                      </Chip>
                    ))}
                  </ChipGroup>
                </div>
                {/* The kinds of card a section of relations gathers; none
                    gathers every relation no other section claims. */}
                {section.shape === 'relations' && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="text-xs text-dim">{t('editor.canon.gathers')}</span>
                    <ChipGroup
                      multiple
                      aria-label={t('editor.canon.gathersOf', {
                        key: section.key,
                        kind: sayLabel(kind.label),
                      })}
                      value={section.kinds ?? []}
                      onValueChange={(next) => set({ kinds: next.length === 0 ? undefined : next })}
                    >
                      {cards.map((other) => (
                        <Chip key={other.key} value={other.key}>
                          {sayLabel(other.label) || other.key}
                        </Chip>
                      ))}
                    </ChipGroup>
                  </div>
                )}
                {/* The work field a bank's items are named by (v0.151): a
                    release going out marks the item its work names. */}
                {section.shape === 'bank' && (
                  <Input
                    value={section.binds ?? ''}
                    onChange={(event) => {
                      const binds = event.target.value.trim()
                      set({ binds: binds === '' ? undefined : binds })
                    }}
                    placeholder={t('editor.canon.bindsPlaceholder')}
                    aria-label={t('editor.canon.bindsOf', {
                      key: section.key,
                      kind: sayLabel(kind.label),
                    })}
                    className="font-mono text-xs"
                  />
                )}
              </>
            )}
          >
            {(section, set) => (
              <>
                <LabelInput
                  className="flex-1"
                  label={section.label}
                  onChange={(label) => set({ label: label ?? '' })}
                  aria-label={t('editor.canon.wordOf', {
                    key: section.key,
                    kind: sayLabel(kind.label),
                  })}
                />
                <Select
                  className="w-40"
                  aria-label={t('editor.canon.shapeOf', {
                    key: section.key,
                    kind: sayLabel(kind.label),
                  })}
                  value={section.shape ?? 'facts'}
                  // Only a section of relations gathers kinds of card.
                  onChange={(shape) =>
                    set({
                      shape: shape as SectionShape,
                      ...(shape === 'relations' ? {} : { kinds: undefined }),
                    })
                  }
                  options={shapes}
                />
                <Switch
                  checked={section.off !== true}
                  onCheckedChange={(on) => set({ off: on ? undefined : true })}
                  aria-label={t('editor.canon.sectionOfferedOf', {
                    key: section.key,
                    kind: sayLabel(kind.label),
                  })}
                />
              </>
            )}
          </KeyedList>
        </div>
      ))}
      {plainKinds.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <p className="text-sm">{t('editor.canon.plain')}</p>
          <p className="text-xs text-dim">{t('editor.canon.plainHint')}</p>
          <ul className="flex flex-col gap-1">
            {plainKinds.map((kind) => (
              <li key={kind.key} className="flex items-center gap-2 text-sm">
                <span className="flex-1">{sayLabel(kind.label) || kind.key}</span>
                <Button
                  size="sm"
                  variant="soft"
                  onClick={() => makeCard(kind.key)}
                  aria-label={t('editor.canon.makeCardOf', { kind: sayLabel(kind.label) })}
                >
                  {t('editor.canon.makeCard')}
                </Button>
              </li>
            ))}
          </ul>
        </div>
      )}
      <KeyedList<Kind>
        at="relation_kinds"
        label={t('editor.canon.relationKinds')}
        help={t('editor.canon.relationKindsHint')}
        entries={relationKinds}
        onChange={onRelationKinds}
        make={(key) => ({ key, label: key })}
        addLabel={t('editor.canon.addRelationKind')}
      >
        {(relation, set) => (
          <LabelInput
            className="flex-1"
            label={relation.label}
            onChange={(label) => set({ label: label ?? '' })}
            aria-label={t('editor.canon.relationWordOf', { key: relation.key })}
          />
        )}
      </KeyedList>
    </section>
  )
}

/** The kinds with the cards among them as `cards` has them, in its order, in
 *  the places cards stood in; one more stands at the end. */
function inPlace(kinds: NoteKind[], cards: NoteKind[]): NoteKind[] {
  const next = [...cards]
  const placed = kinds.map((kind) => ((kind.sections ?? []).length > 0 ? next.shift()! : kind))
  return [...placed, ...next]
}
