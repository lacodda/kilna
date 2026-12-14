import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, useNavigate } from 'react-router'
import { Button } from '@/components/ui/button'
import { useLastingState } from '@/lib/session'
import { isString, oneOf } from '@/lib/sessionStore'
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

describe('state that lasts the session (v0.195)', () => {
  it('keeps what is set for the session, and carries it to a new entry', () => {
    mount()
    expect(shown('day')).toBe('today')
    fireEvent.click(screen.getByRole('button', { name: 'turn' }))
    fireEvent.click(screen.getByRole('button', { name: 'plans' }))
    fireEvent.click(screen.getByRole('button', { name: 'new entry' }))

    expect(shown('day')).toBe('january')
    expect(shown('pane')).toBe('plans')
    expect(JSON.parse(sessionStorage.getItem('kilna.lasting.probe.day') ?? 'null')).toBe('january')
  })

  it('reads a value of the wrong shape as the default', () => {
    sessionStorage.setItem('kilna.lasting.probe.day', JSON.stringify(42))
    sessionStorage.setItem('kilna.lasting.probe.pane', JSON.stringify('works-from-an-older-build'))
    sessionStorage.setItem('kilna.lasting.other', '{not json')
    mount()
    expect(shown('day')).toBe('today')
    expect(shown('pane')).toBe('queue')
  })

  it('reads back what the session kept, when the screen is drawn anew', () => {
    sessionStorage.setItem('kilna.lasting.probe.day', JSON.stringify('march'))
    mount()
    expect(shown('day')).toBe('march')
  })
})
