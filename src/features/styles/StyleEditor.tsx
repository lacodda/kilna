import { BrickToggles } from '@/features/styles/BrickToggles'
import { useExplainPhrases } from '@/features/styles/useExplainPhrases'
import { halfOfType, halvesOf } from '@/lib/phrases'
import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Eye, GitCompare, RotateCcw, Sparkles, Trash2, X } from 'lucide-react'
import { deleteStyleBrick, restoreStyleBrick, startStyleTask } from '@/lib/api/styles'
import type { StyleBrick, StyleBrickStatus, StyleType } from '@/lib/api/types'
import { wordsOfBrick, wordsOfShipped } from '@/lib/brickWords'
import { givenByOthers } from '@/lib/contractTags'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { nameProblem, type StyleForm } from '@/lib/styleDraft'
import { cn } from '@/lib/utils'
import {
  MAX_STOPS,
  isColourForm,
  isSampleForm,
  isWordsForm,
  livingTypes,
  sampleGround,
  sampleStyle,
  slotsOf,
  styleName,
} from '@/lib/styleBrick'
import { styleIconOf } from '@/lib/styleIcon'
import { announceDeleted } from '@/lib/trash'
import { useAssistant } from '@/lib/useAssistant'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Field, FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { SaveState } from '@/components/ui/save-state'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Textarea } from '@/components/ui/textarea'
import { Pane } from '@/components/ui/frame'
import { TaskPreviewDialog } from '@/features/assistant/TaskPreviewDialog'
import { BrickDiff } from '@/features/styles/BrickDiff'
import { ColoursField } from '@/features/styles/ColoursField'
import { ContractField } from '@/features/styles/ContractField'
import { FacetBox } from '@/features/styles/FacetBox'
import { StyleReferences } from '@/features/styles/StyleReferences'
import { useStyleDraft } from '@/features/styles/useStyleDraft'
import { ORIGIN_TONE } from '@/features/styles/StyleBrickCard'
import { isButton } from '@/lib/actions'
import { useKeptScroll } from '@/lib/trail'

/** The action of the profile that writes a description from references. */
const DESCRIBE = 'describe-style'

const STATUSES = ['draft', 'ready', 'dropped'] as const satisfies readonly StyleBrickStatus[]

/** The most colours an image style's palette shows. */
const PALETTE = 6

interface Props {
  /** The style, or one nobody has written yet (`blankStyle`). */
  brick: StyleBrick
  types: StyleType[]
  /** Every style of the dictionary, for the names a type already has. */
  bricks: StyleBrick[]
  /** Open with the name selected: a style just made is named first. */
  naming: boolean
  /** A style nobody had written has its first words, and is in the database. */
  onMade: (brick: StyleBrick) => void
  onClose: () => void
}

/**
 * A style, open beside the dictionary: its name along the top, its pictures,
 * its type, what it says and the steer for whoever says it, where it stands
 * along the foot.
 *
 * A panel of the screen rather than a dialog, since v0.79. The dialog was a
 * long form in a 448px box whose footer scrolled away with it; it lost what
 * was typed to a stray click, and "Describe" closed it and threw the edits
 * away. Here nothing needs saving - every field writes itself a moment after
 * the typing pauses - and describing leaves the style open, so the
 * description the assistant writes arrives in the box it is meant for.
 */
export function StyleEditor({ brick, types, bricks, naming, onMade, onClose }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const assistant = useAssistant()
  const zone = useRef<HTMLDivElement>(null)
  const nameBox = useRef<HTMLInputElement>(null)
  const problemId = useId()

  // The names a type already has, other than this style's own: the stored
  // name and the one the window shows, so two styles never read alike.
  const namesOf = useCallback(
    (typeKey: string) =>
      bricks
        .filter((one) => one.type_key === typeKey && one.id !== brick.id)
        .flatMap((one) => [one.name, styleName(one)]),
    [bricks, brick.id],
  )
  // What the other styles of the space give, for the contract's boxes to
  // offer in their words (v0.205).
  const given = useMemo(
    () => givenByOthers(bricks.filter((one) => one.id !== brick.id).map((one) => one.contract)),
    [bricks, brick.id],
  )
  const holdKey = useCallback(
    (form: StyleForm) => nameProblem(form.name, namesOf(form.type_key)) !== null,
    [namesOf],
  )

  const draft = useStyleDraft(brick, { holdKey, failure: t('styles.saveFailed'), onMade })
  // The composition this brick's type is a part of, for asking what a
  // phrase means.
  const { config } = useProfile()
  const explainer = useExplainPhrases(
    halfOfType(halvesOf(config, types), brick.type_key)?.composition?.key,
  )
  const { form, edit, flush, forget, held, exists } = draft
  const unwritten = brick.id === ''
  const problem = nameProblem(form.name, namesOf(form.type_key))

  // A style just made is called "Untitled style"; the first thing to do with
  // it is to call it something else, so the name is ready to be typed over.
  useEffect(() => {
    if (!naming) return
    nameBox.current?.focus()
    nameBox.current?.select()
  }, [naming])

  // Into the trash with its references, the road every other deletion takes;
  // the toast offers the way back. What is pending goes in first, so a
  // restore brings back the last word.
  const remove = useAppMutation({
    mutationFn: async () => {
      await flush()
      return exists() ? deleteStyleBrick(await held()) : null
    },
    onSuccess: (deletionId) => {
      forget()
      if (deletionId === null) {
        onClose()
        return
      }
      announceDeleted({
        client,
        deletionId,
        // The name it went under: the one typed, unless that one was held
        // back and the stored one is what the trash will show.
        message: t('styles.deleted', { name: problem === null ? form.name.trim() : brick.name }),
        refresh: refresh.style,
      })
      onClose()
    },
  })

  const describe = useAppMutation({
    mutationFn: async () => {
      // Describing reads the stored style: the steer typed a moment ago has
      // to be there before the task reads it.
      await flush()
      return startStyleTask(brick.id, DESCRIBE)
    },
    // The answer lands in its own chat, with the button that keeps it as the
    // description (wish 3034); the drawer opens on it so the person watches
    // it arrive. The style stays open, and takes the description in when it
    // is kept.
    onSuccess: (started) => assistant.open(started.chatId),
  })

  // The style's own words beside what ships for it, open or not.
  const [comparing, setComparing] = useState(false)
  // How far down the style was read, for the way back and the rail (v0.197).
  const kept = useKeptScroll('styles.style')
  // Back as the set or the pack has it (v0.175: a pack's too): one edit,
  // which undo takes back like any other.
  const restore = useAppMutation({
    mutationFn: async () => {
      await flush()
      return restoreStyleBrick(brick.id)
    },
    failure: 'styles.restoreFailed',
    refresh: refresh.style,
    onSuccess: () => setComparing(false),
  })
  // What ships for a changed style now, read beside its own words (v0.175):
  // the set's entry, or the pack's brick from the registries.
  const shipped = useQuery({
    ...queries.styleShipped(brick.id),
    enabled: brick.origin === 'changed',
  })
  const pack = brick.source?.startsWith('pack:') === true
  const packName = pack
    ? sayLabel(
        types
          .find((one) => one.key === brick.type_key)
          ?.families?.find((one) => one.key === brick.family)?.label ??
          brick.source?.slice('pack:'.length),
      )
    : ''

  // A style the space was given by the type it was made of (v1.40).
  const typeId = brick.source?.startsWith('type:') === true ? brick.source.slice(5) : null
  const spaceTypes = useQuery({ ...queries.spaceTypes(), enabled: typeId !== null }).data
  const typeName = spaceTypes?.find((one) => one.id === typeId)?.name ?? '…'
  const cameFrom = () => {
    if (brick.origin !== 'own' && typeId !== null) {
      return t(`styles.originType.${brick.origin}`, { type: typeName })
    }
    if (brick.origin !== 'own' && pack) {
      return t(`styles.originPack.${brick.origin}`, { pack: packName })
    }
    return t(`styles.origin.${brick.origin}`)
  }

  const type = types.find((one) => one.key === form.type_key)
  const form_ = type?.form ?? 'picture'
  // A retired type is offered only to the style already in it.
  const offered = types.filter(
    (one) => livingTypes(types).includes(one) || one.key === form.type_key,
  )
  const families = type?.families ?? []

  const hasReferences = brick.reference_count > 0
  // The profile's describe action, for its words in the preview: the task
  // is read before it is sent, as a work's action is.
  const describeAction = useProfile()
    .config.prompts.filter(isButton)
    .find((action) => action.key === DESCRIBE)
  const [previewing, setPreviewing] = useState(false)

  return (
    <div
      ref={zone}
      // A drag over any part of the open style is a drag onto its references
      // (see StyleReferences), and the outline says so where it can be seen.
      className="flex min-h-0 min-w-0 flex-1 flex-col rounded-lg outline-offset-2 has-data-dropping:outline-2 has-data-dropping:outline-accent has-data-dropping:outline-dashed"
      onKeyDown={(event) => {
        // Escape closes the style, as it closed the dialog it replaces:
        // there is nothing to lose, everything typed is written.
        if (event.key !== 'Escape' || event.defaultPrevented) return
        event.preventDefault()
        onClose()
      }}
    >
      <Pane
        label={form.name.trim() === '' ? t('styles.untitled') : form.name}
        viewportRef={kept}
        bodyClassName="flex flex-col gap-5 p-4"
        head={
          <>
            <Input
              ref={nameBox}
              value={form.name}
              onChange={(event) => edit({ name: event.target.value })}
              placeholder={t('styles.untitled')}
              aria-label={t('styles.name')}
              aria-invalid={problem !== null}
              aria-describedby={problem === null ? undefined : problemId}
              className="min-w-40 flex-1 border-transparent bg-transparent px-1.5 text-sm font-semibold hover:border-line focus:border-line"
            />
            <SaveState
              status={draft.status}
              savingLabel={t('save.saving')}
              savedLabel={t('save.saved')}
            />
            {!unwritten && <BrickToggles brick={brick} withSwitch={false} />}
            <Button
              size="icon-sm"
              variant="danger"
              aria-label={t('styles.delete')}
              title={t('styles.delete')}
              disabled={remove.isPending}
              onClick={() => remove.mutate()}
            >
              <Trash2 aria-hidden />
            </Button>
            <Button
              size="icon-sm"
              variant="icon"
              aria-label={t('styles.close')}
              title={t('styles.close')}
              onClick={onClose}
            >
              <X aria-hidden />
            </Button>
          </>
        }
        foot={
          <SegmentedControl
            aria-label={t('styles.statusLabel')}
            value={form.status}
            onValueChange={(next) => edit({ status: next as StyleBrickStatus }, true)}
          >
            {STATUSES.map((one) => (
              <Segment key={one} value={one}>
                {t(`styles.status.${one}`)}
              </Segment>
            ))}
          </SegmentedControl>
        }
      >
        {/* Said under the name rather than as a failed save: the name is
            held back until it is one the dictionary can take, and the rest
            of the style goes on saving meanwhile. */}
        {problem !== null && (
          <p id={problemId} role="alert" className="text-xs text-bad">
            {problem === 'missing'
              ? t('styles.nameMissing')
              : t('styles.nameTaken', { name: form.name.trim() })}
          </p>
        )}

        <p
          className={cn(
            'flex flex-wrap items-center gap-2 font-mono text-xs',
            ORIGIN_TONE[brick.origin],
          )}
        >
          {cameFrom()}
          {brick.origin === 'changed' && shipped.data?.newer === true && (
            <span className="text-accent">
              {typeId !== null
                ? t('styles.newerInType')
                : pack
                  ? t('styles.newerInPack')
                  : t('styles.newerInSet')}
            </span>
          )}
          {brick.origin === 'changed' && shipped.data != null && (
            <Button
              variant="ghost"
              size="sm"
              aria-expanded={comparing}
              onClick={() => setComparing(!comparing)}
            >
              <GitCompare aria-hidden />
              {t('styles.compare')}
            </Button>
          )}
          {brick.origin === 'changed' && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => restore.mutate()}
              disabled={restore.isPending}
            >
              <RotateCcw aria-hidden />
              {typeId !== null
                ? t('styles.restoreType')
                : pack
                  ? t('styles.restorePack')
                  : t('styles.restore')}
            </Button>
          )}
        </p>
        {comparing && shipped.data != null && (
          <div className="rounded-md bg-soft p-2">
            <BrickDiff
              mine={wordsOfBrick(brick, sayLabel)}
              theirs={wordsOfShipped(shipped.data, sayLabel)}
            />
          </div>
        )}

        {/* Its words first (v0.234): they are what a style is opened for -
            to copy, to correct - and they stood under the pictures and the
            palette, past the fold. A ground or an accent is its colour, and
            its words only say it. */}
        {isColourForm(form_) && (
          <ColoursField
            label={t('styles.colours')}
            help={t('styles.coloursHint')}
            colours={form.colours}
            min={1}
            max={MAX_STOPS}
            gradient
            onChange={(colours, now) => edit({ colours }, now)}
          />
        )}

        <div className="flex flex-col gap-2">
          {/* A phrase is the generator's own words, written into a text as
              they stand: one line, set as it will be read. */}
          <Field
            label={t(WORDS[form_]?.label ?? 'styles.description')}
            help={t(WORDS[form_]?.help ?? 'styles.descriptionHint')}
          >
            <Textarea
              autoResize
              rows={form_ === 'phrase' ? 1 : 6}
              value={form.description}
              onChange={(event) => edit({ description: event.target.value })}
              className={form_ === 'phrase' ? 'font-mono' : 'leading-relaxed'}
            />
          </Field>
          {!isColourForm(form_) && !isWordsForm(form_) && (
            <Button
              variant="soft"
              size="sm"
              className="self-start"
              onClick={() => describe.mutate()}
              disabled={describe.isPending || !hasReferences}
              disabledReason={hasReferences ? undefined : t('styles.describeNeedsReferences')}
            >
              <Sparkles aria-hidden />
              {t('styles.describe')}
            </Button>
          )}
          {describeAction !== undefined && hasReferences && !isWordsForm(form_) && (
            <Button
              variant="icon"
              size="icon-sm"
              className="self-start"
              title={t('assistant.previewTask', { label: sayLabel(describeAction.label) })}
              aria-label={t('assistant.previewTask', { label: sayLabel(describeAction.label) })}
              disabled={describe.isPending}
              onClick={() => setPreviewing(true)}
            >
              <Eye aria-hidden />
            </Button>
          )}
          {previewing && describeAction !== undefined && (
            <TaskPreviewDialog
              open
              onOpenChange={setPreviewing}
              target={{ on: 'style', id: brick.id }}
              action={describeAction}
              // The steer typed a moment ago is what the task reads.
              before={flush}
              onStarted={(started) => {
                setPreviewing(false)
                assistant.open(started.chatId)
              }}
            />
          )}
        </div>

        {/* What it looks like, and what the description is read from. A
            colour is recognised by itself. */}
        {!isColourForm(form_) && !isWordsForm(form_) && (
          <StyleReferences brickId={brick.id} held={held} zone={zone} />
        )}

        {isSampleForm(form_) && (
          <Field label={t('styles.sample')} help={t('styles.sampleHint')}>
            <div className="flex flex-col gap-2">
              <div
                className="flex h-16 items-center justify-center overflow-hidden rounded-md px-3 text-3xl whitespace-nowrap"
                style={sampleGround(form.colours)}
              >
                <span style={sampleStyle(form.sample)}>{t('styles.sampleWord')}</span>
              </div>
              <Input
                value={form.sample}
                onChange={(event) => edit({ sample: event.target.value })}
                className="font-mono text-xs"
              />
            </div>
          </Field>
        )}

        {isSampleForm(form_) && (
          <ColoursField
            label={t('styles.sampleGround')}
            help={t('styles.sampleGroundHint')}
            colours={form.colours}
            min={1}
            max={1}
            onChange={(colours, now) => edit({ colours }, now)}
          />
        )}

        {form_ === 'picture' && (
          <ColoursField
            label={t('styles.palette')}
            help={t('styles.paletteHint')}
            colours={form.colours}
            min={0}
            max={PALETTE}
            onChange={(colours, now) => edit({ colours }, now)}
          />
        )}

        {/* The type decides which question the description answers. A group,
            named by its caption: a row of chips has no one control a label
            could point at. */}
        <FieldGroup label={t('styles.type')} help={hintOf(types, form.type_key)}>
          <ChipGroup
            value={[form.type_key]}
            // A style always has a type: pressing the one that is on leaves
            // the group empty, and that is not a choice to keep.
            onValueChange={([next]) => {
              if (next !== undefined) edit({ type_key: next }, true)
            }}
          >
            {offered.map((one) => {
              const Icon = styleIconOf(one)
              return (
                <Chip key={one.key} value={one.key}>
                  <Icon aria-hidden className="size-3.5" />
                  {sayLabel(one.label)}
                </Chip>
              )
            })}
          </ChipGroup>
        </FieldGroup>

        {families.length > 0 && (
          <FieldGroup label={t('styles.family')}>
            <ChipGroup
              value={form.family === '' ? [] : [form.family]}
              onValueChange={([next]) => edit({ family: next ?? '' }, true)}
            >
              {families.map((one) => (
                <Chip key={one.key} value={one.key}>
                  {sayLabel(one.label)}
                </Chip>
              ))}
            </ChipGroup>
          </FieldGroup>
        )}

        {form_ === 'dressing' && <DressingSlots description={form.description} />}

        {/* What it means, for the person reading it - in the window's
            language, the other languages a shipped brick carries kept as
            they are. Never part of a prompt. */}
        <Field label={t('styles.explanation')} help={t('styles.explanationHint')}>
          <Textarea
            autoResize
            rows={2}
            value={form.explanation}
            placeholder={form.explanation === '' ? sayLabel(form.explanationStored) : undefined}
            onChange={(event) => edit({ explanation: event.target.value })}
          />
        </Field>
        {/* A phrase that says nothing of what it means asks the profile's
            action about phrases for it (v0.132, FR-05 5.4): the answer fills
            what it means, when to take it and its set, where they are empty. */}
        {form_ === 'phrase' &&
          brick.explanation === null &&
          brick.description !== null &&
          explainer.label !== undefined && (
            <Button
              variant="soft"
              size="sm"
              className="self-start"
              disabled={explainer.pending}
              onClick={() =>
                explainer.explain([{ phrase: brick.description ?? brick.name, count: 1 }])
              }
            >
              <Sparkles aria-hidden />
              {t('styles.explainThis')}
            </Button>
          )}

        <Field label={t('styles.when')} help={t('styles.whenHint')}>
          <Textarea
            autoResize
            rows={2}
            value={form.when_to_use}
            onChange={(event) => edit({ when_to_use: event.target.value })}
          />
        </Field>

        {/* What it is found by (v1.0): the one drawer above says where it
            lies, these every other way to reach it. */}
        <FieldGroup label={t('styles.facets.title')} help={t('styles.facets.help')}>
          <FacetBox
            label={t('styles.facets.add')}
            placeholder={t('styles.facets.add')}
            value={form.facets}
            onChange={(facets) => edit({ facets }, true)}
          />
        </FieldGroup>

        {/* What it needs, gives and cannot sit beside in a picture (v0.175):
            words alone are no picture, and have none. */}
        {!isWordsForm(form_) && (
          <ContractField
            value={form.contract}
            onChange={(contract) => edit({ contract }, true)}
            given={given}
          />
        )}

        <Field label={t('styles.hint')} help={t('styles.hintHint')}>
          <Input value={form.hint} onChange={(event) => edit({ hint: event.target.value })} />
        </Field>
      </Pane>
    </div>
  )
}

/** What the words of a brick are called where they are not a description: a
 *  phrase the generator reads, the rules a text is built by. */
const WORDS: Partial<
  Record<
    NonNullable<StyleType['form']>,
    { label: 'styles.phrase' | 'styles.rules'; help: 'styles.phraseHint' | 'styles.rulesHint' }
  >
> = {
  phrase: { label: 'styles.phrase', help: 'styles.phraseHint' },
  rules: { label: 'styles.rules', help: 'styles.rulesHint' },
}

/** The type's own instruction, shown under the picker: it is what the
    description will be held to, so it belongs where it is being chosen. */
function hintOf(types: StyleType[], key: string): string | undefined {
  const hint = types.find((one) => one.key === key)?.hint
  return hint === undefined || hint === null ? undefined : sayLabel(hint)
}

/**
 * The slots a dressing's description asks for, each marked by where its
 * words will come from: the channel's card has them, or the work's captions
 * will - and a slot nobody fills drops out with its phrase.
 */
function DressingSlots({ description }: { description: string }) {
  const { t } = useTranslation()
  const channel = useQuery(queries.styleSlots())
  const slots = slotsOf(description)
  const filled = (slot: string) => (channel.data?.[slot] ?? []).length > 0
  return (
    <FieldGroup label={t('styles.slots')} help={t('styles.slotsHint')}>
      {slots.length === 0 ? (
        <p className="text-sm text-faint">{t('styles.noSlots')}</p>
      ) : (
        <div className="flex flex-wrap gap-1.5">
          {slots.map((slot) => (
            <Chip
              key={slot}
              variant={filled(slot) ? 'info' : 'dashed'}
              title={filled(slot) ? t('styles.slotFromChannel') : t('styles.slotFromWork')}
              className="font-mono"
            >
              {`{${slot}}`}
            </Chip>
          ))}
        </div>
      )}
    </FieldGroup>
  )
}
