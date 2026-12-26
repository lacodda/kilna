import { useTranslation } from 'react-i18next'
import type { Board, BoardRule, CardField, CardKind, FieldShape } from '@/lib/api/types'
import { Select } from '@/components/AppSelect'
import { Switch } from '@/components/ui/switch'
import { KeyedList } from '@/features/settings/KeyedList'
import { LabelInput } from '@/features/settings/LabelInput'

const RULES: BoardRule[] = ['one', 'all']
const SHAPES: FieldShape[] = ['text', 'quote', 'proof', 'chips']

/**
 * The boards works are prepared on (v1.40, ADR 0065): each with what it is
 * for, how a writer reads it, the kinds of card it holds and what a card of
 * each says, field by field. A board is laid out by the kinds whose
 * conception names it.
 */
export function BoardsEditor({
  boards,
  onChange,
}: {
  boards: Board[]
  onChange: (boards: Board[]) => void
}) {
  const { t } = useTranslation()
  const words = { text: t('editor.boards.textWord'), card: t('editor.boards.cardWord') }
  return (
    <KeyedList<Board>
      boxed
      at="boards"
      label={t('editor.boards.label')}
      help={t('editor.boards.hint')}
      entries={boards}
      onChange={onChange}
      make={(key) => ({ key, label: key, rule: 'one', cards: [newCard('card', words)] })}
      addLabel={t('editor.boards.add')}
      below={(board, set) => (
        <div className="flex flex-col gap-3 pl-6">
          <LabelInput
            optional
            label={board.description}
            placeholder={t('editor.boards.description')}
            aria-label={t('editor.boards.descriptionOf', { key: board.key })}
            onChange={(description) => set({ description })}
          />
          <KeyedList<CardKind>
            label={t('editor.boards.cards')}
            entries={board.cards}
            onChange={(cards) => set({ cards })}
            // A board holds at least one kind of card, and a card says at
            // least one thing.
            removable={board.cards.length > 1}
            make={(key) => ({ ...newCard(key, words), label: key })}
            addLabel={t('editor.boards.addCard')}
            below={(card, setCard) => (
              <div className="flex flex-col gap-2 pl-6">
                <KeyedList<CardField>
                  label={t('editor.boards.fieldsOf', { key: card.key })}
                  entries={card.fields}
                  onChange={(fields) => setCard({ fields })}
                  removable={card.fields.length > 1}
                  make={(key) => ({ key, label: key })}
                  addLabel={t('editor.addField')}
                  below={(field, setField) => (
                    <LabelInput
                      className="ml-6 w-auto"
                      optional
                      label={field.hint}
                      placeholder={t('editor.boards.fieldHint')}
                      aria-label={t('editor.boards.fieldHintOf', { key: field.key })}
                      onChange={(hint) => setField({ hint })}
                    />
                  )}
                >
                  {(field, setField) => (
                    <>
                      <LabelInput
                        className="flex-1"
                        label={field.label}
                        onChange={(label) => setField({ label: label ?? '' })}
                        aria-label={t('editor.wordOf', { key: field.key })}
                      />
                      <Select
                        className="w-40"
                        aria-label={t('editor.boards.shapeOf', { key: field.key })}
                        value={field.shape ?? 'text'}
                        onChange={(shape) =>
                          setField({ shape: shape === 'text' ? undefined : (shape as FieldShape) })
                        }
                        options={SHAPES.map((shape) => ({
                          value: shape,
                          label: t(`editor.boards.shape.${shape}`),
                        }))}
                      />
                      <Switch
                        checked={field.multiline ?? false}
                        onCheckedChange={(on) => setField({ multiline: on || undefined })}
                        aria-label={t('editor.boards.multilineOf', { key: field.key })}
                      >
                        {t('editor.boards.multiline')}
                      </Switch>
                    </>
                  )}
                </KeyedList>
              </div>
            )}
          >
            {(card, setCard) => (
              <>
                <LabelInput
                  className="flex-1"
                  label={card.label}
                  onChange={(label) => setCard({ label: label ?? '' })}
                  aria-label={t('editor.wordOf', { key: card.key })}
                />
                <Switch
                  checked={card.library ?? false}
                  onCheckedChange={(on) => setCard({ library: on || undefined })}
                  aria-label={t('editor.boards.libraryOf', { key: card.key })}
                >
                  {t('editor.boards.library')}
                </Switch>
              </>
            )}
          </KeyedList>
        </div>
      )}
    >
      {(board, set) => (
        <>
          <LabelInput
            className="flex-1"
            label={board.label}
            onChange={(label) => set({ label: label ?? '' })}
            aria-label={t('editor.wordOf', { key: board.key })}
          />
          <Select
            className="w-52"
            aria-label={t('editor.boards.ruleOf', { key: board.key })}
            value={board.rule ?? 'one'}
            onChange={(rule) => set({ rule: rule as BoardRule })}
            options={RULES.map((rule) => ({ value: rule, label: t(`editor.boards.rule.${rule}`) }))}
          />
        </>
      )}
    </KeyedList>
  )
}

/** A kind of card with one field: the least a board can hold. */
const newCard = (key: string, words: { text: string; card: string }): CardKind => ({
  key,
  label: words.card,
  fields: [{ key: 'text', label: words.text, multiline: true }],
})
