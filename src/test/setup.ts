import '@testing-library/jest-dom/vitest'
import { afterEach, beforeEach } from 'vitest'
import { cleanup, configure } from '@testing-library/react'
import { clearMocks } from '@tauri-apps/api/mocks'
import i18n from '@/i18n'
import { forgetDock } from '@/lib/dock'
import { forgetPinned } from '@/lib/pinned'
import { forgetPlayer } from '@/lib/player'
import { forgetQueue } from '@/lib/queue'
import { forgetSpace } from '@/lib/spaceStore'
import { forgetTrail } from '@/lib/trail'

/*
 * How long a test waits for the screen to answer: `findBy` and `waitFor`.
 *
 * Testing Library's second is written for a quiet machine. The dom project
 * mounts the whole app against a mocked backend, ninety files at once, and on
 * a loaded laptop or a CI runner a query that settles in 200ms alone took
 * over a second: seven tests that passed on their own failed together, all
 * of them waiting and none of them wrong (v0.81). A wait that ends early on
 * success costs nothing when the screen is quick, so the ceiling is raised
 * rather than the tests made to race.
 */
configure({ asyncUtilTimeout: 10_000 })

/*
 * What jsdom does not have and the window does. Each is the smallest stand-in
 * that lets a component mount; none of them pretends to lay anything out, so
 * a test that needs a measured size has to say what the size is.
 */
class Unobserved {
  observe() {}
  unobserve() {}
  disconnect() {}
  takeRecords() {
    return []
  }
}
globalThis.ResizeObserver ??= Unobserved as unknown as typeof ResizeObserver
globalThis.IntersectionObserver ??= Unobserved as unknown as typeof IntersectionObserver

window.matchMedia ??= (query: string) =>
  ({
    matches: false,
    media: query,
    onchange: null,
    addEventListener: () => {},
    removeEventListener: () => {},
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => false,
  }) as MediaQueryList

Element.prototype.scrollIntoView ??= function scrollIntoView() {}
Element.prototype.scrollTo ??= function scrollTo() {}
Element.prototype.hasPointerCapture ??= () => false
Element.prototype.releasePointerCapture ??= () => {}
Element.prototype.getAnimations ??= () => []

// The screens are looked at in tests, not their first visit: the hints of a
// first visit are kept quiet unless a test asks for them (v0.129).
beforeEach(() => {
  localStorage.setItem('kilna.coach.quiet', '1')
})

afterEach(async () => {
  cleanup()
  // An event listener is taken down when the promise that registered it
  // settles, a turn after the unmount; clearing the mocks first leaves it
  // nothing to unregister from.
  await new Promise((resolve) => setTimeout(resolve, 0))
  clearMocks()
  localStorage.clear()
  forgetDock()
  forgetPinned()
  forgetPlayer()
  forgetQueue()
  // Every test's window starts a session and a history of its own (v0.194,
  // v0.195).
  sessionStorage.clear()
  forgetTrail()
  forgetSpace()
  await i18n.changeLanguage('en')
})
