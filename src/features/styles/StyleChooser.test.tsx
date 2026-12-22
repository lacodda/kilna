import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import type { StyleBrick, StyleType } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import en from '@/i18n/locales/en.json'
import { createQueryClient } from '@/lib/query/client'
import { keepRecent, recentStyles } from '@/lib/styleChoice'
import { StyleChooser } from '@/features/styles/StyleChooser'
import { mockBackend } from '@/test/backend'

const types = [
  {
    key: 'typography',
    label: 'Typography',
    form: 'lettering',
    families: [
      { key: 'brush', label: 'Brush and pen' },
      { key: 'digital', label: 'Digital' },
    ],
  },
] as unknown as StyleType[]

const brick = (id: string, name: string, more: Partial<StyleBrick> = {}): StyleBrick =>
  ({
    id,
    name,
    label: null,
    type_key: 'typography',
    family: 'digital',
    description: `${name}, described.`,
    when_to_use: null,
    explanation: null,
    colours: [],
    sample: 'font-size: 20px',
    reference_count: 0,
    status: 'ready',
    origin: 'set',
    set_key: id,
    source: null,
    facets: [],
    ...more,
  }) as unknown as StyleBrick

const BRICKS = [
  brick('wide', 'Wide grotesque', { facets: ['era:2020s'] }),
  brick('dry', 'Dry brush', { family: 'brush', facets: ['era:2020s'] }),
  brick('pixel', 'Pixel', { facets: ['era:1980s'] }),
  brick('free', 'Freestyle', { family: 'brush', favorite: true, facets: ['era:1980s'] }),
]

const words = en.styles.chooser

function opened(chosen: string | null = null, house: string[] = []) {
  const onPick = vi.fn()
  const backend = mockBackend({ update_style_brick: () => BRICKS[0] })
  render(
    <MemoryRouter>
      <Providers client={createQueryClient()}>
        <StyleChooser
          open
          onOpenChange={() => {}}
          label="Typography"
          title="Paper Lanterns"
          bricks={BRICKS}
          types={types}
          chosen={chosen}
          house={house}
          onPick={onPick}
        />
      </Providers>
    </MemoryRouter>,
  )
  return { onPick, backend }
}

const grid = () => screen.getByRole('list', { name: 'Typography' })
const cards = () => [...grid().querySelectorAll<HTMLElement>('[data-style-card]')]
const names = () => cards().map((one) => one.querySelector('b')?.textContent)
const stoodOn = () => cards().find((one) => one.getAttribute('aria-pressed') === 'true')
const search = () => screen.getByRole('textbox', { name: words.search })

beforeEach(() => localStorage.clear())

describe('the window a style is chosen in', () => {
  it('offers the house styles first, then the starred, on the one in place', () => {
    opened('pixel', ['dry'])
    expect(names()).toEqual(['Dry brush', 'Freestyle', 'Wide grotesque', 'Pixel'])
    expect(stoodOn()).toHaveTextContent('Pixel')
    expect(screen.getByRole('complementary', { name: words.told })).toHaveTextContent(
      'Pixel, described.',
    )
  })

  it('writes the samples in the title it is chosen for', () => {
    opened()
    expect(cards()[0]).toHaveTextContent('Paper Lanterns')
  })

  it('stands on a style at a click and takes it by its button', () => {
    const { onPick } = opened()
    fireEvent.click(cards()[2]!)
    expect(onPick).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: en.cover.brick.choose }))
    expect(onPick).toHaveBeenCalledWith('dry')
    // And remembers it as taken last.
    expect(recentStyles()).toEqual(['dry'])
  })

  it('takes a style by a second click on it', () => {
    const { onPick } = opened()
    fireEvent.click(cards()[1]!)
    expect(onPick).not.toHaveBeenCalled()
    fireEvent.click(cards()[1]!)
    expect(onPick).toHaveBeenCalledWith('wide')
  })

  it('takes the best answer of a search by Enter', async () => {
    const { onPick } = opened('pixel')
    fireEvent.change(search(), { target: { value: 'brush' } })
    // "Freestyle" is of the family Brush and pen; the name goes first.
    await waitFor(() => expect(names()).toEqual(['Dry brush', 'Freestyle']))
    fireEvent.keyDown(search(), { key: 'Enter' })
    expect(onPick).toHaveBeenCalledWith('dry')
  })

  it('walks from the search into the grid and stars by F in any layout', async () => {
    const { onPick, backend } = opened()
    fireEvent.keyDown(search(), { key: 'ArrowDown' })
    expect(cards()[0]).toHaveFocus()
    fireEvent.keyDown(cards()[0]!, { key: 'ArrowRight' })
    expect(cards()[1]).toHaveFocus()
    fireEvent.keyDown(cards()[1]!, { key: 'а', code: 'KeyF' })
    await waitFor(() =>
      expect(backend.argsOf('update_style_brick')).toEqual([
        expect.objectContaining({ id: 'wide', patch: { favorite: true } }),
      ]),
    )
    fireEvent.keyDown(cards()[1]!, { key: 'а', code: 'KeyF', ctrlKey: true })
    expect(search()).toHaveFocus()
    fireEvent.keyDown(cards()[1]!, { key: 'Enter' })
    expect(onPick).toHaveBeenCalledWith('wide')
  })

  it('narrows by a shelf and by a facet, and says when nothing is left', () => {
    keepRecent('pixel')
    opened()
    const shelves = screen.getByRole('navigation', { name: words.where })
    fireEvent.click(within(shelves).getByRole('button', { name: /Brush and pen/ }))
    expect(names()).toEqual(['Freestyle', 'Dry brush'])
    const eras = screen.getByRole('group', { name: en.styles.facets.axis.era })
    fireEvent.click(within(eras).getByRole('button', { name: en.styles.facets.values.era_1980s }))
    expect(names()).toEqual(['Freestyle'])
    fireEvent.click(within(shelves).getByRole('button', { name: new RegExp(words.shelf.recent) }))
    expect(names()).toEqual(['Pixel'])
    fireEvent.change(search(), { target: { value: 'nothing of the kind' } })
    expect(screen.getByText(words.none)).toBeInTheDocument()
  })
})
