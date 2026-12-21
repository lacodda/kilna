import { describe, expect, it } from 'vitest'
import type { FileEntry } from '@/lib/fileList'
import { fitName, heldNames, planOf } from './RenameChosen'

const FOLDER = 'C:\\media\\Harbour'

const file = (relative: string): FileEntry => ({
  key: relative,
  name: relative.split('/').pop() ?? relative,
  path: `${FOLDER}\\${relative.replaceAll('/', '\\')}`,
  ending: relative.split('.').pop() ?? '',
  category: 'other',
  place: relative.includes('/') ? relative.slice(0, relative.lastIndexOf('/')) : '',
  roles: [],
  size: 1,
  lies: 'folder',
  relative,
})

describe('files chosen named again (v0.263)', () => {
  it('numbers them in order, padded, each keeping its ending and its folder', () => {
    const files = Array.from({ length: 10 }, (_, at) => file(`takes/IMG_${at}.PNG`))
    const plan = planOf(files, 'Harbour', 1, new Set())
    expect(plan[0]).toMatchObject({
      to: `${FOLDER}\\takes\\Harbour 01.PNG`,
      to_relative: 'takes/Harbour 01.PNG',
      taken: false,
    })
    expect(plan[9]?.to_relative).toBe('takes/Harbour 10.PNG')
  })

  it('gives a single file the name alone, and leaves out one called so already', () => {
    expect(planOf([file('raw.wav')], ' Mix ', 1, new Set())[0]?.to_relative).toBe('Mix.wav')
    expect(planOf([file('Mix.wav')], 'Mix', 1, new Set())).toEqual([])
  })

  it('marks a name another file of the folder has, but not the file’s own in another case', () => {
    const entries = [file('a.png'), file('b.png'), file('Shot 2.png')]
    const held = heldNames(entries)
    const plan = planOf([file('a.png'), file('b.png')], 'Shot', 1, held)
    expect(plan.map((one) => one.taken)).toEqual([false, true])
    expect(planOf([file('shot.png')], 'Shot', 1, heldNames([file('shot.png')]))[0]?.taken).toBe(
      false,
    )
  })

  it('offers a work’s title as a name a file can take', () => {
    expect(fitName('What now? / Part 2: the end.')).toBe('What now Part 2 the end')
  })
})
