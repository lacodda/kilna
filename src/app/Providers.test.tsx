import { act, render, waitFor } from '@testing-library/react'
import { useQuery } from '@tanstack/react-query'
import { afterEach, expect, it, vi } from 'vitest'
import { Providers } from '@/app/Providers'
import i18n from '@/i18n'
import { createQueryClient } from '@/lib/query/client'
import { queries } from '@/lib/query/queries'
import { mockBackend } from '@/test/backend'

afterEach(async () => {
  await i18n.changeLanguage('en')
  vi.restoreAllMocks()
})

function Asking() {
  useQuery(queries.plugins())
  return null
}

/* A plugin says itself in the language it is asked in (v1.40, ADR 0216), so a
   window that changes its language asks again - and only then. */
it('asks the plugins again when the window speaks another language', async () => {
  const backend = mockBackend({ list_plugins: () => [], window_language: () => null })
  render(
    <Providers client={createQueryClient()}>
      <Asking />
    </Providers>,
  )
  await waitFor(() => expect(backend.argsOf('list_plugins')).toHaveLength(1))

  await act(async () => {
    await i18n.changeLanguage('ru')
  })
  await waitFor(() => expect(backend.argsOf('list_plugins')).toHaveLength(2))
})
