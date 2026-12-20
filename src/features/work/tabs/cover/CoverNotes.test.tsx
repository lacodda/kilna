import { describe, expect, it } from 'vitest'
import { render, screen } from '@testing-library/react'
import type { Asset, CoverReference, Profile } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { CoverReferences } from '@/features/work/tabs/cover/CoverNotes'
import { createQueryClient } from '@/lib/query/client'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The pictures a cover hands the generator (v0.254): a hero's say whose
 * likeness they are, in the order the prompt names the heroes, and a limit
 * the profile says is counted against.
 */

function reference(id: string, role: string, of?: string): CoverReference {
  const asset = {
    id,
    path: `C:/media/${id}.png`,
    kind: 'portrait',
    label: null,
    original_name: `${id}.png`,
  } as unknown as Asset
  return { asset, role, ...(of === undefined ? {} : { of }) }
}

function mounted(references: CoverReference[], most: number | null) {
  const workspace = studio()
  mockBackend(answersFor(workspace))
  const profile: Profile = {
    ...workspace.profile,
    config: { ...workspace.profile.config, cover_references: most },
  }
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={profile}>
        <CoverReferences references={references} />
      </ProfileContext.Provider>
    </Providers>,
  )
}

const handed = [
  reference('wren', 'hero', 'Wren'),
  reference('otto', 'hero', 'Otto'),
  reference('mark', 'mark'),
]

describe('the pictures handed to the generator', () => {
  it('says whose likeness each hero picture is', () => {
    mounted(handed, null)
    expect(screen.getByText(`${en.cover.references.role.hero} · Wren`)).toBeVisible()
    expect(screen.getByText(`${en.cover.references.role.hero} · Otto`)).toBeVisible()
    expect(screen.getByText(en.cover.references.role.mark)).toBeVisible()
    expect(screen.queryByText(/the generator takes/)).toBeNull()
  })

  it('counts them against what the generator takes, and marks too many', () => {
    mounted(handed, 2)
    const count = screen.getByText(
      en.cover.references.of.replace('{{handed}}', '3').replace('{{most}}', '2'),
    )
    expect(count).toHaveClass('text-warn')
  })

  it('says the count quietly when they fit', () => {
    mounted(handed, 4)
    const count = screen.getByText(
      en.cover.references.of.replace('{{handed}}', '3').replace('{{most}}', '4'),
    )
    expect(count).not.toHaveClass('text-warn')
  })
})
