import { X } from 'lucide-react'
import { createEvent, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import en from '@/i18n/locales/en.json'
import { dragFilesOut } from '@/lib/api/folders'
import { pictureCanvas } from '@/lib/pictureCanvas'
import { shownPath } from '@/lib/shown'
import { Picture, Pictures } from '@/components/Pictures'

vi.mock('@/lib/api/folders', async (original) => ({
  ...(await original<typeof import('@/lib/api/folders')>()),
  dragFilesOut: vi.fn(),
}))
vi.mock('@/lib/api/assets', async (original) => ({
  ...(await original<typeof import('@/lib/api/assets')>()),
  fileSrc: (path: string) => path,
  thumbSrc: (path: string) => path,
}))
vi.mock('@/lib/pictureCanvas', () => ({ pictureCanvas: vi.fn() }))

const FACE = shownPath('D:/media/face.png')
const COAT = shownPath('D:/media/coat.webp')
const LOOP = shownPath('D:/media/loop.mp4')

const look = (name: string) => en.picture.look.replace('{{name}}', name)

function shelf(roleOf?: (name: string) => string) {
  const entries = [FACE, COAT, LOOP]
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Pictures
        entries={entries}
        caption={roleOf === undefined ? undefined : (entry) => roleOf(entry.name)}
      >
        {entries.map((entry) => (
          <Picture
            key={entry.key}
            of={entry}
            across={96}
            actions={[{ key: 'own', icon: X, label: 'Take it off', onSelect: () => undefined }]}
          />
        ))}
      </Pictures>
    </QueryClientProvider>,
  )
}

const written: unknown[][] = []
class Item {
  readonly held: Record<string, Promise<Blob>>
  constructor(held: Record<string, Promise<Blob>>) {
    this.held = held
  }
}

beforeEach(() => {
  written.length = 0
  vi.stubGlobal('ClipboardItem', Item)
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: { write: (items: unknown[]) => Promise.resolve(void written.push(items)) },
  })
  vi.mocked(dragFilesOut).mockReset()
  vi.mocked(dragFilesOut).mockResolvedValue(true)
  vi.mocked(pictureCanvas).mockReset()
  vi.mocked(pictureCanvas).mockImplementation((path) =>
    Promise.resolve({
      toBlob: (take: (blob: Blob) => void) => take(new Blob([path], { type: 'image/png' })),
      toDataURL: () => `data:image/png;base64,${btoa('png')}`,
    } as unknown as HTMLCanvasElement),
  )
})
afterEach(() => {
  vi.unstubAllGlobals()
})

describe('a picture among others', () => {
  it('opens large, and the arrows walk the ones beside it', async () => {
    shelf((name) => (name === 'face.png' ? 'hero' : 'style'))
    fireEvent.click(screen.getByRole('button', { name: look('face.png') }))
    const face = await screen.findByRole('dialog', { name: 'face.png' })
    expect(within(face).getByText('1 / 3')).toBeVisible()
    expect(within(face).getByText('hero')).toBeVisible()

    fireEvent.keyDown(face, { key: 'ArrowRight' })
    const coat = await screen.findByRole('dialog', { name: 'coat.webp' })
    expect(within(coat).getByText('style')).toBeVisible()
    // Round at either end.
    fireEvent.keyDown(coat, { key: 'ArrowLeft' })
    fireEvent.keyDown(await screen.findByRole('dialog', { name: 'face.png' }), { key: 'ArrowLeft' })
    expect(await screen.findByRole('dialog', { name: 'loop.mp4' })).toBeVisible()
  })

  it('goes to the clipboard as a PNG, under any layout of letters', async () => {
    shelf()
    // Ctrl+C on a Russian keyboard: the letter there is another.
    fireEvent.keyDown(screen.getByRole('button', { name: look('coat.webp') }), {
      key: 'с',
      code: 'KeyC',
      ctrlKey: true,
    })
    await waitFor(() => expect(written).toHaveLength(1))
    const [item] = written[0] as [Item]
    expect((await item.held['image/png'])?.type).toBe('image/png')
    expect(pictureCanvas).toHaveBeenCalledWith('D:/media/coat.webp')

    // And from the viewer.
    fireEvent.click(screen.getByRole('button', { name: look('face.png') }))
    const viewer = await screen.findByRole('dialog', { name: 'face.png' })
    fireEvent.keyDown(viewer, { key: 'c', code: 'KeyC', ctrlKey: true })
    await waitFor(() => expect(written).toHaveLength(2))
    expect(pictureCanvas).toHaveBeenLastCalledWith('D:/media/face.png')
  })

  it('offers the same by the right button, then what its place adds', async () => {
    shelf()
    fireEvent.contextMenu(screen.getByRole('button', { name: look('face.png') }))
    const menu = await screen.findByRole('menu')
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((item) => item.textContent),
    ).toEqual([
      en.files.menu.view,
      en.picture.copy,
      en.folder.reveal,
      en.viewer.openOutside,
      'Take it off',
    ])
  })

  it('offers no copy of a clip, which no clipboard takes', async () => {
    shelf()
    fireEvent.contextMenu(screen.getByRole('button', { name: look('loop.mp4') }))
    const menu = await screen.findByRole('menu')
    expect(within(menu).queryByRole('menuitem', { name: en.picture.copy })).toBeNull()
  })

  it('goes out of the window once the mouse has carried it off', async () => {
    shelf()
    const face = screen.getByRole('button', { name: look('face.png') })
    const moved = (x: number) =>
      window.dispatchEvent(new MouseEvent('pointermove', { clientX: x, clientY: 10 }))

    const down = createEvent.pointerDown(face, { button: 0 })
    Object.defineProperties(down, { clientX: { value: 10 }, clientY: { value: 10 } })
    fireEvent(face, down)
    // A hand that shakes is still a click.
    moved(13)
    expect(dragFilesOut).not.toHaveBeenCalled()
    moved(30)
    await waitFor(() =>
      expect(dragFilesOut).toHaveBeenCalledWith(['D:/media/face.png'], expect.any(Array)),
    )

    // The click such a press may end in opens nothing; the keyboard's does.
    fireEvent.click(face, { detail: 1 })
    expect(screen.queryByRole('dialog')).toBeNull()
    fireEvent.click(face, { detail: 0 })
    expect(await screen.findByRole('dialog', { name: 'face.png' })).toBeVisible()
  })

  it('goes nowhere when the button is up before the drag has begun', async () => {
    let draw = () => {}
    vi.mocked(pictureCanvas).mockImplementation(
      () =>
        new Promise((resolve) => {
          draw = () => resolve({ toDataURL: () => 'data:,' } as unknown as HTMLCanvasElement)
        }),
    )
    shelf()
    const down = createEvent.pointerDown(screen.getByRole('button', { name: look('coat.webp') }), {
      button: 0,
    })
    Object.defineProperties(down, { clientX: { value: 10 }, clientY: { value: 10 } })
    fireEvent(screen.getByRole('button', { name: look('coat.webp') }), down)
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: 60, clientY: 10 }))
    window.dispatchEvent(new MouseEvent('pointerup', { clientX: 60, clientY: 10 }))
    draw()
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(dragFilesOut).not.toHaveBeenCalled()
  })
})
