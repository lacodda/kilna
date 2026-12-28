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

function asked(branch = 'main') {
  const outputs = join(dir, 'outputs')
  writeFileSync(outputs, '')
  execFileSync('node', [SCRIPT], {
    cwd: repo,
    env: { ...process.env, GITHUB_OUTPUT: outputs, GITHUB_REF_NAME: branch },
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
  git('push', '--quiet', 'origin', 'v1.0.0', 'HEAD:refs/heads/main')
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
      early: 'false',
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
      early: 'false',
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

  it('puts an early build out from its own branch, and never on macOS', () => {
    number('2.0.0-alpha.1')
    commit('chore(release): v2.0.0-alpha.1')
    expect(asked('next')).toEqual({
      due: 'true',
      version: '2.0.0-alpha.1',
      early: 'true',
      os: '["ubuntu-latest","windows-latest"]',
    })
    // Merged by mistake, it goes to nobody; nor does a stable one from `next`.
    expect(asked('main').due).toBe('false')
    number('2.0.0')
    commit('chore(release): v2.0.0')
    expect(asked('next').due).toBe('false')
    expect(asked('main').due).toBe('true')
  })

  it('lets no early build shape the data in a way of its own', () => {
    const step = (name: string) => {
      mkdirSync(join(repo, 'src-tauri/migrations'), { recursive: true })
      writeFileSync(join(repo, 'src-tauri/migrations', name), `-- ${name}`)
      git('add', '.')
    }
    number('2.0.0-alpha.1')
    step('0001_first.sql')
    commit('chore(release): v2.0.0-alpha.1')
    // A step of its own.
    expect(() => asked('next')).toThrow(/0001_first\.sql/)

    git('push', '--quiet', 'origin', 'HEAD:refs/heads/main')
    expect(asked('next').due).toBe('true')

    // One `main` has and this branch has not taken in yet.
    step('0002_second.sql')
    commit('build: a step on main')
    git('push', '--quiet', 'origin', 'HEAD:refs/heads/main')
    git('reset', '--quiet', '--hard', 'HEAD~1')
    expect(() => asked('next')).toThrow(/0002_second\.sql/)

    git('push', '--quiet', '--force', 'origin', 'v1.0.0^{commit}:refs/heads/main')
  })

  it('says what a release brings, an early build without the bundle it has not', () => {
    const page = join(repo, 'page')
    mkdirSync(page)
    const feed = (version: string, files: string[]) => {
      writeFileSync(join(repo, 'CHANGELOG.md'), `# Changelog\n\n## [${version}]\n- New\n`)
      for (const file of files) writeFileSync(join(page, `${file}.sig`), 'signed\n')
      execFileSync('node', [resolve('tools/latest-json.mjs'), version, 'page'], {
        cwd: repo,
        stdio: ['ignore', 'pipe', 'pipe'],
      })
      return JSON.parse(readFileSync(join(page, 'latest.json'), 'utf8')) as {
        version: string
        platforms: Record<string, { url: string }>
      }
    }
    const three = (version: string) => [
      `kilna_${version}_x64-setup.exe`,
      `kilna_${version}_amd64.AppImage`,
      `kilna_${version}_amd64.deb`,
      `kilna-${version}-1.x86_64.rpm`,
    ]
    const early = feed('2.0.0-alpha.1', three('2.0.0-alpha.1'))
    expect(early.version).toBe('2.0.0-alpha.1')
    expect(Object.keys(early.platforms)).toHaveLength(4)
    expect(early.platforms['windows-x86_64']?.url).toBe(
      'https://github.com/lacodda/kilna/releases/download/v2.0.0-alpha.1/kilna_2.0.0-alpha.1_x64-setup.exe',
    )
    // A stable one with no bundle for macOS is not a release.
    expect(() => feed('2.0.0', three('2.0.0'))).toThrow(/no signature for .*app\.tar\.gz/)
  })
})
