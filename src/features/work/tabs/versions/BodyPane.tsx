import {
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import {
  BookOpen,
  Copy,
  Eye,
  Maximize2,
  MicVocal,
  Minimize2,
  PenLine,
  RemoveFormatting,
} from 'lucide-react'
import { cleanText } from '@/lib/api/register'
import type { Composition, StressNote, TextCheck } from '@/lib/api/types'
import { PHRASE_MARK, insertPhrase, phraseAt, replaceUnknown } from '@/lib/phrases'
import { isTypingTarget } from '@/components/ui/shortcut'
import { queries } from '@/lib/query/queries'
import { strictnessStatus, termMark } from '@/lib/register'
import {
  answerEach,
  answerAll,
  carryCaret,
  stressMark,
  toggleStress,
  vowelAt,
  vowelNear,
  withAccents,
  type Replaced,
} from '@/lib/stress'
import { say } from '@/lib/toast'
import { useTextCheck } from '@/lib/useTextCheck'
import type { useBodyEditing } from '@/lib/useBodyEditing'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { MarkedTextarea, type Mark } from '@/components/ui/marked-text'
import { SaveState } from '@/components/ui/save-state'
import { Skeleton } from '@/components/ui/skeleton'
import { StatusDot } from '@/components/ui/status-dot'
import { CompareColumn } from '@/features/work/tabs/versions/CompareColumn'
import { ReadingText } from '@/features/work/tabs/versions/ReadingText'
import { StressStrip } from '@/features/work/tabs/versions/StressStrip'
import { ChecksBar, type Check } from '@/features/work/tabs/versions/ChecksBar'
import { DictionaryPanel } from '@/features/work/tabs/versions/DictionaryPanel'
import { PhraseStrip } from '@/features/work/tabs/versions/PhraseStrip'
import { PhraseTip } from '@/features/work/tabs/versions/PhraseTip'
import { TextScroll } from '@/components/TextScroll'
import { CHANGED_LINE, REPEAT_TINTS, textMetrics } from '@/features/work/tabs/versions/metrics'
import { charUnderPointer, revealIndex } from '@/features/work/tabs/versions/pointer'
import { useShowStresses } from '@/features/work/tabs/versions/stressView'
import { useLineDiff } from '@/features/work/tabs/versions/useLineDiff'

/**
 * How a body is shown: read, or typed into.
 *
 * `view` draws it the way its role reads - a monospace column for lyrics,
 * rendered markdown for a review. `edit` is the same text in a box, saving
 * itself into the version of the sitting. Comparing is not a third way of
 * reading but a second column beside either, so a rewrite keeps the original
 * in view.
 */
export type Reading = 'view' | 'edit'

interface Props {
  /** What the text's scroller is called, for a reader. */
  label: string
  /** The left of the bar: which version this is. */
  who: ReactNode
  /** What acts on this version, between who it is and the ways of reading
   *  it: the comparison, making it current, the profile's actions. */
  tools?: ReactNode
  markdown: boolean
  /** Null while it loads. */
  body: string | null
  reading: Reading
  onReading: (mode: Reading) => void
  /** The version standing beside this one, when one was picked. */
  against?: { label: string; body: string; onClose: () => void } | null
  /** The version this one is compared with by default - the one it was
   *  written from, or the revision below it (`lib/history`). While nothing
   *  stands beside the text, the lines changed since it are marked in the
   *  margin, and one press puts it beside the text. */
  previous?: { label: string; body: string; onCompare: () => void } | null
  /** Whether the text is checked: its repeated words marked while it is
   *  written, the register's terms marked always. */
  repeats?: boolean
  /** Whether the text is sung - its role says (`VersionRole.sung`). A sung
   *  text is checked for its stresses too, takes the stress gesture, and can
   *  be copied without the singer's marks (ADR 0053). */
  sung?: boolean
  /** The composition the text is written by, when its role is one a
   *  composition writes (v0.94): the text is read against the dictionary -
   *  its phrases marked with what they mean, the unknown ones offered to
   *  it - and the dictionary stands beside it to write from. */
  composition?: Composition | null
  /** The version's work and role, which the check reads the text by. */
  about?: { workId: string; role: string } | null
  editing: ReturnType<typeof useBodyEditing>
  /** Whether it is over the whole window rather than on the card. */
  staged: boolean
  onStage: (staged: boolean) => void
}

/**
 * One version's body in a panel: the mockup's `.edcol` - a bar across the
 * top (`.edbar`: who and when in mono on the left, what acts on it on the
 * right) and the text under it (`.lyrics`), scrolling on its own.
 *
 * Reading is the default and stays reading: a click selects, a drag selects
 * a line to copy. Writing starts when it is asked for - the pencil, or `E`
 * (or Enter on the text) - and it starts right here, in the panel, not over
 * the window. Escape puts the pen down again. The stage is its own button,
 * for reading or writing with nothing else in view.
 */
export function BodyPane({
  label,
  who,
  tools,
  markdown,
  body,
  reading,
  onReading,
  against = null,
  previous = null,
  repeats = false,
  sung = false,
  composition = null,
  about = null,
  editing,
  staged,
  onStage,
}: Props) {
  const { t } = useTranslation()
  const metrics = textMetrics(markdown, sung)

  // What is on the left right now: the text being typed, or the body as it
  // is on disk. The comparison and the check are read off this, so both
  // follow the keystrokes.
  const text = reading === 'edit' ? editing.text : (body ?? '')
  const diff = useLineDiff(against?.body ?? null, text)
  // What changed since the predecessor, drawn quietly while nothing stands
  // beside the text: a bar in the margin of each line that is new since it.
  // The comparison, once open, says it louder and this steps aside. A
  // markdown body read is drawn by the renderer, where no line can be
  // marked; written, it is plain text and is marked like any other.
  const since = useLineDiff(against === null ? (previous?.body ?? null) : null, text)
  const added = useMemo(
    () =>
      against !== null
        ? diff.added
        : since.added.map((mark) => ({ line: mark.line, className: CHANGED_LINE })),
    [against, diff.added, since.added],
  )
  // A markdown body is drawn by the renderer, where an offset into the text
  // names no letter on screen: it is not marked (ADR 0044) - nor is a stress
  // on it, which would have no letter to sit over either.
  const singing = sung && !markdown
  const { check, current } = useTextCheck(
    (repeats || composition !== null) && body !== null && !markdown ? text : null,
    singing,
    about,
  )
  // The dictionary beside the text, for a text written out of it.
  const [dictionaryShown, setDictionaryShown] = useState(false)
  // The phrase under the pointer while the text is read, with where it is.
  const [hovered, setHovered] = useState<{ index: number; box: DOMRect } | null>(null)
  const [accents, setAccents] = useShowStresses()
  const marks = useMemo(() => {
    if (!current || check === undefined) return []
    const runs = marksOf(check, reading === 'edit', accents)
    return singing && accents ? withAccents(runs, check.accents, text) : runs
  }, [check, current, reading, singing, accents, text])

  // The editor, for the edits made to it from outside the keyboard: the
  // stress gesture, an answer chosen in the strip. A controlled textarea
  // whose value is replaced puts its caret at the end, so where the caret
  // belongs is held here and put back once the new text is on screen.
  const box = useRef<HTMLTextAreaElement>(null)
  const placing = useRef<{ start: number; end: number } | null>(null)
  useLayoutEffect(() => {
    const field = box.current
    const pending = placing.current
    if (field === null || pending === null) return
    placing.current = null
    field.setSelectionRange(pending.start, pending.end)
    revealIndex(field, field.value, pending.start)
  }, [editing.text, reading])

  // When the text being read takes the focus: after the pen is put down by
  // the keyboard, so the next `E` lands where the last Escape did, and on
  // arriving on the stage, where the button that brought it there is gone.
  // A pen put down with the pointer leaves the focus where the pointer is.
  // The pane mounts anew on the stage, so `staged` at mount is the arrival.
  const returning = useRef(staged)
  const takeFocus = (node: HTMLDivElement | null) => {
    if (node === null || !returning.current) return
    returning.current = false
    node.focus()
  }

  // Which of the two texts side by side the pointer was last pressed in. A
  // selection belongs to the column it began in: the other is held out of it
  // (`.unselectable`), so a drag that strays over the edge takes nothing of
  // the neighbour (v0.265).
  const [pressed, setPressed] = useState<'text' | 'against' | null>(null)

  const write = () => onReading('edit')

  // A phrase of the dictionary, into the text at the caret - or at its end,
  // when the text was being read: the pen is picked up for it.
  const pickPhrase = (phrase: string) => {
    const field = box.current
    const caret = reading === 'edit' && field !== null ? field.selectionStart : editing.text.length
    const next = insertPhrase(editing.text, caret, phrase, composition?.separator ?? ', ')
    placing.current = { start: next.caret, end: next.caret }
    editing.setText(next.text)
    if (reading !== 'edit') write()
  }
  const read = () => {
    void editing.flush()
    onReading('view')
  }

  // The stress on one vowel put on or taken off (ADR 0053), the caret kept
  // beside the letter it was at.
  const stressAt = (at: number | null, caret: number) => {
    if (at === null) return
    const edited = toggleStress(editing.text, at, caret)
    if (edited === null) return
    placing.current = { start: edited.caret, end: edited.caret }
    editing.setText(edited.text)
  }

  // Alt and a click on a vowel. The click has already put the caret beside
  // the letter; the mirror says which side of it the pointer was on, and
  // where it cannot be measured the vowel before the caret is taken first.
  const onStressClick = (event: MouseEvent<HTMLTextAreaElement>) => {
    if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const field = event.currentTarget
    const caret = field.selectionStart
    if (caret !== field.selectionEnd) return
    const hit = charUnderPointer(field, editing.text, caret, event.clientX, event.clientY)
    stressAt(
      hit === null
        ? (vowelAt(editing.text, caret - 1) ?? vowelAt(editing.text, caret))
        : vowelAt(editing.text, hit),
      caret,
    )
  }

  // The text rewritten from a strip. In the editor, as if typed, the
  // caret carried over what changed before it. While reading, saved the way
  // the editor saves - into the revision of the sitting - and reading stays
  // reading, as it does for every press on the text that is not the pencil.
  const rewrite = (next: string, replaced: readonly Replaced[]) => {
    if (reading === 'edit') {
      const field = box.current
      if (field !== null) {
        const caret = carryCaret(field.selectionStart, replaced)
        placing.current = { start: caret, end: caret }
      }
      editing.setText(next)
      return
    }
    editing.setText(next)
    void editing.flush()
  }

  const answerNotes = (notes: readonly StressNote[], option: string) => {
    const { text: next, replaced } = answerEach(text, notes, () => option)
    if (replaced.length > 0) rewrite(next, replaced)
  }

  const answerEvery = () => {
    if (check === undefined) return
    const { text: next, replaced } = answerAll(text, check.stress)
    if (replaced.length > 0) rewrite(next, replaced)
  }

  // The word a note is about, selected in the editor - opened for it while
  // the text is read - so the vowel to mark is right there.
  const find = (note: StressNote) => {
    placing.current = { start: note.start, end: note.end }
    const field = box.current
    if (reading === 'edit' && field !== null) {
      placing.current = null
      field.setSelectionRange(note.start, note.end)
      revealIndex(field, field.value, note.start)
      return
    }
    write()
  }

  // `E`, anywhere in the panel but a field, starts writing; so does Enter,
  // on the text rather than on a button (where Enter presses the button).
  // By the key's place rather than its letter, so it is the same key on a
  // Cyrillic layout, where that key types `у`.
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (reading !== 'view' || body === null || event.defaultPrevented) return
    if (event.ctrlKey || event.metaKey || event.altKey || isTypingTarget(event.target)) return
    const onControl =
      event.target instanceof Element &&
      event.target.closest('button, a, [role="menuitem"]') !== null
    if (event.code === 'KeyE' || (event.key === 'Enter' && !onControl)) {
      event.preventDefault()
      write()
    }
  }

  const content =
    body === null ? (
      <div className="px-5.5 py-4">
        <Skeleton className="h-32 w-full" />
      </div>
    ) : reading === 'edit' ? (
      <MarkedTextarea
        ref={box}
        autoFocus
        value={editing.text}
        onChange={editing.setText}
        onBlur={() => void editing.flush()}
        onClick={singing ? onStressClick : undefined}
        onKeyDown={(event) => {
          // The key everyone presses anyway. The text is already saving
          // itself; this writes it now rather than after the pause.
          if ((event.ctrlKey || event.metaKey) && event.key === 's') {
            event.preventDefault()
            void editing.flush()
          }
          // Alt+' puts the stress on the word at the caret, on the vowel just
          // typed (ADR 0053). By the key's place rather than its character:
          // on a Cyrillic layout that key types "э". Alt alone types nothing
          // on Windows, and AltGr arrives as Ctrl+Alt, which this leaves be.
          if (
            singing &&
            event.altKey &&
            !event.ctrlKey &&
            !event.metaKey &&
            !event.shiftKey &&
            event.code === 'Quote'
          ) {
            event.preventDefault()
            const caret = event.currentTarget.selectionEnd
            stressAt(vowelNear(editing.text, caret), caret)
          }
          // Escape puts the pen down, the way it leaves every editor here -
          // and only that: a stage around the text is the next press.
          if (event.key === 'Escape') {
            event.preventDefault()
            event.stopPropagation()
            returning.current = true
            read()
          }
        }}
        aria-label={t('versions.edit')}
        marks={marks}
        lineMarks={added}
        className={cn('block w-full', metrics)}
      />
    ) : (
      // A phrase is explained where it stands: the pointer over one names
      // it, and the tip says what it is and what it does.
      <div
        onMouseOver={(event) => {
          const index = phraseAt(event.target, check)
          const mark = event.target instanceof Element ? event.target.closest('mark') : null
          setHovered(
            index === null || mark === null ? null : { index, box: mark.getBoundingClientRect() },
          )
        }}
        onMouseLeave={() => setHovered(null)}
      >
        <ReadingText
          ref={takeFocus}
          body={body}
          markdown={markdown}
          added={added}
          marks={marks}
          metrics={metrics}
        />
      </div>
    )

  // What the register says of this text, read or written: the spent terms it
  // takes, strictest first. What the dictionary says of a text written out
  // of it (v0.94). What a sung text says about its stresses: the words the
  // singer may get wrong, each with its answers. And while it is written,
  // the words it leans on. A check that found nothing is not offered.
  const checks: Check[] = []
  if (check !== undefined && check.terms.length > 0) {
    checks.push({
      key: 'register',
      label: t('register.inText'),
      count: check.terms.length,
      body: <RegisterStrip check={check} />,
    })
  }
  if (
    composition !== null &&
    check !== undefined &&
    check.phrases.length + check.unknown.length > 0
  ) {
    checks.push({
      key: 'phrases',
      label: t('phrases.inText'),
      count: check.phrases.length + check.unknown.length,
      body: (
        <PhraseStrip
          check={check}
          composition={composition}
          onReplace={(unknown, phrase) => {
            if (!current) return
            const { text: next, replaced } = replaceUnknown(text, check, unknown, phrase)
            if (replaced.length > 0) rewrite(next, replaced)
          }}
        />
      ),
    })
  }
  if (singing && check !== undefined && check.stress.length > 0) {
    checks.push({
      key: 'stress',
      label: t('versions.stress.title'),
      count: check.stress.length,
      body: (
        <StressStrip
          notes={check.stress}
          onAnswer={answerNotes}
          onAnswerAll={answerEvery}
          onFind={find}
          returnTo={box}
        />
      ),
    })
  }
  if (reading === 'edit' && check !== undefined && check.repeats.length > 0) {
    checks.push({
      key: 'repeats',
      label: t('versions.repeats'),
      count: check.repeats.length,
      body: (
        <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-line px-3 py-1.5 text-xs text-dim">
          {check.repeats.map((group, index) => (
            <span
              key={group.stem}
              className={cn('rounded-sm px-1.5 py-px', `repeat-${index % REPEAT_TINTS}`)}
            >
              {group.word} ×{group.count}
            </span>
          ))}
        </div>
      ),
    })
  }

  const modes: { mode: Reading; icon: typeof Eye; label: string }[] = [
    { mode: 'view', icon: Eye, label: t('versions.view') },
    { mode: 'edit', icon: PenLine, label: t('versions.edit') },
  ]

  return (
    <section
      onKeyDown={onKeyDown}
      // A container, so the bar can say its words at the width it is given
      // rather than at the window's: beside a review the pane is half as wide,
      // and the named buttons fold to their marks there (`@max-2xl`).
      className="@container flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden ring-in rounded-lg border border-line bg-raise"
    >
      {/* Who and when take what the buttons leave, down to a floor; below it
          the buttons wrap under them, flush right, rather than being cut off
          at the pane's edge. The floor is low (v0.199): the name truncates
          before the buttons leave their row. */}
      <div className="flex shrink-0 flex-wrap items-center justify-end gap-x-1.5 gap-y-1 border-b border-line px-2.5 py-1.5">
        <div className="flex min-w-0 grow basis-24 items-center gap-2">
          {who}
          <SaveState
            savingLabel={t('save.saving')}
            savedLabel={t('save.saved')}
            status={editing.status}
            className="shrink-0"
          />
        </div>
        {/* How far this text moved from the one it is compared with by
            default - the count the margin marks - and the way to see it side
            by side. An item of the row itself rather than of who and when
            (v0.204): inside them it kept its width in a box allowed to be
            narrower, and at 1200 px it ran into "Compare with v3" beside it,
            its own words cut to "+0 −0 s…". Here the row wraps before it. */}
        {previous !== null && since.counts !== null && (
          <Button
            variant="ghost"
            size="xs"
            className="shrink-0 font-mono"
            title={t('versions.sinceHint', { name: previous.label })}
            onClick={previous.onCompare}
          >
            <span className="text-good">+{since.counts.added}</span>
            <span className="text-bad">−{since.counts.removed}</span>
            <span className="text-faint">{t('versions.since', { name: previous.label })}</span>
          </Button>
        )}
        {tools}
        <span aria-hidden className="mx-0.5 h-4 w-px shrink-0 bg-line" />
        {modes.map(({ mode, icon: Icon, label: name }) => (
          <Button
            key={mode}
            variant={reading === mode ? 'soft' : 'icon'}
            size="icon-sm"
            aria-pressed={reading === mode}
            title={name}
            aria-label={name}
            disabled={body === null}
            onClick={() => (mode === 'edit' ? write() : read())}
          >
            <Icon aria-hidden />
          </Button>
        ))}
        {/* The dictionary beside a text written out of it: phrases to put in
            at the caret, each with what it does. */}
        {composition !== null && (
          <Button
            variant={dictionaryShown ? 'soft' : 'icon'}
            size="icon-sm"
            aria-pressed={dictionaryShown}
            title={t('phrases.dictionary')}
            aria-label={t('phrases.dictionary')}
            disabled={body === null}
            onClick={() => setDictionaryShown((on) => !on)}
          >
            <BookOpen aria-hidden />
          </Button>
        )}
        {/* The stresses drawn over a sung text, to read it the way the
            singer will: an accent over every stressed vowel, the marked ones
            and the ones the dictionary is sure of. Drawn, never written in. */}
        {singing && (
          <Button
            variant={accents ? 'soft' : 'icon'}
            size="icon-sm"
            aria-pressed={accents}
            title={t('versions.stress.show')}
            aria-label={t('versions.stress.show')}
            disabled={body === null}
            onClick={() => setAccents(!accents)}
          >
            <MicVocal aria-hidden />
          </Button>
        )}
        {/* The body, on the clipboard. A style prompt exists to be pasted
            into something else, and this is one press where selecting it
            all is three. */}
        <Button
          variant="icon"
          size="icon-sm"
          title={t('versions.copyBody')}
          aria-label={t('versions.copyBody')}
          disabled={body === null || body === ''}
          onClick={() => {
            if (body === null) return
            // The tick only once the clipboard confirms, the rule from
            // v0.28: saying a copy succeeded when it did not is worse than
            // saying nothing.
            navigator.clipboard.writeText(body).then(
              () => say.ok(t('versions.bodyCopied')),
              (cause: unknown) => say.failedTo(t('versions.copyBody'), cause),
            )
          }}
        >
          <Copy aria-hidden />
        </Button>
        {/* A sung text as the public reads it: the capitals that mark a
            stress lowered, the acutes dropped, the owner's respellings put
            back - by the backend, with the same reading of a mark the check
            uses (ADR 0053). The text on screen, which while it is written is
            a pause ahead of the one on disk. */}
        {singing && (
          <Button
            variant="icon"
            size="icon-sm"
            title={t('versions.stress.copyClean')}
            aria-label={t('versions.stress.copyClean')}
            disabled={body === null || text === ''}
            onClick={() => {
              // The tick only once the clipboard confirms, as for the copy
              // beside it.
              cleanText(text)
                .then((clean) => navigator.clipboard.writeText(clean))
                .then(
                  () => say.ok(t('versions.stress.cleanCopied')),
                  (cause: unknown) => say.failedTo(t('versions.stress.copyClean'), cause),
                )
            }}
          >
            <RemoveFormatting aria-hidden />
          </Button>
        )}
        <Button
          variant={staged ? 'soft' : 'icon'}
          size="icon-sm"
          aria-pressed={staged}
          title={staged ? t('versions.collapse') : t('versions.expand')}
          aria-label={staged ? t('versions.collapse') : t('versions.expand')}
          onClick={() => onStage(!staged)}
        >
          {staged ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
        </Button>
      </div>

      {/* What the checks found, on one line: each opened by a press, the
          choice kept (v0.199). */}
      <ChecksBar checks={checks} />

      {/* One scroller for both columns, so the two texts move together. The
          dictionary stands outside it, scrolling on its own. */}
      <div className="flex min-h-0 min-w-0 flex-1">
        <TextScroll label={label}>
          <div
            className="flex min-w-0 flex-1"
            onMouseDownCapture={(event) => {
              if (against === null || !(event.target instanceof Element)) return
              setPressed(event.target.closest('aside') === null ? 'text' : 'against')
            }}
          >
            <div
              className={cn(
                'flex min-w-0 flex-1 flex-col *:flex-1',
                against !== null && pressed === 'against' && 'unselectable',
              )}
            >
              {content}
            </div>
            {against !== null && (
              <CompareColumn
                className={cn(pressed === 'text' && 'unselectable')}
                label={against.label}
                body={against.body}
                removed={diff.removed}
                counts={diff.counts}
                metrics={metrics}
                onClose={against.onClose}
              />
            )}
          </div>
        </TextScroll>
        {composition !== null && dictionaryShown && (
          <DictionaryPanel composition={composition} onPick={pickPhrase} />
        )}
      </div>
      {reading === 'view' && hovered !== null && check?.phrases[hovered.index] !== undefined && (
        <PhraseTip hit={check.phrases[hovered.index]!} box={hovered.box} />
      )}
    </section>
  )
}

/**
 * The runs of a checked text as marks: a repeated word tinted while the text
 * is written, a term of the register marked by its strictness always, and in
 * a sung text a word the singer may get wrong marked by what is wrong with it
 * (ADR 0053). The backend cut the runs so that one never sits inside another.
 *
 * A homograph is marked only while the stresses are shown. There are about
 * ten in a song, nearly all read right, and a line under each would hide the
 * missing ё and the stress against the dictionary - one a song, and almost
 * always a mistake - which are marked always.
 */
function marksOf(check: TextCheck, writing: boolean, stresses: boolean): Mark[] {
  const out: Mark[] = []
  for (const mark of check.marks) {
    const tint =
      writing && mark.repeat !== undefined ? `repeat-${mark.repeat % REPEAT_TINTS}` : undefined
    const hit = mark.term === undefined ? undefined : check.terms[mark.term]
    const term = hit === undefined ? undefined : termMark(hit.strictness)
    const note = mark.stress === undefined ? undefined : check.stress[mark.stress]
    const stress =
      note === undefined || (note.kind === 'homograph' && !stresses)
        ? undefined
        : stressMark(note.kind)
    // A phrase of the dictionary, numbered so the pointer over it finds it
    // (`phraseAt`); a tag it does not know, dotted.
    const phrase =
      mark.phrase === undefined ? undefined : `${PHRASE_MARK} phrase-${String(mark.phrase)}`
    const unknown = mark.unknown === undefined ? undefined : 'phrase-unknown'
    if (
      tint === undefined &&
      term === undefined &&
      stress === undefined &&
      phrase === undefined &&
      unknown === undefined
    )
      continue
    out.push({
      start: mark.start,
      end: mark.end,
      className: cn(tint, term, stress, phrase, unknown),
    })
  }
  return out
}

/**
 * The register under a version's toolbar (ADR 0044): each spent term the
 * text takes, how often, and in how many works it already stands - one press
 * away from its entry. The count of works is the register's own, read off
 * the works' texts now.
 */
function RegisterStrip({ check }: { check: TextCheck }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const terms = useQuery(queries.terms())
  const uses = useMemo(
    () => new Map((terms.data ?? []).map((entry) => [entry.id, entry.uses])),
    [terms.data],
  )

  return (
    <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-line px-3 py-1.5 text-xs text-dim">
      {check.terms.map((hit) => {
        const works = uses.get(hit.term_id)
        return (
          <Button
            key={hit.term_id}
            variant="ghost"
            size="xs"
            title={t('register.chip', { word: hit.word, count: hit.count, uses: works ?? '…' })}
            onClick={() => void navigate(`/register/${hit.term_id}`)}
          >
            <StatusDot
              size="sm"
              status={strictnessStatus(hit.strictness)}
              label={t(`register.strictnesses.${hit.strictness}`)}
            />
            <span>{hit.word}</span>
            <span className="tabular-nums">×{hit.count}</span>
            {works !== undefined && <span className="text-faint tabular-nums">· {works}</span>}
          </Button>
        )
      })}
    </div>
  )
}
