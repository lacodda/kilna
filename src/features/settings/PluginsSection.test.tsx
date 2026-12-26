import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, screen, within } from '@testing-library/react'
import type { PluginTarget } from '@/lib/api/plugins'
import type { Plugin } from '@/lib/api/types'
import { inLanguage } from '@/lib/pluginWords'
import { mockBackend, type Backend } from '@/test/backend'
import { renderApp, settled } from '@/test/render'
import { answersFor, NOW, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

const dialog = vi.hoisted(() => ({ open: vi.fn<(options: unknown) => Promise<unknown>>() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: dialog.open }))

/*
 * The plugins' section of Settings (v0.108): what is installed, whether it can
 * run, where its commands stand, and its settings, drawn from what its manifest
 * declares. What is on the screen is what a run is told: what was set here, or
 * the plugin's own default.
 */

const CUTTER: Plugin = {
  executable: 'kilna-plugin-cut',
  path: 'C:/workspace/plugins/kilna-plugin-cut.exe',
  usable: true,
  reason: null,
  enabled: true,
  settings: { crf: 18, token: '••••••' },
  manifest: {
    protocol_version: 1,
    name: 'cut',
    version: '0.3.0',
    description: 'Cuts a short.',
    descriptions: {},
    commands: [
      {
        key: 'cut',
        label: 'Cut the short',
        labels: {},
        description: null,
        descriptions: {},
        target: 'cuts',
      },
      {
        key: 'judge',
        label: 'Judge it',
        labels: {},
        description: null,
        descriptions: {},
        target: 'score',
      },
    ],
    settings: [
      {
        key: 'channel',
        label: 'Channel',
        labels: {},
        descriptions: {},
        type: 'text',
        default: 'Tide',
      },
      {
        key: 'crf',
        label: 'Quality',
        labels: {},
        descriptions: {},
        type: 'number',
        min: 0,
        max: 51,
        default: 20,
      },
      {
        key: 'hand',
        label: 'The pointing hand',
        labels: {},
        descriptions: {},
        type: 'boolean',
        default: true,
      },
      {
        key: 'token',
        label: 'API token',
        labels: {},
        descriptions: {},
        type: 'text',
        default: '',
        secret: true,
      },
      {
        key: 'client',
        label: 'OAuth client',
        labels: {},
        descriptions: {},
        type: 'file',
        extensions: ['json'],
        default: '',
      },
      {
        key: 'tools',
        label: 'Tools folder',
        labels: {},
        descriptions: {},
        type: 'folder',
      },
    ],
  },
}

const BROKEN: Plugin = {
  executable: 'kilna-plugin-broken',
  path: 'C:/workspace/plugins/kilna-plugin-broken.cmd',
  usable: false,
  reason: { key: 'plugins.why.badManifest', params: { cause: 'expected value' } },
  enabled: true,
  settings: {},
  manifest: null,
}

let backend: Backend

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(NOW))
  backend = mockBackend({
    ...answersFor(studio()),
    list_plugins: () => [BROKEN, CUTTER],
    set_plugin_enabled: () => null,
    set_plugin_setting: () => null,
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

async function open() {
  const { client } = renderApp('/settings/plugins')
  await settled(client)
  const main = await screen.findByRole('main')
  await within(main).findByText(en.plugins.folder)
  await settled(client)
  return { client, main }
}

/** One plugin's block on the screen, found by its executable. */
function block(main: HTMLElement, executable: string): HTMLElement {
  const found = main.querySelector<HTMLElement>(`[data-plugin="${executable}"]`)
  expect(found, `no block for ${executable}`).not.toBeNull()
  return found!
}

describe('the plugins in Settings', () => {
  it("signs the open space in to a publishing plugin's platform, and says as whom", async () => {
    const publisher: Plugin = {
      ...CUTTER,
      executable: 'kilna-plugin-demo',
      settings: {},
      manifest: {
        ...CUTTER.manifest!,
        commands: [],
        settings: [],
        publish: { service: 'Demo', offers: ['sign_in', 'check'] },
      },
    }
    backend.answer('list_plugins', () => [publisher])
    backend.answer('sign_in_publisher', () => ({ account: 'Dawn Chorus (@dawn)' }))
    backend.answer('check_publisher', () => ({}))
    const { client, main } = await open()

    const demo = within(block(main, publisher.executable))
    expect(demo.getByText(en.plugins.publish.title.replace('{{service}}', 'Demo'))).toBeVisible()
    // Nothing is asked of the platform until a button is pressed.
    expect(backend.argsOf('check_publisher')).toEqual([])

    fireEvent.click(
      demo.getByRole('button', { name: en.plugins.publish.signIn.replace('{{service}}', 'Demo') }),
    )
    await settled(client)
    expect(backend.argsOf('sign_in_publisher')[0]).toMatchObject({
      executable: publisher.executable,
    })
    const signed = en.plugins.publish.signedInAs.replace('{{account}}', 'Dawn Chorus (@dawn)')
    expect(demo.getByText(signed)).toBeVisible()

    fireEvent.click(demo.getByRole('button', { name: en.plugins.publish.check }))
    await settled(client)
    expect(
      demo.getByText(en.plugins.publish.signedOut.replace('{{service}}', 'Demo')),
    ).toBeVisible()
  })

  // A generator works on the person's own account and puts nothing out
  // (v0.240).
  it('signs in to the service a generator works at', async () => {
    const generator: Plugin = {
      ...CUTTER,
      executable: 'kilna-plugin-demo',
      settings: {},
      manifest: {
        ...CUTTER.manifest!,
        commands: [],
        settings: [],
        account: { service: 'Demo' },
      },
    }
    backend.answer('list_plugins', () => [generator])
    backend.answer('sign_in_publisher', () => ({ account: 'dawn', message: '120 credits left' }))
    const { client, main } = await open()

    const demo = within(block(main, generator.executable))
    expect(demo.getByText(en.plugins.account.title.replace('{{service}}', 'Demo'))).toBeVisible()
    fireEvent.click(
      demo.getByRole('button', { name: en.plugins.publish.signIn.replace('{{service}}', 'Demo') }),
    )
    await settled(client)
    expect(backend.argsOf('sign_in_publisher')[0]).toMatchObject({
      executable: generator.executable,
    })
    expect(
      demo.getByText(en.plugins.account.signedInAs.replace('{{account}}', 'dawn')),
    ).toBeVisible()
    expect(demo.getByText('120 credits left')).toBeVisible()
  })

  it('has words for every place a command may stand', () => {
    const places: Record<PluginTarget, true> = {
      release: true,
      work: true,
      cuts: true,
      score: true,
      cover: true,
      trial: true,
      import: true,
      export: true,
      check: true,
    }
    expect(Object.keys(en.plugins.where).sort()).toEqual(Object.keys(places).sort())
  })

  it('says what each is, where its commands stand, and why one cannot run', async () => {
    const { main } = await open()

    const cutter = within(block(main, CUTTER.executable))
    expect(cutter.getByText('0.3.0')).toBeVisible()
    expect(cutter.getByText('Cuts a short.')).toBeVisible()
    expect(cutter.getByText(en.plugins.state.on)).toBeVisible()
    expect(cutter.getByText('Cut the short')).toBeVisible()
    expect(cutter.getByText(en.plugins.where.cuts)).toBeVisible()
    expect(cutter.getByText(en.plugins.where.score)).toBeVisible()

    const broken = within(block(main, BROKEN.executable))
    expect(broken.getByText(en.plugins.state.unusable)).toBeVisible()
    expect(
      broken.getByText(en.plugins.why.badManifest.replace('{{cause}}', 'expected value')),
    ).toBeVisible()
  })

  it('says where a plugin goes when there are none, and how one is written', async () => {
    backend.answer('list_plugins', () => [])
    const { main } = await open()

    expect(within(main).getByText(en.plugins.noneTitle)).toBeVisible()
    expect(within(main).getByText('C:/workspace/plugins')).toBeVisible()
    expect(within(main).getByRole('button', { name: en.plugins.guide })).toBeVisible()
  })

  it('looks again when told to: a plugin dropped in the folder a moment ago', async () => {
    backend.answer('list_plugins', () => [])
    const { client, main } = await open()

    backend.answer('list_plugins', () => [CUTTER])
    fireEvent.click(within(main).getByRole('button', { name: en.plugins.lookAgain }))
    await settled(client)

    expect(within(main).queryByText(en.plugins.noneTitle)).toBeNull()
    expect(block(main, CUTTER.executable)).toBeVisible()
  })

  it('turns a plugin off, and leaves it listed', async () => {
    const { client, main } = await open()

    fireEvent.click(
      within(block(main, CUTTER.executable)).getByRole('switch', { name: en.plugins.enabled }),
    )
    await settled(client)

    expect(backend.argsOf('set_plugin_enabled')).toEqual([
      { executable: CUTTER.executable, enabled: false },
    ])

    backend.answer('list_plugins', () => [{ ...CUTTER, enabled: false }])
    fireEvent.click(within(main).getByRole('button', { name: en.plugins.lookAgain }))
    await settled(client)
    expect(within(block(main, CUTTER.executable)).getByText(en.plugins.state.off)).toBeVisible()
  })

  it('shows what a run is told: what was set here, or the plugin’s default', async () => {
    const { main } = await open()
    const cutter = within(block(main, CUTTER.executable))

    expect(cutter.getByRole('textbox', { name: 'Channel' })).toHaveValue('Tide')
    expect(cutter.getByRole('textbox', { name: 'Quality' })).toHaveValue('18')
    expect(cutter.getByRole('switch', { name: 'The pointing hand' })).toBeChecked()
  })

  it('saves a setting on leaving it, and writes nothing unchanged', async () => {
    const { client, main } = await open()
    const box = () =>
      within(block(main, CUTTER.executable)).getByRole('textbox', { name: 'Channel' })

    fireEvent.blur(box())
    await settled(client)
    expect(backend.argsOf('set_plugin_setting')).toEqual([])

    fireEvent.change(box(), { target: { value: 'Sea' } })
    fireEvent.blur(box())
    await settled(client)

    expect(backend.argsOf('set_plugin_setting')).toEqual([
      { executable: CUTTER.executable, key: 'channel', value: 'Sea' },
    ])
  })

  it('types a secret unseen and shows of what stands only that it is set', async () => {
    const { client, main } = await open()
    const token = within(block(main, CUTTER.executable)).getByLabelText('API token')
    expect(token).toHaveAttribute('type', 'password')
    expect(token).toHaveValue('••••••')

    fireEvent.change(token, { target: { value: 'sk-1' } })
    fireEvent.blur(token)
    await settled(client)
    expect(backend.argsOf('set_plugin_setting')).toEqual([
      { executable: CUTTER.executable, key: 'token', value: 'sk-1' },
    ])
  })

  it('takes back only a value that was set', async () => {
    const { client, main } = await open()
    const cutter = within(block(main, CUTTER.executable))

    // `crf` and the secret were set here; `channel` and `hand` follow the
    // plugin. A secret taken back is forgotten on this machine.
    const back = cutter.getAllByRole('button', { name: en.plugins.backToDefault })
    expect(back).toHaveLength(2)

    fireEvent.click(back[0]!)
    await settled(client)

    expect(backend.argsOf('set_plugin_setting')).toEqual([
      { executable: CUTTER.executable, key: 'crf', value: null },
    ])
  })

  it('chooses a file in the system’s dialog, offering the endings the plugin reads', async () => {
    dialog.open.mockResolvedValueOnce('C:/keys/client_secret.json')
    const { client, main } = await open()
    const cutter = within(block(main, CUTTER.executable))
    expect(cutter.getByRole('textbox', { name: 'OAuth client' })).toHaveAttribute(
      'placeholder',
      en.plugins.path.noFile,
    )

    const group = cutter.getByRole('group', { name: 'OAuth client' })
    fireEvent.click(within(group).getByRole('button', { name: en.plugins.path.choose }))
    await settled(client)

    expect(dialog.open).toHaveBeenCalledWith(
      expect.objectContaining({
        directory: false,
        filters: [{ name: 'OAuth client', extensions: ['json'] }],
      }),
    )
    expect(backend.argsOf('set_plugin_setting')).toEqual([
      { executable: CUTTER.executable, key: 'client', value: 'C:/keys/client_secret.json' },
    ])
  })

  it('chooses a folder, and a path written by hand is saved on leaving', async () => {
    dialog.open.mockResolvedValueOnce(null)
    const { client, main } = await open()
    const group = within(
      within(block(main, CUTTER.executable)).getByRole('group', { name: 'Tools folder' }),
    )

    fireEvent.click(group.getByRole('button', { name: en.plugins.path.choose }))
    await settled(client)
    expect(dialog.open).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true, filters: undefined }),
    )
    expect(backend.argsOf('set_plugin_setting')).toEqual([])

    const box = group.getByRole('textbox', { name: 'Tools folder' })
    expect(box).toHaveAttribute('placeholder', en.plugins.path.noFolder)
    fireEvent.change(box, { target: { value: 'D:/MEGAcmd' } })
    fireEvent.blur(box)
    await settled(client)
    expect(backend.argsOf('set_plugin_setting')).toEqual([
      { executable: CUTTER.executable, key: 'tools', value: 'D:/MEGAcmd' },
    ])
  })

  it('sends a yes or no at once', async () => {
    const { client, main } = await open()

    fireEvent.click(
      within(block(main, CUTTER.executable)).getByRole('switch', { name: 'The pointing hand' }),
    )
    await settled(client)

    expect(backend.argsOf('set_plugin_setting')).toEqual([
      { executable: CUTTER.executable, key: 'hand', value: false },
    ])
  })
})

describe('a plugin’s word in the window’s language', () => {
  it('takes the language, then its base, then the plugin’s own word', () => {
    expect(inLanguage('ru', 'Cut', { ru: 'Нарезать' })).toBe('Нарезать')
    expect(inLanguage('ru-RU', 'Cut', { ru: 'Нарезать' })).toBe('Нарезать')
    expect(inLanguage('ru-RU', 'Cut', { 'ru-RU': 'Резать', ru: 'Нарезать' })).toBe('Резать')
    expect(inLanguage('en', 'Cut', { ru: 'Нарезать' })).toBe('Cut')
    expect(inLanguage('ru', 'Cut', {})).toBe('Cut')
  })
})
