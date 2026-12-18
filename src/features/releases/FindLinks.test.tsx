import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Providers } from '@/app/Providers'
import type { FoundLinks, KeptLinks } from '@/lib/api/types'
import { createQueryClient } from '@/lib/query/client'
import type { Publisher } from '@/lib/publishers'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend, type Handler } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'
import { FindLinks } from './FindLinks'

/*
 * The space's releases found on a plugin's platform (v0.226): read once,
 * what was found ticked, and only what the person leaves ticked kept - what
 * could not be told apart said and left alone.
 */

const DEMO: Publisher = {
  executable: 'kilna-plugin-demo',
  service: 'Demo',
  offers: ['check', 'links'],
}

const FOUND: FoundLinks = {
  releases: 5,
  links: [
    {
      release: 'r1',
      work_title: 'Dawn',
      door: 'YouTube',
      date: '2027-02-02',
      url: 'https://demo.example/a1',
      out_on: '2027-02-02',
      title: 'Dawn (Live)',
    },
    {
      release: 'r2',
      work_title: 'Dusk',
      door: 'YouTube',
      date: '2027-02-05',
      url: 'https://demo.example/a2',
    },
  ],
  left: [{ title: 'Noon', why: 'two videos of that title, neither on its day' }],
}

function mount(answers: Record<string, Handler>) {
  const workspace = studio()
  const backend = mockBackend({ ...answersFor(workspace), ...answers })
  const onClose = vi.fn()
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <FindLinks publisher={DEMO} onClose={onClose} />
      </ProfileContext.Provider>
    </Providers>,
  )
  return { backend, onClose }
}

describe('links found on a plugin platform', () => {
  it('keeps only what is left ticked, and says what was left alone', async () => {
    const { backend, onClose } = mount({
      find_links: () => FOUND,
      keep_links: () => ({ out: 1, linked: 0, refused: [] }) satisfies KeptLinks,
    })

    expect(
      await screen.findByText(
        en.publish.links.found_other.replace('{{service}}', 'Demo').replace('{{count}}', '2'),
      ),
    ).toBeInTheDocument()
    expect(screen.getByText('Dawn (Live)')).toBeInTheDocument()
    expect(screen.getByText('Noon')).toBeInTheDocument()
    expect(backend.argsOf('find_links')).toHaveLength(1)
    expect(backend.argsOf('find_links')[0]).toMatchObject({ executable: DEMO.executable })

    fireEvent.click(screen.getByRole('checkbox', { name: /Dusk/ }))
    fireEvent.click(
      screen.getByRole('button', { name: en.publish.links.keep_one.replace('{{count}}', '1') }),
    )

    await waitFor(() => expect(onClose).toHaveBeenCalled())
    expect(backend.argsOf('keep_links')).toEqual([
      {
        executable: DEMO.executable,
        links: [{ release: 'r1', url: 'https://demo.example/a1', out_on: '2027-02-02' }],
      },
    ])
  })

  it('says there is nothing to link, and offers nothing to keep', async () => {
    mount({ find_links: () => ({ releases: 3, links: [], left: [] }) satisfies FoundLinks })

    expect(
      await screen.findByText(
        en.publish.links.none_other.replace('{{count}}', '3').replace('{{service}}', 'Demo'),
      ),
    ).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Keep/ })).toBeNull()
  })
})
