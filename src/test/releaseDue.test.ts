import { execFileSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'

/**
 * What CI puts out by itself (ADR 0191): the script that says so is run on a
 * repository of its own, with an origin beside it.
 */
const SCRIPT = resolve('tools/release-due.mjs')

// Every step here is a git of its own, which Windows is slow to start.
vi.setConfig({ testTimeout: 20_000, hookTimeout: 20_000 })

let dir: string
let repo: string

const git = (...args: string[]) =>
  execFileSync('git', ['-c', 'user.name=Ada', '-c', 'user.email=ada@example.com', ...args], {
    cwd: repo,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  })

const commit = (subject: string) => git('commit', '--quiet', '--allow-empty', '-m', subject)

function number(version: string, bundled = version) {
  writeFileSync(join(repo, 'package.json'), JSON.stringify({ version }))
  writeFileSync(join(repo, 'src-tauri/tauri.conf.json'), JSON.stringify({ version: bundled }))
  git('add', '.')
}

function asked() {
  const outputs = join(dir, 'outputs')
  writeFileSync(outputs, '')
  execFileSync('node', [SCRIPT], {
    cwd: repo,
    env: { ...process.env, GITHUB_OUTPUT: outputs },
    stdio: ['ignore', 'pipe', 'pipe'],
  })
  return Object.fromEntries(
    readFileSync(outputs, 'utf8')
      .trim()
      .split('\n')
      .map((line) => [line.slice(0, line.indexOf('=')), line.slice(line.indexOf('=') + 1)]),
  )
}

// Made once: each test works on a copy of it, and asks the same origin.
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'kilna-release-'))
  repo = join(dir, 'made')
  mkdirSync(join(repo, 'src-tauri'), { recursive: true })
  execFileSync('git', ['init', '--quiet', '--bare', join(dir, 'origin')])
  git('init', '--quiet')
  git('remote', 'add', 'origin', join(dir, 'origin'))
  number('1.0.0')
  commit('chore(release): v1.0.0')
  git('tag', 'v1.0.0')
  git('push', '--quiet', 'origin', 'v1.0.0')
})

beforeEach(({ task }) => {
  repo = join(dir, task.id)
  cpSync(join(dir, 'made'), repo, { recursive: true })
})

afterAll(() => rmSync(dir, { recursive: true, force: true }))

describe('a release CI puts out', () => {
  it('is due on a release commit no tag names, and on a fix over it', () => {
    number('1.1.0')
    commit('chore(release): v1.1.0')
    expect(asked()).toEqual({
      due: 'true',
      version: '1.1.0',
      os: '["ubuntu-latest","windows-latest","macos-latest"]',
    })

    commit('fix(ci): name the bundle whole')
    expect(asked().due).toBe('true')
  })

  it('is not due once its tag is out, nor for work on what comes next', () => {
    commit('fix: mend the bell')
    expect(asked()).toEqual({
      due: 'false',
      version: '1.0.0',
      os: '["ubuntu-latest","windows-latest"]',
    })

    number('1.1.0')
    commit('chore(release): v1.1.0')
    commit('feat(notes): a shelf of its own')
    expect(asked().due).toBe('false')
  })

  it('takes a number no release commit says for an edit, and two numbers for a mistake', () => {
    number('1.1.0')
    commit('build: try a number')
    expect(asked().due).toBe('false')

    number('1.1.0', '1.0.0')
    commit('chore(release): v1.1.0')
    expect(() => asked()).toThrow(/tauri\.conf\.json 1\.0\.0/)
  })
})
