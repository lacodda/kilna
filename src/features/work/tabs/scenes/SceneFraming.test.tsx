import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, within } from '@testing-library/react'
import type { Framing, Scene, ScenePatch, SceneFrameView } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { SceneFraming } from '@/features/work/tabs/scenes/SceneFraming'
import { createQueryClient } from '@/lib/query/client'
import { ProfileContext } from '@/lib/useProfile'
import { mockBackend } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * A scene stages its shot in the window (v0.174, FR-07 7.2): what it is of,
 * its disc, its own bricks and its movements - each once only an agent's.
 */

const FRAMED: Framing = {
  layout: 'masthead',
  column: 'centre',
  row: 'middle',
  size: 'large',
  crop: 'bust',
  place: 'top',
  depth: 'back',
}

function mounted(view: Partial<SceneFrameView>, onPatch: (patch: ScenePatch) => void) {
  const workspace = studio()
  const scene: Scene = {
    ...workspace.scenes[0]!,
    framing: FRAMED,
    staging: { subject: null, disc: null, ground: null },
  }
  mockBackend({
    ...answersFor(workspace),
    scene_frame_view: () =>
      ({
        still: 'FRAME: a wide 16:9 video frame. SCENE: a lantern.',
        negative: '',
        format: '16:9',
        scheme: {
          width: 177.78,
          height: 100,
          colours: { background: '#EFEBE3', figure: '#57525F', ink: '#121114', accent: '#9D9A94' },
          shapes: [],
          hero: { x: 0, y: 0, w: 10, h: 10 },
          beside: [],
          cut: [],
          zones: [],
          mark: null,
        },
        layouts: [],
        block: 'still',
        loop: 'LOOP (8 s): the lantern sways.',
        problems: [],
        subject: 'person',
        cast_subject: 'person',
        cover_disc: false,
        cover_accent: true,
        palette: [],
        ...view,
      }) satisfies SceneFrameView,
  })
  render(
    <Providers client={createQueryClient()}>
      <ProfileContext.Provider value={workspace.profile}>
        <SceneFraming scene={scene} onPatch={onPatch} />
      </ProfileContext.Provider>
    </Providers>,
  )
}

describe("a scene's staging", () => {
  it('is of what its cast says until told otherwise', async () => {
    const onPatch = vi.fn()
    mounted({}, onPatch)
    const subject = await screen.findByRole('radiogroup', { name: en.scenes.staging.subject })
    const byCast = en.scenes.staging.byCast.replace('{{subject}}', en.cover.subject.person)
    expect(await within(subject).findByRole('radio', { name: byCast })).toHaveAttribute(
      'aria-checked',
      'true',
    )
    fireEvent.click(within(subject).getByRole('radio', { name: en.cover.subject.object }))
    expect(onPatch).toHaveBeenCalledWith({
      staging: { subject: 'object', disc: null, ground: null },
    })
  })

  it("says the frame in a thing's words when the shot is of a thing", async () => {
    mounted({ subject: 'object' }, () => {})
    expect(await screen.findByText(en.cover.framing.whereThing)).toBeInTheDocument()
    expect(screen.queryByText(en.cover.framing.where)).toBeNull()
  })

  it("takes a disc of its own over the cover's", async () => {
    const onPatch = vi.fn()
    mounted({}, onPatch)
    fireEvent.click(await screen.findByRole('switch', { name: en.cover.accent.disc }))
    expect(onPatch).toHaveBeenCalledWith({
      staging: { subject: null, disc: true, ground: null },
    })
  })

  it('shows the loop its movements make, to copy', async () => {
    mounted({}, () => {})
    expect(await screen.findByText('LOOP (8 s): the lantern sways.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.scenes.framing.copyLoop })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: en.frame.addMovement })).toBeInTheDocument()
  })
})
