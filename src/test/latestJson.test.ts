import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

/**
 * What an installed kilna reads to learn of a newer one (ADR 0185). The signing
 * before it passes over a bundle that is not there, so this script alone keeps
 * a release with a platform missing from going out.
 */
const SCRIPT = resolve('tools/latest-json.mjs')

let dir: string

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'kilna-latest-'))
})

afterEach(() => {
  rmSync(dir, { recursive: true, force: true })
})

/** The script on a release of this number with these bundles signed. */
function written(version: string, bundles: string[]) {
  writeFileSync(join(dir, 'CHANGELOG.md'), `# Changelog\n\n## [${version}]\n\n- Sing louder\n`)
  for (const file of bundles) writeFileSync(join(dir, `${file}.sig`), `signed ${file}\n`)
  return spawnSync('node', [SCRIPT, version, '.'], { cwd: dir, encoding: 'utf8' })
}

const bundles = (version: string) => [
  `kilna_${version}_x64-setup.exe`,
  `kilna_${version}_amd64.AppImage`,
  `kilna_${version}_amd64.deb`,
  `kilna-${version}-1.x86_64.rpm`,
]

describe('latest.json', () => {
  it('is written for an early build without macOS', () => {
    const run = written('2.0.0-alpha.1', bundles('2.0.0-alpha.1'))
    expect(run.stderr).toBe('')
    expect(run.status).toBe(0)
    const latest = JSON.parse(readFileSync(join(dir, 'latest.json'), 'utf8'))
    expect(Object.keys(latest.platforms)).toEqual([
      'windows-x86_64',
      'linux-x86_64',
      'linux-x86_64-deb',
      'linux-x86_64-rpm',
    ])
  })

  it('refuses a stable version without macOS', () => {
    const run = written('1.2.0', bundles('1.2.0'))
    expect(run.status).toBe(1)
    expect(run.stderr).toContain('no signature for kilna_1.2.0_aarch64.app.tar.gz')
  })

  it('refuses an early build with a bundle missing', () => {
    const run = written('2.0.0-alpha.1', bundles('2.0.0-alpha.1').slice(1))
    expect(run.status).toBe(1)
    expect(run.stderr).toContain('no signature for kilna_2.0.0-alpha.1_x64-setup.exe')
  })
})
