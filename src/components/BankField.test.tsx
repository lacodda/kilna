import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import type { BankOffer } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { BankField } from '@/components/BankField'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend, type Backend } from '@/test/backend'

/*
 * A work's field that names an item of the bank (v0.179, FR-20 20.2): the
 * items are offered where it is written, in the order the backend gives them,
 * and one that is not free says why. The field takes any other words too.
 */

const offer = (name: string, over: Partial<BankOffer> = {}): BankOffer => ({
  fact_id: `f-${name.toLowerCase()}`,
  name,
  group: null,
  attributes: [],
  state: 'available',
  until: null,
  claimed_by: null,
  ...over,
})

const OFFERS = [
  offer('Joik', { group: 'Sapmi', attributes: ['voice', 'drum'] }),
  offer('Fado', { claimed_by: { work_id: 'w-waiting', title: 'Waiting' } }),
  offer('Mande', { state: 'cooldown', until: '2027-04' }),
  offer('Gnawa', { state: 'locked' }),
]

let backend: Backend
let kept: (string | null)[]

beforeEach(() => {
  kept = []
  backend = mockBackend({ bank_offers: () => OFFERS })
})

afterEach(() => {
  vi.restoreAllMocks()
})

function draw(value: string | null = null) {
  const field = (stored: string | null) => (
    <Providers client={client}>
      <BankField
        workId="w-mine"
        field="tradition"
        label="Tradition"
        value={stored}
        onCommit={(next) => kept.push(next)}
      />
    </Providers>
  )
  const client = createQueryClient()
  const view = render(field(value))
  return { stored: (next: string | null) => view.rerender(field(next)) }
}

/** The box, entered. */
function enter(): HTMLInputElement {
  const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Tradition' })
  fireEvent.focus(box)
  return box
}

const offered = async () => (await screen.findAllByRole('option')).map((one) => one.textContent)

/** Typed the way a browser types: with the event a key gives. */
const type = (box: HTMLInputElement, value: string) =>
  fireEvent.input(box, { target: { value }, inputType: 'insertText' })

describe('a field that names an item of the bank', () => {
  it('asks for the items once it is entered, and says why one is not free', async () => {
    draw()
    expect(backend.argsOf('bank_offers')).toHaveLength(0)
    enter()
    expect(await offered()).toEqual([
      'JoikSapmi · voice · drum',
      'Fadonamed by “Waiting”, which is not out yet',
      'Manderesting until 2027-04',
      'Gnawalocked',
    ])
    expect(backend.argsOf('bank_offers')).toEqual([{ workId: 'w-mine', field: 'tradition' }])
  })

  it('writes the item picked, once, and nothing to the bank', async () => {
    draw('Fado')
    const box = enter()
    // The words that stand do not narrow the list: it opens to be changed.
    expect(await offered()).toHaveLength(4)
    fireEvent.click(screen.getByRole('option', { name: /^Joik/ }))
    fireEvent.blur(box)
    expect(kept).toEqual(['Joik'])
    expect(backend.calls.map((call) => call.cmd)).toEqual(['bank_offers'])
  })

  it('narrows as it is typed, by an attribute as well as a name', async () => {
    draw()
    const box = enter()
    await offered()
    type(box, 'drum')
    expect(await offered()).toEqual(['JoikSapmi · voice · drum'])
  })

  it('keeps words no bank has, and puts back what stood on Escape', async () => {
    const { stored } = draw('Fado')
    const box = enter()
    await offered()
    type(box, 'Throat singing')
    await vi.waitFor(() => expect(screen.queryAllByRole('option')).toHaveLength(0))
    // The list closing must not take the words with it: it is let go of a
    // moment after its last item is.
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(box).toHaveValue('Throat singing')
    fireEvent.blur(box)
    expect(kept).toEqual(['Throat singing'])

    stored('Throat singing')
    fireEvent.focus(box)
    type(box, 'Something else')
    fireEvent.keyDown(box, { key: 'Escape' })
    expect(box).toHaveValue('Throat singing')
    fireEvent.blur(box)
    expect(kept).toHaveLength(1)

    // Emptied, the field is empty rather than an empty word.
    fireEvent.focus(box)
    type(box, '')
    fireEvent.blur(box)
    expect(kept).toEqual(['Throat singing', null])
  })
})
