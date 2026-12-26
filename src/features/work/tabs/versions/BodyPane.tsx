import {
  useCallback,
  useEffect,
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
  Blocks,
  ChevronLeft,
  ChevronRight,
  Copy,
  Eye,
  Highlighter,
  ListOrdered,
  Maximize2,
  MessageSquare,
  MicVocal,
  Minimize2,
  PenLine,
  RemoveFormatting,
  Repeat,
  SlidersHorizontal,
  Volume2,
  X,
} from 'lucide-react'
import { cleanText } from '@/lib/api/register'
import type { Composition, LineRun, StressNote, TextCheck } from '@/lib/api/types'
import { PHRASE_MARK, phraseAt, replaceUnknown } from '@/lib/phrases'
import { useCommands } from '@/components/ui/commands'
import { isTypingTarget } from '@/components/ui/shortcut'
import { queries } from '@/lib/query/queries'
import { gatheredPath, strictnessStatus, termMark } from '@/lib/register'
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
import {
  ColumnHead,
  CompareColumn,
  DifferenceSteps,
} from '@/features/work/tabs/versions/CompareColumn'
import { ReadingText } from '@/features/work/tabs/versions/ReadingText'
import { StressStrip } from '@/features/work/tabs/versions/StressStrip'
import {
  BarTail,
  useBarRoom,
  useNoMargin,
  type BarItem,
} from '@/features/work/tabs/versions/BarTail'
import {
  CheckButtons,
  CheckMenu,
  CheckStrips,
  useOpenChecks,
  type Check,
} from '@/features/work/tabs/versions/ChecksBar'
import { LinesBar } from '@/features/work/tabs/versions/LinesBar'
import {
  LostNotes,
  MarginNotes,
  NOTED_LINE,
  NOTING_LINE,
  NotesUnder,
  openNotes,
  type MarginOf,
} from '@/features/work/tabs/versions/MarginNotes'
import { PhraseStrip } from '@/features/work/tabs/versions/PhraseStrip'
import { PhraseTip } from '@/features/work/tabs/versions/PhraseTip'
import { placesOf, RepeatStrip, type Walk } from '@/features/work/tabs/versions/RepeatStrip'
import { linesOff, SyllableGutter, SyllableStrip } from '@/features/work/tabs/versions/Syllables'
import { GatheredDot } from '@/features/register/GatheredWords'
import { NewTermDialog } from '@/features/register/NewTermDialog'
import { ToCanonButton } from '@/features/canon/ToCanonButton'
import { TextScroll } from '@/components/TextScroll'
import {
  CHANGED_LINE,
  framed,
  REPEAT_TINTS,
  textMetrics,
} from '@/features/work/tabs/versions/metrics'
import { charUnderPointer, revealIndex } from '@/features/work/tabs/versions/pointer'
import { SpeechBar } from '@/features/work/tabs/versions/SpeechBar'
import { canSpeak } from '@/features/work/tabs/versions/useReadAloud'
import { linesOf, useLineBoxes } from '@/features/work/tabs/versions/lineBoxes'
import { usePickedLines } from '@/features/work/tabs/versions/pickedLines'
import { useDifferences } from '@/features/work/tabs/versions/useDifferences'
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
  /** The version standing beside this one, when one was picked, and what
   *  this one is called over its own column. */
  against?: {
    id: string
    number: string
    label: string
    body: string
    here: { number: string; label: string }
    /** What can be done with the two texts, over the other one. */
    tools?: ReactNode
    onClose: () => void
  } | null
  /** The version this one is compared with by default - the one it was
   *  written from, or the revision below it (`lib/history`). While nothing
   *  stands beside the text, the lines changed since it are marked in the
   *  margin, and one press puts it beside the text. */
  previous?: { label: string; body: string; onCompare: () => void } | null
  /** Whether the text is checked: its repeated words, the register's terms.
   *  A text that is, is also one whose lines are noted at, entered in the
   *  register and handed to the canon; what is written about a text is not. */
  repeats?: boolean
  /** What stands beside the text, to be chosen (`BesideControl`). */
  beside?: ReactNode
  /** What can be done about the text, under it. */
  foot?: ReactNode
  /** Put the pane away, for one that stands beside another. */
  onClose?: () => void
  /** The version the text is of, whose margin holds notes (ADR 0195). */
  margin?: MarginOf | null
  /** Whether the text is sung - its role says (`VersionRole.sung`). A sung
   *  text is checked for its stresses too, takes the stress gesture, and can
   *  be copied without the singer's marks (ADR 0053). */
  sung?: boolean
  /** The composition the text is written by, when its role is one a
   *  composition writes (v0.94): the text is read against the dictionary -
   *  its phrases marked with what they mean, the unknown ones offered to
   *  it. */
  composition?: Composition | null
  /** The version's work and role, which the check reads the text by. */
  about?: { workId: string; role: string } | null
  /** Opens the text in the style editor, for one built of phrases. */
  onBuild?: () => void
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
  beside: besideControl,
  foot,
  onClose,
  margin = null,
  sung = false,
  composition = null,
  about = null,
  onBuild,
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
  const pane = useRef<HTMLElement>(null)
  const column = useRef<HTMLDivElement>(null)
  const scroller = useRef<HTMLDivElement>(null)
  const differing = useDifferences({
    places: diff.places,
    pair: against === null || body === null ? null : `${against.id}/${editing.opened ?? ''}`,
    scroller,
    column,
  })
  const { place } = differing
  const added = useMemo(
    () =>
      against !== null
        ? framed(diff.added, place?.after)
        : since.added.map((mark) => ({ line: mark.line, className: CHANGED_LINE })),
    [against, diff.added, since.added, place],
  )
  const gone = useMemo(() => framed(diff.removed, place?.before), [diff.removed, place])
  // A markdown body is drawn by the renderer, where an offset into the text
  // names no letter on screen: it is not marked (ADR 0044) - nor is a stress
  // on it, which would have no letter to sit over either.
  const singing = sung && !markdown
  const { check, current } = useTextCheck(
    (repeats || composition !== null) && body !== null && !markdown ? text : null,
    singing,
    about,
  )
  // The phrase under the pointer while the text is read, with where it is.
  const [hovered, setHovered] = useState<{ index: number; box: DOMRect } | null>(null)
  const open = useOpenChecks()
  // The stresses drawn over a sung text, to read it the way the singer will:
  // an accent over every stressed vowel, the marked ones and the ones the
  // dictionary is sure of. Drawn, never written in - and drawn with the
  // questions about them, which are about the same letters (v1.38).
  const accents = singing && open.isOpen('stress')
  // Repeated words are tinted while the text is written, and read with them
  // open; the one being walked through is outlined where it is.
  const tinted = reading === 'edit' || open.isOpen('repeats')
  const [walk, setWalk] = useState<Walk | null>(null)
  const marks = useMemo(() => {
    if (!current || check === undefined) return []
    const at = walk === null ? undefined : placesOf(check, walk.stem)[walk.place]?.start
    const runs = marksOf(check, tinted, accents, at)
    return accents ? withAccents(runs, check.accents, text) : runs
  }, [check, current, tinted, accents, text, walk])

  // The column the text is drawn in, the box it scrolls in, and where each of
  // its lines stands: what the notes, the syllables and the bar over selected
  // lines are placed by.
  const noMargin = useNoMargin(pane)
  const noted = margin !== null && repeats && !markdown
  const notes = useQuery({ ...queries.marginNotes(margin?.versionId ?? ''), enabled: noted })
  const { placed, lost } = useMemo(() => openNotes(notes.data ?? []), [notes.data])
  const [noting, setNoting] = useState<{ of: string; at: LineRun } | null>(null)
  // A note begun on one version is not written on the next one opened.
  const writing = noting !== null && noting.of === margin?.versionId ? noting.at : null
  const shown = open.isOpen('notes')
  // In a pane with no room for a margin they are listed under the text.
  const under = noMargin && shown
  const beside = against === null && (writing !== null || (shown && !under && placed.length > 0))
  const counted = singing && current && open.isOpen('syllables')
  const picked = usePickedLines(column, text)
  const boxes = useLineBoxes(column, text, beside || counted || picked !== null)
  const [term, setTerm] = useState<string | null>(null)
  // The text being read aloud: from which line, and the one being said. It
  // ends with the version: another one opened is not what was being heard.
  const [aloud, setAloud] = useState<{ of: string; from: number; begun: number } | null>(null)
  const [spoken, setSpoken] = useState<number | null>(null)
  const heard = aloud !== null && aloud.of === label ? aloud : null
  const speak = (from: number) => {
    setAloud({ of: label, from, begun: (aloud?.begun ?? 0) + 1 })
  }
  const speaking = heard === null ? null : spoken
  const unsung = useMemo(
    () => check?.syllables.flatMap(({ count }, line) => (count === null ? [line] : [])),
    [check],
  )
  useEffect(() => {
    if (speaking === null) return
    const line = column.current?.querySelector(`[data-line="${String(speaking)}"]`)
    line?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  }, [speaking])
  const note = () => {
    if (margin === null || picked === null || picked.writing) return
    setNoting({ of: margin.versionId, at: { from: picked.from, to: picked.to } })
    document.getSelection()?.removeAllRanges()
  }

  // The lines something is said about, with the bars of the notes at them.
  const lineMarks = useMemo(() => {
    const bars = new Map<number, string>()
    const bar = (at: LineRun, className: string) => {
      for (let line = at.from; line <= at.to; line += 1) bars.set(line, className)
    }
    if (shown) for (const one of placed) bar(one.at, NOTED_LINE)
    if (writing !== null) bar(writing, NOTING_LINE)
    const lines = new Map(added.map((mark) => [mark.line, mark.className]))
    for (const [line, className] of bars) lines.set(line, cn(lines.get(line), className))
    if (speaking !== null) lines.set(speaking, cn(lines.get(speaking), 'bg-accent-soft'))
    return [...lines].map(([line, className]) => ({ line, className }))
  }, [added, placed, writing, shown, speaking])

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

  // A place in the text brought into view: selected where it is being written,
  // the line itself where it is read.
  const reveal = useCallback(
    (start: number, end: number) => {
      const field = box.current
      if (reading === 'edit' && field !== null) {
        field.setSelectionRange(start, end)
        revealIndex(field, field.value, start)
        return
      }
      const line = column.current?.querySelector(
        `[data-line="${String(linesOf(text, start, end).from)}"]`,
      )
      line?.scrollIntoView({ block: 'center' })
    },
    [reading, text],
  )

  const walkTo = (next: Walk | null) => {
    setWalk(next)
    const at = next === null || check === undefined ? null : placesOf(check, next.stem)[next.place]
    if (at != null) reveal(at.start, at.end)
  }

  const showLine = (line: number) => {
    const before = text.split('\n').slice(0, line)
    const start = before.reduce((sum, one) => sum + one.length + 1, 0)
    reveal(start, start + (text.split('\n')[line]?.length ?? 0))
  }

  // To the next place the two texts part. While one writes, the caret goes
  // there too: the difference is what is about to be written over.
  const stepTo = (by: 1 | -1) => {
    const to = differing.step(by)
    const field = box.current
    if (to === undefined || reading !== 'edit' || field === null) return
    const start = text.split('\n').slice(0, to.after.from).join('\n').length
    const caret = to.after.from === 0 ? 0 : start + 1
    field.setSelectionRange(caret, caret)
  }
  useCommands(
    place === undefined
      ? []
      : [
          {
            id: 'difference-next',
            label: t('versions.nextDifference'),
            group: t('versions.title'),
            icon: <ChevronRight aria-hidden />,
            keys: 'F7',
            whileTyping: true,
            run: () => stepTo(1),
          },
          {
            id: 'difference-previous',
            label: t('versions.previousDifference'),
            group: t('versions.title'),
            icon: <ChevronLeft aria-hidden />,
            keys: 'Shift+F7',
            whileTyping: true,
            run: () => stepTo(-1),
          },
        ],
  )

  // `E` wherever the focus is on the tab (v1.38): it was heard in the panel
  // alone, and did nothing after a version was picked in the list. A pane
  // beside the text takes the key only while the focus is in it.
  useCommands(
    onClose === undefined
      ? [
          {
            id: 'version-edit',
            label: t('keys.action.editText'),
            group: t('versions.title'),
            icon: <PenLine aria-hidden />,
            keys: 'E',
            run: () => {
              if (reading === 'view' && body !== null) write()
            },
          },
        ]
      : [],
  )

  // `E`, anywhere in the panel but a field, starts writing; so does Enter,
  // on the text rather than on a button (where Enter presses the button).
  // By the key's place rather than its letter, so it is the same key on a
  // Cyrillic layout, where that key types `у`.
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (reading !== 'view' || body === null || event.defaultPrevented) return
    if (event.ctrlKey || event.metaKey || event.altKey || isTypingTarget(event.target)) return
    // `N` with lines selected writes a note at them.
    if (event.code === 'KeyN' && noted && picked !== null) {
      event.preventDefault()
      note()
      return
    }
    const onControl =
      event.target instanceof Element &&
      event.target.closest('button, a, [role="menuitem"]') !== null
    if (event.code === 'KeyE' || (event.key === 'Enter' && !onControl)) {
      event.preventDefault()
      write()
    }
  }

  // Room for the syllables at the left of their lines.
  const drawn = cn(metrics, counted && 'pl-15')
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
        lineMarks={lineMarks}
        className={cn('block w-full', drawn)}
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
          added={lineMarks}
          marks={marks}
          metrics={drawn}
        />
      </div>
    )

  // The checks of this text, each an icon with what it found. The register:
  // the spent terms it takes, strictest first. The dictionary, of a text
  // written out of it (v0.94). The stresses of a sung text: the words the
  // singer may get wrong, each with its answers. Its syllables, and the words
  // it leans on. One that found nothing is not offered - but for the stresses
  // and the syllables, which are also a way to read, and the notes.
  const checks: Check[] = []
  if (noted) {
    checks.push({
      key: 'notes',
      icon: MessageSquare,
      label: t('margin.title'),
      hint: t('margin.hint'),
      count: placed.length + lost.length,
    })
  }
  // The spent terms, and the words the register gathered by itself (v1.38).
  if (check !== undefined && check.terms.length + check.gathered.length > 0) {
    checks.push({
      key: 'register',
      icon: Repeat,
      label: t('register.inText'),
      hint: t('register.inTextHint'),
      count: check.terms.length + check.gathered.length,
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
      icon: Blocks,
      label: t('phrases.inText'),
      hint: t('phrases.inTextHint'),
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
  if (singing && check !== undefined) {
    checks.push({
      key: 'stress',
      icon: MicVocal,
      label: t('versions.stress.title'),
      hint: t('versions.stress.show'),
      count: check.stress.length,
      body:
        check.stress.length === 0 ? undefined : (
          <StressStrip
            notes={check.stress}
            onAnswer={answerNotes}
            onAnswerAll={answerEvery}
            onFind={find}
            returnTo={box}
          />
        ),
    })
    checks.push({
      key: 'syllables',
      icon: ListOrdered,
      label: t('versions.syllables.title'),
      hint: t('versions.syllables.hint'),
      count: linesOff(check.syllables).length,
      body: <SyllableStrip text={text} lines={check.syllables} onFind={showLine} />,
    })
  }
  if (repeats && check !== undefined && check.repeats.length > 0) {
    checks.push({
      key: 'repeats',
      icon: Highlighter,
      label: t('versions.repeats'),
      hint: t('versions.repeatsHint'),
      count: check.repeats.length,
      body: <RepeatStrip check={check} walk={walk} onWalk={walkTo} />,
    })
  }

  // What can be done with the whole text. The body on the clipboard: a style
  // prompt exists to be pasted into something else, and this is one press
  // where selecting it all is three. A sung text as the public reads it: the
  // capitals that mark a stress lowered, the acutes dropped, the owner's
  // respellings put back - by the backend, with the same reading of a mark the
  // check uses (ADR 0053), of the text on screen, which while it is written is
  // a pause ahead of the one on disk.
  //
  // The tick only once the clipboard confirms, the rule from v0.28: saying a
  // copy succeeded when it did not is worse than saying nothing.
  const copy: BarItem = {
    key: 'copy',
    icon: Copy,
    label: t('versions.copyBody'),
    disabled: body === null || body === '',
    onPress: () => {
      navigator.clipboard.writeText(body ?? '').then(
        () => say.ok(t('versions.bodyCopied')),
        (cause: unknown) => say.failedTo(t('versions.copyBody'), cause),
      )
    },
  }
  const tail: BarItem[] = []
  if (canSpeak()) {
    tail.push({
      key: 'aloud',
      icon: Volume2,
      label: heard === null ? t('speech.open') : t('speech.stop'),
      active: heard !== null,
      disabled: body === null || text === '',
      onPress: () => (heard === null ? speak(0) : setAloud(null)),
    })
  }
  if (singing) {
    tail.push({
      key: 'clean',
      icon: RemoveFormatting,
      label: t('versions.stress.copyClean'),
      disabled: body === null || text === '',
      onPress: () => {
        cleanText(text)
          .then((clean) => navigator.clipboard.writeText(clean))
          .then(
            () => say.ok(t('versions.stress.cleanCopied')),
            (cause: unknown) => say.failedTo(t('versions.stress.copyClean'), cause),
          )
      },
    })
  }
  tail.push({
    key: 'stage',
    icon: staged ? Minimize2 : Maximize2,
    label: staged ? t('versions.collapse') : t('versions.expand'),
    active: staged,
    onPress: () => onStage(!staged),
  })

  // What stands in the bar, for it to be measured again when that changes.
  const bar = useRef<HTMLDivElement>(null)
  const room = useBarRoom(
    bar,
    [
      label,
      reading,
      against?.label,
      since.counts?.added,
      since.counts?.removed,
      heard !== null,
      ...checks.map((one) => `${one.key}${String(one.count)}`),
    ].join(' '),
  )

  const modes: { mode: Reading; icon: typeof Eye; label: string }[] = [
    { mode: 'view', icon: Eye, label: t('versions.view') },
    { mode: 'edit', icon: PenLine, label: t('versions.edit') },
  ]

  return (
    <section
      ref={pane}
      onKeyDown={onKeyDown}
      // A container, so the bar can say its words at the width it is given
      // rather than at the window's: beside a review the pane is half as wide,
      // and the named buttons fold to their marks there (`@max-3xl`).
      className="@container flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden ring-in rounded-lg border border-line bg-raise"
    >
      {/* Who and when take what the buttons leave, down to a floor; below it
          the buttons wrap under them, flush right, rather than being cut off
          at the pane's edge. The floor is low (v0.199): the name truncates
          before the buttons leave their row. */}
      <div
        ref={bar}
        className="flex shrink-0 flex-wrap items-center justify-end gap-x-1.5 gap-y-1 border-b border-line px-2.5 py-1.5 @max-3xl:gap-x-0.5"
      >
        <div className="flex min-w-0 grow basis-24 items-center gap-2 @max-3xl:basis-14">
          {who}
          {/* Its width is held while one writes, said or not, so that the name
              beside it does not move; read, the name has it. */}
          {(reading === 'edit' || editing.status !== 'idle') && (
            <SaveState
              savingLabel={t('save.saving')}
              savedLabel={t('save.saved')}
              status={editing.status}
              className="shrink-0"
            />
          )}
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
            size="sm"
            className="shrink-0 font-mono @max-3xl:px-1.5"
            title={t('versions.sinceHint', { name: previous.label })}
            onClick={previous.onCompare}
          >
            <span className="text-good">+{since.counts.added}</span>
            <span className="text-bad">−{since.counts.removed}</span>
            <span className="text-faint @max-3xl:sr-only">
              {t('versions.since', { name: previous.label })}
            </span>
          </Button>
        )}
        {tools}
        <BarRule />
        {/* Reading and writing are one mark in a tight pane: the pen, down
            while the text is written. */}
        {modes
          .filter(({ mode }) => room !== 'tight' || mode === 'edit')
          .map(({ mode, icon: Icon, label: name }) => (
            <Button
              key={mode}
              variant={reading === mode ? 'soft' : 'icon'}
              size="icon-sm"
              aria-pressed={reading === mode}
              title={name}
              aria-label={name}
              disabled={body === null}
              onClick={() => (mode === 'edit' && reading !== 'edit' ? write() : read())}
            >
              <Icon aria-hidden />
            </Button>
          ))}
        {/* A text written out of the dictionary, built phrase by phrase in
            the dock while this one is read (v1.31). */}
        {onBuild !== undefined && (
          <Button
            variant="icon"
            size="icon-sm"
            title={t('styleEditor.open')}
            aria-label={t('styleEditor.open')}
            onClick={() => {
              // What was typed a moment ago is part of the version it opens.
              void editing.flush().then(onBuild)
            }}
          >
            <SlidersHorizontal aria-hidden />
          </Button>
        )}
        {checks.length > 0 && (
          <>
            <BarRule />
            {room === 'tight' && checks.length > 1 ? (
              <CheckMenu checks={checks} isOpen={open.isOpen} onToggle={open.toggle} />
            ) : (
              <CheckButtons checks={checks} isOpen={open.isOpen} onToggle={open.toggle} />
            )}
          </>
        )}
        <BarRule />
        {besideControl}
        {room !== 'tight' && <BarTail items={[copy]} folded={false} />}
        <BarTail items={room === 'tight' ? [copy, ...tail] : tail} folded={room !== 'wide'} />
        {onClose !== undefined && (
          <Button
            variant="icon"
            size="icon-sm"
            title={t('versions.besideClose')}
            aria-label={t('versions.besideClose')}
            onClick={onClose}
          >
            <X aria-hidden />
          </Button>
        )}
      </div>

      <CheckStrips checks={checks} isOpen={open.isOpen} />

      {/* One scroller for both columns, so the two texts move together. */}
      <div className="flex min-h-0 min-w-0 flex-1">
        <TextScroll label={label} viewportRef={scroller}>
          <div
            className="flex min-w-0 flex-1"
            onMouseDownCapture={(event) => {
              if (against === null || !(event.target instanceof Element)) return
              setPressed(event.target.closest('aside') === null ? 'text' : 'against')
            }}
          >
            <div
              className={cn(
                'flex min-w-0 flex-1 flex-col',
                against !== null && pressed === 'against' && 'unselectable',
              )}
            >
              {against !== null && (
                <ColumnHead
                  number={against.here.number}
                  label={against.here.label}
                  count={
                    (diff.counts?.added ?? 0) > 0
                      ? t('versions.diffAdded', { count: diff.counts!.added })
                      : null
                  }
                >
                  {place !== undefined && <DifferenceSteps walk={differing} onStep={stepTo} />}
                </ColumnHead>
              )}
              <div ref={column} className="relative flex min-w-0 flex-1 flex-col">
                <div className="flex min-w-0 flex-1 flex-col *:flex-1">{content}</div>
                {counted && check !== undefined && (
                  <SyllableGutter lines={check.syllables} boxes={boxes} />
                )}
                {picked !== null && repeats && (
                  <LinesBar
                    picked={picked}
                    boxes={boxes}
                    column={column}
                    scroller={scroller}
                    onNote={noted && !picked.writing ? note : undefined}
                    onRegister={() => setTerm(picked.text)}
                    onRead={canSpeak() ? () => speak(picked.from) : undefined}
                  >
                    {margin !== null && !picked.writing && (
                      <ToCanonButton
                        workId={margin.workId}
                        versionId={margin.versionId}
                        lines={picked.text}
                      />
                    )}
                  </LinesBar>
                )}
              </div>
            </div>
            {beside && margin !== null && (
              <MarginNotes
                of={margin}
                notes={shown && !under ? placed : []}
                boxes={boxes}
                text={text}
                writing={writing}
                onWritten={() => setNoting(null)}
              />
            )}
            {against !== null && (
              <CompareColumn
                className={cn(pressed === 'text' && 'unselectable')}
                number={against.number}
                label={against.label}
                body={against.body}
                removed={gone}
                counts={diff.counts}
                metrics={metrics}
                onClose={against.onClose}
                tools={against.tools}
              />
            )}
          </div>
        </TextScroll>
      </div>
      {foot}
      {under && against === null && <NotesUnder notes={placed} onFind={showLine} />}
      {shown && <LostNotes notes={lost} />}
      {heard !== null && (
        <SpeechBar
          key={heard.begun}
          text={text}
          markdown={markdown}
          sung={sung}
          unsung={unsung}
          from={heard.from}
          onLine={setSpoken}
          onClose={() => setAloud(null)}
        />
      )}
      <NewTermDialog
        open={term !== null}
        onOpenChange={(stays) => {
          if (!stays) setTerm(null)
        }}
        word={term ?? ''}
      />
      {reading === 'view' && hovered !== null && check?.phrases[hovered.index] !== undefined && (
        <PhraseTip hit={check.phrases[hovered.index]!} box={hovered.box} />
      )}
    </section>
  )
}

/** What parts the bar into the ways of reading, the checks and the rest. */
function BarRule() {
  return <span aria-hidden className="mx-0.5 h-4 w-px shrink-0 bg-line" />
}

/**
 * The runs of a checked text as marks: a repeated word tinted while the text
 * is written or its repeats are open, a term of the register marked by its strictness always, and in
 * a sung text a word the singer may get wrong marked by what is wrong with it
 * (ADR 0053). The backend cut the runs so that one never sits inside another.
 *
 * A homograph is marked only while the stresses are shown. There are about
 * ten in a song, nearly all read right, and a line under each would hide the
 * missing ё and the stress against the dictionary - one a song, and almost
 * always a mistake - which are marked always.
 */
function marksOf(check: TextCheck, tinted: boolean, stresses: boolean, walked?: number): Mark[] {
  const out: Mark[] = []
  for (const mark of check.marks) {
    const tint =
      tinted && mark.repeat !== undefined
        ? cn(
            `repeat-${mark.repeat % REPEAT_TINTS}`,
            mark.start === walked && 'outline outline-line-2',
          )
        : undefined
    const hit = mark.term === undefined ? undefined : check.terms[mark.term]
    const term =
      hit !== undefined
        ? termMark(hit.strictness)
        : mark.gathered === undefined
          ? undefined
          : 'term-gathered'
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

/** How many gathered words the strip names before it is asked for all. */
const FIRST_GATHERED = 6

/**
 * The register under a version's toolbar (ADR 0044): each spent term the
 * text takes, how often, and in how many works it already stands - one press
 * away from its entry. The count of works is the register's own, read off
 * the works' texts now.
 *
 * After them the words the register gathered by itself (v1.38, ADR 0196):
 * nobody has called them spent, so they stand apart, each one press away from
 * saying what it is. The ones this text says most come first, and the rest are
 * named when asked for: a long lyric has two dozen, and they took the room of
 * its first verse.
 */
function RegisterStrip({ check }: { check: TextCheck }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const [every, setEvery] = useState(false)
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
      {check.gathered.length > 0 && (
        <span className={cn(check.terms.length > 0 && 'ml-1.5')}>
          {t('register.gathered.inText')}
        </span>
      )}
      {check.gathered.slice(0, every ? undefined : FIRST_GATHERED).map((hit) => (
        <Button
          key={hit.word}
          variant="ghost"
          size="xs"
          title={t('register.gathered.chip', {
            word: hit.word,
            times: hit.count,
            count: hit.works,
          })}
          onClick={() => void navigate(gatheredPath(hit.word))}
        >
          <GatheredDot size="sm" />
          <span>{hit.word}</span>
          <span className="tabular-nums">×{hit.count}</span>
          <span className="text-faint tabular-nums">· {hit.works}</span>
        </Button>
      ))}
      {!every && check.gathered.length > FIRST_GATHERED && (
        <Button variant="link" size="xs" onClick={() => setEvery(true)}>
          {t('register.gathered.more', { count: check.gathered.length - FIRST_GATHERED })}
        </Button>
      )}
    </div>
  )
}
