import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { ArrowLeft, ArrowRight, PanelRight, Redo2, Undo2 } from 'lucide-react'
import { useCommands } from '@/components/ui/commands'
import { isTypingTarget } from '@/components/ui/shortcut'
import { followTyping, isTypingUnsaved } from '@/lib/fieldTyping'
import { toggleDock } from '@/lib/dock'
import { useSteps } from '@/lib/trail'
import { useUndo } from '@/lib/useUndo'

/**
 * The keys the shell answers before the workspace is read: walking the
 * history, taking back the last change, and Escape.
 *
 * Declared on dowel's list of commands (wish 4308), which the keyboard, the
 * palette and the sheet of shortcuts all read - so a key is written once and
 * none of them can be a version behind. Declared by the shell before anything
 * inside it, so a screen's own keys never take these.
 *
 * - Alt+arrows are the browser's own back and forward, and kilna is routed
 *   like a browser (ADR 0006). They work while typing: Alt is not a
 *   character, so nothing is interrupted.
 * - Mod+Z takes back the last thing that changed the workspace. In a field
 *   with words not saved yet it is the field's own undo: stealing it would
 *   take back a saved edit while the person meant the word they just typed. A
 *   field with none - just stepped into, or just saved - has nothing of its
 *   own to take back, and there the key is the workspace's again (v1.9.1).
 * - Mod+Shift+Z, or Mod+Y, does it again (v1.9.3), on the same terms.
 * - Mod+J opens the dock and puts it away (v1.29), while typing too: the
 *   hand goes from the text to a question and back.
 * - Escape closes what is open. Declared without a run: the dialog or the
 *   menu that is open answers it, and it is here to be listed.
 * - A mouse's side buttons are back and forward too, as in a browser
 *   (v0.194). The engine's own answer to them is cancelled and the router
 *   walks instead, so a press is one step whatever the engine would do.
 *
 * Back stops where the space the window is in was entered (v0.245): the
 * steps before it open the rows of another.
 */
export function useShellKeys(): void {
  const { t } = useTranslation()
  const { step } = useSteps()
  const { undo, redo } = useUndo()
  const moving = t('keys.group.moving')
  const actions = t('search.group.action')

  useCommands([
    {
      id: 'back',
      label: t('keys.action.back'),
      group: moving,
      icon: <ArrowLeft aria-hidden />,
      keys: 'Alt+ArrowLeft',
      whileTyping: true,
      run: () => step(-1),
    },
    {
      id: 'forward',
      label: t('keys.action.forward'),
      group: moving,
      icon: <ArrowRight aria-hidden />,
      keys: 'Alt+ArrowRight',
      whileTyping: true,
      run: () => step(1),
    },
    {
      id: 'undo',
      label: t('keys.action.undo'),
      group: actions,
      icon: <Undo2 aria-hidden />,
      keys: 'Mod+Z',
      run: undo,
    },
    {
      id: 'redo',
      label: t('keys.action.redo'),
      group: actions,
      icon: <Redo2 aria-hidden />,
      keys: ['Mod+Shift+Z', 'Mod+Y'],
      run: redo,
    },
    {
      id: 'dock',
      label: t('keys.action.dock'),
      group: actions,
      icon: <PanelRight aria-hidden />,
      keys: 'Mod+J',
      whileTyping: true,
      run: toggleDock,
    },
    { id: 'close', label: t('keys.action.close'), group: actions, keys: 'Escape' },
  ])

  useEffect(() => {
    const stop = followTyping()
    const press = (event: KeyboardEvent) => {
      const walk = isUndoKey(event) ? undo : isRedoKey(event) ? redo : null
      if (walk === null || event.defaultPrevented || !isPlainField(event.target)) return
      if (isTypingUnsaved()) return
      event.preventDefault()
      walk()
    }
    window.addEventListener('keydown', press)
    return () => {
      stop()
      window.removeEventListener('keydown', press)
    }
  }, [undo, redo])

  useEffect(() => {
    const way = (button: number) => (button === BACK ? -1 : button === FORWARD ? 1 : 0)
    // Cancelled on the way down as well as up: an engine that moves on the
    // press would otherwise move before the release is heard.
    const press = (event: MouseEvent) => {
      if (way(event.button) !== 0) event.preventDefault()
    }
    const release = (event: MouseEvent) => {
      const by = way(event.button)
      if (by === 0) return
      event.preventDefault()
      step(by)
    }
    window.addEventListener('mousedown', press)
    window.addEventListener('mouseup', release)
    return () => {
      window.removeEventListener('mousedown', press)
      window.removeEventListener('mouseup', release)
    }
  }, [step])
}

/** Mod+Z by the place of the key, so it is the same on any layout. */
const isUndoKey = (event: KeyboardEvent): boolean =>
  event.code === 'KeyZ' && isMod(event) && !event.shiftKey

const isRedoKey = (event: KeyboardEvent): boolean =>
  isMod(event) &&
  (event.code === 'KeyZ' ? event.shiftKey : event.code === 'KeyY' && !event.shiftKey)

const isMod = (event: KeyboardEvent): boolean => (event.ctrlKey || event.metaKey) && !event.altKey

/** A field of the page itself. An editor answers its own keys, and what a
 *  dialog is asking stands over the workspace: a change behind it is not what
 *  the key means there. */
const isPlainField = (target: EventTarget | null): boolean =>
  (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) &&
  isTypingTarget(target) &&
  target.closest('[role="dialog"], [role="alertdialog"]') === null

/** The side buttons of a mouse, as `MouseEvent.button` numbers them. */
const BACK = 3
const FORWARD = 4
