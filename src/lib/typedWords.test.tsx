import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { ChannelField } from '@/features/comments/ChannelField'

/*
 * A box whose words are the value, with a list that only offers some
 * (v0.179): typed past the last suggestion, the words stay. Until then the
 * list closing wiped a channel nobody had used yet.
 */

function Field() {
  const [value, setValue] = useState('')
  return <ChannelField value={value} onChange={setValue} known={['YouTube', 'Telegram']} />
}

describe('words typed past what is offered', () => {
  it('stay once the list has closed', async () => {
    render(<Field />)
    const box = screen.getByRole('combobox')
    fireEvent.focus(box)
    fireEvent.change(box, { target: { value: 'You' } })
    expect(await screen.findByRole('option', { name: 'YouTube' })).toBeInTheDocument()

    fireEvent.change(box, { target: { value: 'Young listeners' } })
    await waitFor(() => expect(screen.queryByRole('option')).toBeNull())
    // The list lets go of the box a moment after its last item is gone.
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(box).toHaveValue('Young listeners')
  })

  it('give way to the one picked', async () => {
    render(<Field />)
    const box = screen.getByRole('combobox')
    fireEvent.focus(box)
    fireEvent.change(box, { target: { value: 'tel' } })
    fireEvent.click(await screen.findByRole('option', { name: 'Telegram' }))
    expect(box).toHaveValue('Telegram')
  })
})
