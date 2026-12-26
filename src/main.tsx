import React from 'react'
import ReactDOM from 'react-dom/client'
import { BrowserRouter } from 'react-router'
import { overlayScrollbars } from 'dowel-ui'
import App from '@/app/App'
import { NewerData } from '@/app/NewerData'
import { Providers } from '@/app/Providers'
import { ErrorBoundary } from '@/components/ErrorBoundary'
import { showPainted } from '@/lib/api/background'
import { startRefusal } from '@/lib/api/diagnostics'
import { initTheme } from '@/lib/theme'
import { initContrast } from '@/lib/contrast'
import { initDensity } from '@/lib/density'
import { initEditorText } from '@/lib/editorText'
import { initLanguage } from '@/lib/language'
import { queryClient } from '@/lib/query/client'
import { initSealedRoot } from '@/lib/sealRoot'
import { paintSplash } from '@/lib/splash'
import '@/i18n'
import '@/styles.css'

// Apply the stored theme and language before the first paint, so the window
// never flashes the wrong colour or visibly changes language a moment in.
initTheme()
initDensity()
initContrast()
initEditorText()
initLanguage()
paintSplash()
initSealedRoot()

// The bar the engine draws takes no width, which no stylesheet can ask for. The
// flag in tauri.conf.json asks the engine; this measures what it drew and only
// then lets the theme's strip stand aside, so a runtime that drops the flag
// leaves the strip rather than a stock bar with arrows.
overlayScrollbars()

// The window is created hidden (tauri.conf.json) and shown from here, once
// the document has painted its splash in the right colours. Shown before it
// had, the webview flashed white for as long as the bundle took to arrive -
// which was the whole of the owner's first impression every morning. Outside
// Tauri (vitest, a browser tab) there is no window to show, and that is fine.
//
// Asked of the backend, which knows whether kilna was started to stay behind
// the tray (v1.13).
showPainted().catch(() => undefined)

/*
 * The webview's own right-click menu does not belong in a desktop app.
 *
 * "Back", "Reload", "Save as", "Print", "Inspect" are a browser's answers, and
 * this is not a browser: none of them mean anything over a song, and the first
 * two can lose what is being typed. They also cover the app's own context
 * menus, which is what the owner photographed.
 *
 * Not everywhere, though. Inside a text field the menu is the only way to Cut,
 * Copy and Paste with the mouse, and there is no app menu to replace it - so a
 * field, a textarea and anything `contenteditable` keep theirs, as does a
 * selection someone has just made in order to copy it. Everywhere else the
 * gesture belongs to the app, and a component that wants it takes it with its
 * own handler.
 */
document.addEventListener('contextmenu', (event) => {
  const target = event.target
  if (!(target instanceof Element)) return
  if (target.closest('input, textarea, [contenteditable=""], [contenteditable="true"]')) return
  if ((window.getSelection()?.toString() ?? '') !== '') return
  event.preventDefault()
})

// Asked before anything is drawn: over data of a newer kilna there is no space
// behind the window, and no screen of the application has anything to ask for.
void startRefusal()
  .catch(() => null)
  .then((refusal) => {
    ReactDOM.createRoot(document.getElementById('root')!).render(
      <React.StrictMode>
        <Providers client={queryClient}>
          <BrowserRouter>
            {/* Outermost boundary: catches a crash in the shell itself, which
                the per-screen boundary inside App cannot reach. */}
            <ErrorBoundary>
              {refusal === null ? <App /> : <NewerData refusal={refusal} />}
            </ErrorBoundary>
          </BrowserRouter>
        </Providers>
      </React.StrictMode>,
    )
  })
