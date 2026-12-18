import { describe, expect, it } from 'vitest'
import { render, screen } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import { createQueryClient } from '@/lib/query/client'
import { mockBackend } from '@/test/backend'
import { ReleaseNumbers } from '@/features/releases/ReleaseNumbers'

/*
 * How a release did, as YouTube Studio's export said (v0.160, FR-22 22.1
 * p.2) - and nothing at all when it was never read.
 */

function mount(meta: Record<string, unknown>) {
  mockBackend({})
  return render(
    <Providers client={createQueryClient()}>
      <ReleaseNumbers meta={meta} />
    </Providers>,
  )
}

describe('a release’s numbers', () => {
  it('says the numbers the export gave, and when it was read', () => {
    mount({
      analytics: {
        views: 1200,
        ctr: 6.24,
        avg_view_pct: 45.4,
        likes: 40,
        read_at: '2026-11-19T10:00:00.000Z',
        from: 'youtube_studio',
      },
    })
    expect(screen.getByText(/1,200 views · CTR 6\.2% · 45% watched · 40 likes/)).toBeInTheDocument()
    expect(screen.getByText(/read /)).toBeInTheDocument()
  })

  it('says how it grew since the reading before, and keeps every earlier one', () => {
    mount({
      analytics: {
        views: 1500,
        read_at: '2026-11-19T10:00:00.000Z',
        history: [
          { views: 400, read_at: '2026-10-30T10:00:00.000Z' },
          { views: 1200, ctr: 5, read_at: '2026-11-12T10:00:00.000Z' },
        ],
      },
    })
    expect(screen.getByText(/1,500 views · \+300 views since /)).toBeInTheDocument()
    expect(screen.getByText('2 earlier readings')).toBeInTheDocument()
    const earlier = screen.getAllByRole('listitem').map((row) => row.textContent)
    expect(earlier).toHaveLength(2)
    expect(earlier[0]).toMatch(/1,200 views · CTR 5\.0%$/)
    expect(earlier[1]).toMatch(/400 views$/)
  })

  it('says the watch time and the comments a plugin read (v0.227)', () => {
    mount({
      analytics: {
        views: 1200,
        watch_hours: 4.25,
        likes: 40,
        comments: 7,
        read_at: '2026-11-19T10:00:00.000Z',
        from: 'kilna-plugin-demo',
      },
    })
    expect(
      screen.getByText(/1,200 views · 4\.3 h watched · 40 likes · 7 comments/),
    ).toBeInTheDocument()
  })

  it('says nothing for a release never read', () => {
    const { container } = mount({ title: 'Dawn' })
    expect(container.textContent).toBe('')
  })
})
