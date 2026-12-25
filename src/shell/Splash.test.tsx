import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { cleanup, render } from '@testing-library/react'
import i18n from '@/i18n'
import { paintSplash } from '@/lib/splash'
import { Splash } from './Splash'

/** The splash as `index.html` declares it, the version put in as the build does. */
function painted(): HTMLElement {
  const page = readFileSync('index.html', 'utf8').replace('__APP_VERSION__', __APP_VERSION__)
  const splash = new DOMParser().parseFromString(page, 'text/html').getElementById('splash')
  if (splash === null) throw new Error('index.html paints no splash')
  return document.body.appendChild(document.importNode(splash, true))
}

/** The lines a person reads, top to bottom, without the glyphs of the mark. */
function lines(splash: Element): string[] {
  const words = splash.cloneNode(true) as Element
  for (const mark of words.querySelectorAll('svg')) mark.remove()
  return [...words.querySelectorAll('*')]
    .filter((one) => one.children.length === 0 && one.textContent !== '')
    .map((one) => one.textContent ?? '')
}

beforeEach(() => void document.getElementById('splash')?.remove())

afterEach(async () => {
  cleanup()
  await i18n.changeLanguage('en')
})

it.each(['en', 'ru'])(
  'the splash React draws says what the painted one said, in %s',
  async (language) => {
    await i18n.changeLanguage(language)
    const before = painted()
    paintSplash()
    const said = lines(before)
    expect(said).toEqual([
      'kilna',
      i18n.t('app.tagline'),
      `v${__APP_VERSION__}`,
      i18n.t('splash.opening'),
      i18n.t('splash.tip'),
    ])

    const { container } = render(<Splash />)
    expect(lines(container)).toEqual(said)
    expect(document.getElementById('splash')).toBeNull()
  },
)
