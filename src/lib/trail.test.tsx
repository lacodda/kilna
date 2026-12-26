import { describe, expect, it, vi } from 'vitest'
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { Link, MemoryRouter, Route, Routes, useLocation, useNavigate } from 'react-router'
import { Button } from '@/components/ui/button'
import {
  doorTo,
  generationOf,
  homeOf,
  JUMP,
  leadsTo,
  useEntryState,
  useKeptScroll,
  useTrail,
  WALKED,
  wayBack,
} from '@/lib/trail'
import { useLastingState } from '@/lib/lasting'

/*
 * The window's history keeps what each of its entries was (v0.194): where it
 * was opened from, how far its lists were scrolled, which row it was left
 * by, and the screen's own state.
 */

/** Keeps the trail, above every screen, as the app does. */
function Trail() {
  useTrail()
  return null
}

/** Where the open entry leads back to, and the rail entry it lights. */
function Probe() {
  const location = useLocation()
  const navigate = useNavigate()
  const way = wayBack(location.key)
  return (
    <div>
      <output aria-label="at">{location.pathname}</output>
      <output aria-label="way">{way === undefined ? 'none' : `${way.path} ${way.steps}`}</output>
      <output aria-label="home">{homeOf(location.key, location.pathname)}</output>
      {[
        ['push', (to: string) => navigate(to)],
        ['replace', (to: string) => navigate(to, { replace: true })],
        ['jump', (to: string) => navigate(to, { state: JUMP })],
      ].map(([how, go]) => (
        <input
          key={how as string}
          aria-label={how as string}
          onKeyDown={(event) => {
            if (event.key === 'Enter') (go as (to: string) => void)(event.currentTarget.value)
          }}
        />
      ))}
      <Button onClick={() => void navigate(-1)}>back</Button>
    </div>
  )
}

function go(how: 'push' | 'replace' | 'jump', to: string) {
  const field = screen.getByLabelText(how)
  fireEvent.change(field, { target: { value: to } })
  fireEvent.keyDown(field, { key: 'Enter' })
}

const read = (name: string) => screen.getByLabelText(name).textContent

function walk(first: string) {
  render(
    <MemoryRouter initialEntries={[first]}>
      <Trail />
      <Probe />
    </MemoryRouter>,
  )
}

describe('the way back', () => {
  it('leads a work back to the screen it was opened from, one step back', () => {
    walk('/calendar')
    go('push', '/works/a')
    expect(read('way')).toBe('/calendar 1')
    expect(read('home')).toBe('/calendar')
  })

  it('keeps it when a tab is changed in place, and walks past a tab linked to', () => {
    walk('/dashboard')
    go('push', '/works/a')
    go('replace', '/works/a/files')
    expect(read('way')).toBe('/dashboard 1')
    // A link from one tab to another of the same work adds an entry: the
    // way back walks past it.
    go('push', '/works/a/score')
    expect(read('way')).toBe('/dashboard 2')
    expect(read('home')).toBe('/dashboard')
  })

  it('leads a work opened from another back to that one, the rail still on the screen', () => {
    walk('/calendar')
    go('push', '/works/a')
    go('push', '/works/b/overview')
    expect(read('way')).toBe('/works/a 1')
    expect(read('home')).toBe('/calendar')
  })

  it('leads a jump, and an entry it has no story for, to the catalogue', () => {
    walk('/calendar')
    go('jump', '/works/a')
    expect(read('way')).toBe('none')
    expect(read('home')).toBe('/catalogue')

    // The same work's other tabs belong to the jump too.
    go('push', '/works/a/score')
    expect(read('way')).toBe('none')
  })

  it('has none for the first entry', () => {
    walk('/works/a')
    expect(read('way')).toBe('none')
    expect(read('home')).toBe('/catalogue')
  })

  it('finds the entry again on the way back through the history', () => {
    walk('/calendar')
    go('push', '/works/a')
    go('push', '/works/b')
    fireEvent.click(screen.getByRole('button', { name: 'back' }))
    expect(read('at')).toBe('/works/a')
    expect(read('way')).toBe('/calendar 1')
  })
})

describe('a row an address leads to', () => {
  it('is the one the entry was left for, on any of its tabs, and no other', () => {
    expect(leadsTo('/works/a', '/works/a')).toBe(true)
    expect(leadsTo('/works/a', '/works/a/files')).toBe(true)
    expect(leadsTo('/works/a', '/works/a?version=2')).toBe(true)
    expect(leadsTo('/works/a', '/works/ab')).toBe(false)
  })
})

/** A screen with state of its own, kept on its entry. */
function Counter() {
  const [count, setCount] = useEntryState('count', 0)
  return <Button onClick={() => setCount((before) => before + 1)}>{`count ${count}`}</Button>
}

/** A list in a box that scrolls, its rows leading to works. */
function List() {
  const box = useKeptScroll('list')
  return (
    <div ref={box} aria-label="list" role="group">
      {['a', 'b', 'c'].map((id) => (
        <a key={id} href={`/works/${id}`} data-goes={`/works/${id}`}>
          {id}
        </a>
      ))}
    </div>
  )
}

const isNumber = (value: unknown): value is number => typeof value === 'number'

/** A count the session keeps, as a screen's filter is kept. */
function Lasting() {
  const [count, setCount] = useLastingState('lasting', isNumber, 0)
  return <Button onClick={() => setCount((before) => before + 1)}>{`lasting ${count}`}</Button>
}

/** The rail's way to the counter screen, as the rail draws it. */
function Rail() {
  const { pathname } = useLocation()
  const door = doorTo('counter', pathname)
  return (
    <Link to={door.to} state={door.state}>
      rail
    </Link>
  )
}

/** The screen's box, drawn anew when the screen is started afresh - as the app draws it. */
function Box({ children }: { children: ReactNode }) {
  const { pathname } = useLocation()
  const at = pathname.split('/')[1] ?? ''
  return <div key={`${at}:${generationOf(at)}`}>{children}</div>
}

function screens(first: string) {
  render(
    <MemoryRouter initialEntries={[first]}>
      <Trail />
      <Probe />
      <Rail />
      <Box>
        <Routes>
          <Route
            path="/counter/:item?"
            element={
              <>
                <Counter />
                <Lasting />
                <List />
              </>
            }
          />
          <Route path="/works/:id" element={<p>a work</p>} />
        </Routes>
      </Box>
    </MemoryRouter>,
  )
}

/** Scrolls the list as a reader would. */
function scrollList(top: number) {
  const box = screen.getByRole('group', { name: 'list' })
  act(() => {
    box.scrollTop = top
    box.dispatchEvent(new Event('scroll'))
  })
}

describe("an entry's own state", () => {
  it('is found again coming back, and starts fresh on a new visit', () => {
    screens('/counter')
    fireEvent.click(screen.getByRole('button', { name: 'count 0' }))
    fireEvent.click(screen.getByRole('button', { name: 'count 1' }))

    go('push', '/works/a')
    expect(screen.queryByRole('button', { name: /^count/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'back' }))
    expect(screen.getByRole('button', { name: 'count 2' })).toBeVisible()

    // Going there again from elsewhere is a new entry, and a new visit.
    go('push', '/works/b')
    go('push', '/counter')
    expect(screen.getByRole('button', { name: 'count 0' })).toBeVisible()
  })
})

describe("an entry's scroll", () => {
  it('is put back coming back, and the row it was left by is marked', async () => {
    screens('/counter')
    const box = screen.getByRole('group', { name: 'list' })
    act(() => {
      box.scrollTop = 300
      box.dispatchEvent(new Event('scroll'))
    })

    go('push', '/works/b/files')
    fireEvent.click(screen.getByRole('button', { name: 'back' }))

    const again = screen.getByRole('group', { name: 'list' })
    expect(again).not.toBe(box)
    await waitFor(() => expect(again.scrollTop).toBe(300))
    await waitFor(() => expect(screen.getByText('b')).toHaveAttribute('data-left'))
    expect(screen.getByText('a')).not.toHaveAttribute('data-left')
  })

  it('is found again among the rows that come after the first ones (v0.245)', async () => {
    screens('/counter')
    scrollList(300)
    go('push', '/works/b/files')

    // The list as it is drawn first, short of some rows: the row it was left
    // by is far from where it stood, and the box is taken to it.
    let height = 400
    const tall = vi
      .spyOn(HTMLElement.prototype, 'scrollHeight', 'get')
      .mockImplementation(() => height)
    const shown = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (
      this: Element,
    ) {
      if (height === 400) this.parentElement!.scrollTop = 80
    })
    fireEvent.click(screen.getByRole('button', { name: 'back' }))
    const again = screen.getByRole('group', { name: 'list' })
    await waitFor(() => expect(again.scrollTop).toBe(80))

    // The rest of its rows arrive.
    height = 900
    await waitFor(() => expect(again.scrollTop).toBe(300))

    // Moved by anything else, it is let go of.
    again.scrollTop = 120
    await new Promise((resolve) => setTimeout(resolve, 60))
    height = 1200
    await new Promise((resolve) => setTimeout(resolve, 60))
    expect(again.scrollTop).toBe(120)
    tall.mockRestore()
    shown.mockRestore()
  })

  it('starts at the top on a new visit, with nothing marked', () => {
    screens('/counter')
    const box = screen.getByRole('group', { name: 'list' })
    act(() => {
      box.scrollTop = 300
      box.dispatchEvent(new Event('scroll'))
    })
    go('push', '/works/b')
    go('push', '/counter')

    const fresh = screen.getByRole('group', { name: 'list' })
    expect(fresh.scrollTop).toBe(0)
    expect(screen.getByText('b')).not.toHaveAttribute('data-left')
  })
})

describe('a screen come back to from the rail (v0.197)', () => {
  it('is as it was left: the item open, its state, its lists and the row left by', async () => {
    screens('/counter')
    fireEvent.click(screen.getByRole('button', { name: 'count 0' }))
    fireEvent.click(screen.getByRole('button', { name: 'count 1' }))
    scrollList(300)
    // An item opened beside the list: the list stays, and so does its place.
    go('push', '/counter/x')
    go('push', '/works/b')

    fireEvent.click(screen.getByRole('link', { name: 'rail' }))
    expect(read('at')).toBe('/counter/x')
    expect(screen.getByRole('button', { name: 'count 2' })).toBeVisible()
    await waitFor(() => expect(screen.getByRole('group', { name: 'list' }).scrollTop).toBe(300))
    await waitFor(() => expect(screen.getByText('b')).toHaveAttribute('data-left'))
    // A new entry rather than a step back: back leads to the work.
    fireEvent.click(screen.getByRole('button', { name: 'back' }))
    expect(read('at')).toBe('/works/b')
  })

  it('pressed again while open, starts afresh - and the session forgets what it kept', () => {
    screens('/counter')
    fireEvent.click(screen.getByRole('button', { name: 'count 0' }))
    fireEvent.click(screen.getByRole('button', { name: 'lasting 0' }))
    scrollList(300)
    go('push', '/counter/x')

    fireEvent.click(screen.getByRole('link', { name: 'rail' }))
    expect(read('at')).toBe('/counter')
    expect(screen.getByRole('button', { name: 'count 0' })).toBeVisible()
    expect(screen.getByRole('button', { name: 'lasting 0' })).toBeVisible()
    expect(screen.getByRole('group', { name: 'list' }).scrollTop).toBe(0)

    // What the session keeps starts again from there.
    go('push', '/works/b')
    go('push', '/counter')
    expect(screen.getByRole('button', { name: 'lasting 0' })).toBeVisible()
  })

  it('leads to the screen at its start when it was never open', () => {
    screens('/works/a')
    expect(screen.getByRole('link', { name: 'rail' })).toHaveAttribute('href', '/counter')
  })
})

describe('a list beside the item it opened', () => {
  it('is found where it stood on the way back to the item', async () => {
    screens('/counter')
    scrollList(300)
    go('push', '/counter/x')
    go('push', '/works/b')
    fireEvent.click(screen.getByRole('button', { name: 'back' }))
    expect(read('at')).toBe('/counter/x')
    await waitFor(() => expect(screen.getByRole('group', { name: 'list' }).scrollTop).toBe(300))
  })
})

describe('what goes with a walk', () => {
  function Card() {
    const [staged, setStaged] = useEntryState(`${WALKED}staged`, false)
    const [open, setOpen] = useEntryState('open', false)
    return (
      <div>
        <output aria-label="staged">{String(staged)}</output>
        <output aria-label="open">{String(open)}</output>
        <Button onClick={() => setStaged(true)}>stage</Button>
        <Button onClick={() => setOpen(true)}>unfold</Button>
      </div>
    )
  }

  it('is what was named for it: the rest of a card starts fresh on the next work (v0.235)', () => {
    function Walked() {
      const location = useLocation()
      return <Card key={location.pathname} />
    }
    render(
      <MemoryRouter initialEntries={['/catalogue']}>
        <Trail />
        <Probe />
        <Walked />
      </MemoryRouter>,
    )
    go('push', '/works/a/cover')
    fireEvent.click(screen.getByText('stage'))
    fireEvent.click(screen.getByText('unfold'))
    expect([read('staged'), read('open')]).toEqual(['true', 'true'])

    go('replace', '/works/b/cover')
    expect([read('staged'), read('open')]).toEqual(['true', 'false'])

    // Another tab of the same work is the same card, and so is the way back
    // to the first (v1.38).
    fireEvent.click(screen.getByText('unfold'))
    go('replace', '/works/b/score')
    go('replace', '/works/b/cover')
    expect([read('staged'), read('open')]).toEqual(['true', 'true'])

    // Opened from a list anew, a card is a card again.
    go('push', '/catalogue')
    go('push', '/works/b/cover')
    expect([read('staged'), read('open')]).toEqual(['false', 'false'])
  })
})
