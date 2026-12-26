import { type FormEvent, type ReactNode, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Dialog as Base,
  DialogActions,
  DialogBody,
  DialogClose,
  DialogDescription,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { firstFocus, useTypedSinceOpen } from '@/lib/dialogGuard'

/*
 * Casing here is the convention, not a style: a lowercase file in
 * `components/ui/` is a copy from the registry and is never edited, so it can
 * stay byte-identical to upstream; a PascalCase one is this app's own, and
 * this is one of those.
 */

/*
 * kilna's own shape of a dialog.
 *
 * dowel exposes the parts - header, body, actions - because a design system
 * cannot know what a product wants inside one. This app does know: every
 * dialog it opens is a heading, a sentence, some content, and a Cancel beside
 * one affirmative button. So the shape lives here, over dowel's parts, rather
 * than being spelled out at each call site.
 *
 * The Cancel and the close cross are the two words this file owns. They are
 * translated here rather than passed in, because they are the same words every
 * time and asking each caller for them would guarantee they eventually differ.
 *
 * Four behaviours are the reason this file exists rather than the parts at
 * each call site, and each was a bug before it was a rule:
 *
 * - **Only the body scrolls.** The header and the actions stay whole; the
 *   style editor at a 1280x720 window used to put Save 137px below the edge.
 *   What a long list is narrowed and acted on by stays too, in `panel`: the
 *   filters of the style packs went up with the first pack scrolled past, and
 *   an opened pack's Back and Install with its first style (v0.266).
 * - **The width is a size, not a class.** `className="max-w-2xl"` on a popup
 *   whose width is `w-[min(28rem,…)]` changed nothing, and three dialogs that
 *   meant to be wide came out 448px with their chips in three rows.
 * - **Focus lands on the first field**, not on the close cross that happens to
 *   be the first thing in the popup. A dialog with no field focuses Cancel -
 *   the answer that costs nothing if Enter is pressed by reflex.
 * - **Typing makes the dialog stay.** A click beside a dialog that has been
 *   typed into does not close it; `Escape` and Cancel still do, because those
 *   are asked for. What is typed is noticed by the `input` event, which every
 *   text field, textarea and checkbox fires, so no caller has to remember to
 *   report it; a form whose state lives in custom controls says so through
 *   `dirty`.
 */

/** The column a dialog's content stands in: one step between its parts, and
 * parts that shrink to the dialog's width rather than pushing it wider. The
 * room above and below for a focus ring is the body's own since dowel-ui 1.1. */
const DIALOG_STACK = 'flex flex-col gap-3 *:min-w-0'

/** The widths a dialog comes in: `md` for a question and a field or two, `lg`
 * for a form, `xl` for an editor whose choices should fit on one line. */
export type DialogSize = 'sm' | 'md' | 'lg' | 'xl' | 'full'

interface DialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  description?: string
  children?: ReactNode
  /**
   * What stays under the header while the body scrolls: the filters a list
   * is narrowed by, the row that goes back or acts on all of it. Not for
   * content - a panel taller than the window leaves the body no room.
   */
  panel?: ReactNode
  /** The action row. Cancel is provided; this is the affirmative side. */
  footer?: ReactNode
  /**
   * An action that is not an answer to the dialog - deleting the thing it
   * edits. Drawn at the start of the row, away from Cancel and the affirmative
   * button: between them, one slip of the pointer on the way to Save was a
   * deletion (the style dialog, 24.09).
   */
  aside?: ReactNode
  /** How wide. `md` unless the content says otherwise. */
  size?: DialogSize
  /** The form has changes that live outside a text field - a chip picked, a
   * file attached - so a stray click must not close it. Typing is noticed
   * without this. */
  dirty?: boolean
  /** The dismissing button when there is nothing to cancel: `'close'` once
   * the dialog only reports - a batch that has ended - and `'none'` while
   * it cannot be put away, a batch going on with its own Stop (v0.155). The
   * cross in the header goes with it: one that stood there and did nothing
   * was pressed over and over while a release was being sent (v0.244). */
  dismiss?: 'cancel' | 'close' | 'none'
}

export function Dialog({
  open,
  onOpenChange,
  title,
  description,
  children,
  panel,
  footer,
  aside,
  size = 'md',
  dirty = false,
  dismiss = 'cancel',
}: DialogProps) {
  const { t } = useTranslation()
  const body = useRef<HTMLDivElement>(null)
  const cancel = useRef<HTMLButtonElement>(null)
  const { typed, onInput } = useTypedSinceOpen(open)

  return (
    <Base open={open} onOpenChange={onOpenChange} disablePointerDismissal={dirty || typed}>
      <DialogPopup
        size={size}
        initialFocus={() => firstFocus(body.current) ?? cancel.current ?? true}
        onInput={onInput}
      >
        <DialogHeader
          action={
            dismiss === 'none' ? undefined : (
              <DialogClose
                render={<Button variant="icon" size="icon-sm" aria-label={t('dialog.close')} />}
              >
                <X aria-hidden />
              </DialogClose>
            )
          }
        >
          <DialogTitle>{title}</DialogTitle>
          {description !== undefined && <DialogDescription>{description}</DialogDescription>}
        </DialogHeader>

        {/* Held between the header and the body, with the body's sides and
            its own step, and a line under it: what scrolls goes under it. */}
        {panel != null && panel !== false && (
          <div
            data-dialog-panel
            className={`${DIALOG_STACK} shrink-0 border-b border-line px-5 pb-3`}
          >
            {panel}
          </div>
        )}

        {/* The body is dowel's part and takes no ref, so the ref sits on a
            box inside it - and the box is where the dialog's own step lives
            (FR-19 19.2): what a dialog holds stands a `gap-3` apart, whoever
            wrote it, where each dialog used to bring its own wrapper or none. */}
        {children !== undefined && (
          <DialogBody>
            {/* Under a panel the first row keeps clear of the panel's line. */}
            <div
              ref={body}
              className={panel == null || panel === false ? DIALOG_STACK : `${DIALOG_STACK} pt-2`}
            >
              {children}
            </div>
          </DialogBody>
        )}

        <DialogActions start={aside}>
          {dismiss !== 'none' && (
            <DialogClose ref={cancel} render={<Button />}>
              {dismiss === 'close' ? t('dialog.close') : t('dialog.cancel')}
            </DialogClose>
          )}
          {footer}
        </DialogActions>
      </DialogPopup>
    </Base>
  )
}

interface PromptDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  description?: string
  label: string
  placeholder?: string
  initialValue?: string
  confirmLabel: string
  /** Lets an empty answer through. Off by default: a prompt usually wants
   * something, and the affirmative button staying inert says so. */
  allowEmpty?: boolean
  /** Takes the answer. A promise keeps the dialog open until it is kept: an
   * answer that was refused stays in the field, to be mended rather than typed
   * again. */
  onSubmit: (value: string) => void | Promise<unknown>
}

/**
 * A dialog that asks for one line of text.
 *
 * Separate from `Dialog` because the state, the reset on reopen and the submit
 * are the same every time - and because a caller that has to remember to clear
 * the field on close will, eventually, not.
 */
export function PromptDialog({
  open,
  onOpenChange,
  title,
  description,
  label,
  placeholder,
  initialValue = '',
  confirmLabel,
  allowEmpty = false,
  onSubmit,
}: PromptDialogProps) {
  const [value, setValue] = useState(initialValue)
  const [openedWith, setOpenedWith] = useState<string | null>(null)
  const [waiting, setWaiting] = useState(false)

  // Each opening starts from the given value rather than whatever was typed and
  // abandoned last time. Tracked by a render-phase reset so the first paint of
  // the dialog already shows the right value.
  if (open && openedWith === null) {
    setOpenedWith(initialValue)
    setValue(initialValue)
  } else if (!open && openedWith !== null) {
    setOpenedWith(null)
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (waiting || (!allowEmpty && value.trim() === '')) return
    const taken = onSubmit(value.trim())
    if (!(taken instanceof Promise)) {
      onOpenChange(false)
      return
    }
    setWaiting(true)
    // Why it was refused is said by whoever asked.
    taken.then(
      () => {
        setWaiting(false)
        onOpenChange(false)
      },
      () => setWaiting(false),
    )
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={title}
      description={description}
      footer={
        <Button type="submit" form="prompt-dialog" variant="primary" disabled={waiting}>
          {confirmLabel}
        </Button>
      }
    >
      <form id="prompt-dialog" onSubmit={submit}>
        <Input
          value={value}
          onChange={(event) => setValue(event.target.value)}
          // A value nobody has touched is there to be replaced: typed over, not
          // added to.
          onFocus={(event) => {
            if (value === initialValue) event.target.select()
          }}
          placeholder={placeholder}
          aria-label={label}
        />
      </form>
    </Dialog>
  )
}
