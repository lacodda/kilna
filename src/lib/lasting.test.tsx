import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, useNavigate } from 'react-router'
import { Button } from '@/components/ui/button'
import { useLastingState } from '@/lib/lasting'
import { fromSpace, isString, keepInSpace, oneOf } from '@/lib/spaceStore'
import { useTrail } from '@/lib/trail'

function Trail() {
  useTrail()
  return null
}

/** A lasting value, a way to change it and a way to start a new entry. */
function Probe() {
  const [day, setDay] = useLastingState('probe.day', isString, 'today')
  const [pane, setPane] = useLastingState('probe.pane', oneOf('queue', 'plans'), 'queue')
  const navigate = useNavigate()
  return (
    <div>
      <output aria-label="day">{day}</output>
      <output aria-label="pane">{pane}</output>
      <Button onClick={() => setDay('january')}>turn</Button>
      <Button onClick={() => setPane('plans')}>plans</Button>
      <Button onClick={() => navigate('/elsewhere')}>new entry</Button>
    </div>
  )
}

function mount() {
  return render(
    <MemoryRouter>
      <Trail />
      <Probe />
    </MemoryRouter>,
  )
}

const shown = (name: string) => screen.getByRole('status', { name }).textContent

describe('state that lasts (v0.195, v0.245)', () => {
  it('keeps what is set, and carries it to a new entry', () => {
    mount()
    expect(shown('day')).toBe('today')
    fireEvent.click(screen.getByRole('button', { name: 'turn' }))
    fireEvent.click(screen.getByRole('button', { name: 'plans' }))
    fireEvent.click(screen.getByRole('button', { name: 'new entry' }))

    expect(shown('day')).toBe('january')
    expect(shown('pane')).toBe('plans')
    expect(fromSpace('probe.day', isString)).toBe('january')
  })

  it('reads a value of the wrong shape as the default', () => {
    keepInSpace('probe.day', 42)
    keepInSpace('probe.pane', 'works-from-an-older-build')
    mount()
    expect(shown('day')).toBe('today')
    expect(shown('pane')).toBe('queue')
  })

  it('reads back what was kept, when the screen is drawn anew', () => {
    keepInSpace('probe.day', 'march')
    mount()
    expect(shown('day')).toBe('march')
  })
})
