import { describe, expect, it } from 'vitest'
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes, useLocation, useNavigate } from 'react-router'
import { Button } from '@/components/ui/button'
import { homeOf, JUMP, leadsTo, useEntryState, useKeptScroll, useTrail, wayBack } from '@/lib/trail'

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

function screens(first: string) {
  render(
    <MemoryRouter initialEntries={[first]}>
      <Trail />
      <Probe />
      <Routes>
        <Route
          path="/counter"
          element={
            <>
              <Counter />
              <List />
            </>
          }
        />
        <Route path="/works/:id" element={<p>a work</p>} />
      </Routes>
    </MemoryRouter>,
  )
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
