import { describe, expect, it } from 'vitest'
import type { CheckAnswer, Plugin, PluginCommand } from '@/lib/api/types'
import { askedOf, checkersOf, linesOf, nextToAsk, triedKey } from '@/lib/checks'
import { offersAt } from '@/lib/pluginCommands'

const command = (key: string, over: Partial<PluginCommand> = {}): PluginCommand => ({
  key,
  label: key,
  labels: {},
  description: `about ${key}`,
  descriptions: {},
  target: 'check',
  ...over,
})

const plugin = (name: string, commands: PluginCommand[], enabled = true): Plugin => ({
  executable: `kilna-plugin-${name}`,
  path: `C:/plugins/kilna-plugin-${name}.exe`,
  usable: true,
  reason: null,
  enabled,
  settings: {},
  manifest: {
    protocol_version: 1,
    name,
    version: '0.1.0',
    description: null,
    descriptions: {},
    commands,
    settings: [],
  },
})

const SOUND = plugin('sound', [command('loudness'), command('silence', { reads: ['cover'] })])
const COVER = plugin('cover', [command('Cover')], false)

const answer = (over: Partial<CheckAnswer>): CheckAnswer => ({
  plugin: SOUND.executable,
  command: 'loudness',
  standing: 'fresh',
  stamp: 'a',
  lines: [],
  failed: null,
  checked_at: '2026-12-26T00:00:00Z',
  ...over,
})

describe('the checks of a work', () => {
  it('reads the finished file unless the command says otherwise', () => {
    expect(offersAt([SOUND], 'check', 'en').map((offer) => askedOf(offer, 'en').reads)).toEqual([
      ['file'],
      ['cover'],
    ])
  })

  it('lists who checks, on or off, by the name that says what is checked', () => {
    const found = checkersOf([SOUND, COVER, plugin('other', [])], 'en')
    expect(found.map(({ name, about }) => [name, about])).toEqual([
      ['sound', 'loudness, silence'],
      ['Cover', 'about Cover'],
    ])
    expect(found[1]!.plugin.enabled).toBe(false)
  })

  it('asks for what no longer holds, once for each file', () => {
    const offers = offersAt([SOUND], 'check', 'en')
    const stale = answer({ command: 'silence', standing: 'stale', stamp: 'b' })
    const answers = [answer({}), stale]
    const next = nextToAsk(offers, answers, new Set())!
    expect(next.command.key).toBe('silence')
    const tried = new Set([triedKey(next, stale)])
    expect(nextToAsk(offers, answers, tried)).toBeUndefined()
    // Another file is another question.
    expect(nextToAsk(offers, [{ ...stale, stamp: 'c' }], tried)).toBeDefined()
    // Nothing there to read is nothing to ask about.
    expect(nextToAsk(offers, [answer({ standing: 'nothing' })], new Set())).toBeUndefined()
  })

  it('keeps an old line in its place until the new answer comes', () => {
    const line = { title: '4.1 s of silence', verdict: 'bad', detail: null, url: null } as const
    const [said] = linesOf(offersAt([SOUND], 'check', 'en'), [
      answer({ standing: 'stale', lines: [line] }),
    ])
    expect(said).toMatchObject({ line, old: true })
  })
})
