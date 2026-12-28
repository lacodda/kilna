// Says whether the commit CI is on is a release to put out (v1.37, ADR 0191).
//
//   node tools/release-due.mjs
//
// A release is due when the manifests carry a number no tag on origin has, a
// release commit says it - `chore(release): v1.40.0` - and nothing of the next
// version was committed since. So a fix pushed over a red release commit goes
// out under the same number, and work on what comes next never does.
//
// Each line has its branch (v1.38, ADR 0192): an early build of the next major,
// `2.0.0-alpha.3`, goes out from `next` alone, a stable version from `main`. And
// it goes out only with the data shaped as on `main` (ADR 0310).
//
// In CI the answer goes to the job's outputs too: `due`, `version`, `early`,
// and `os`, the systems to check and build on - no macOS for an early build.

import { execFileSync } from 'node:child_process'
import { appendFileSync, readFileSync } from 'node:fs'

const EVERY_PUSH = ['ubuntu-latest', 'windows-latest']
const RELEASE = [...EVERY_PUSH, 'macos-latest']

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()

/** What says how the data on a disk is shaped. */
const SHAPE = ['src-tauri/migrations', 'src-tauri/app-migrations']

const versionIn = (file) => JSON.parse(readFileSync(file, 'utf8')).version
const version = versionIn('package.json')
const tag = `v${version}`
const early = version.includes('-')

/** The branch CI is on; none at a desk, where nothing is put out. */
const branch = process.env.GITHUB_REF_NAME

/** Why there is nothing to put out; none when there is. */
function held() {
  const home = early ? 'next' : 'main'
  if (branch && branch !== home) return `${tag} goes out from ${home}, not from ${branch}`
  if (git('ls-remote', '--tags', 'origin', `refs/tags/${tag}`) !== '') return `${tag} is out`
  const release = git(
    'log',
    '-1',
    '--format=%H',
    `--grep=^chore(release): ${tag.replaceAll('.', '\\.')}$`,
  )
  if (release === '') return `no release commit says ${tag}`
  const next = git('log', '--format=%s', `${release}..HEAD`)
    .split('\n')
    .find((subject) => /^feat\b/.test(subject) || /^\w+(\([^)]*\))?!:/.test(subject))
  return next === undefined ? undefined : `the next version has begun: ${next}`
}

/** The steps of the data's shape this commit and `main` do not share. */
function apart() {
  git('fetch', '--quiet', 'origin', 'main')
  const steps = (ref) => git('ls-tree', '-r', ref, ...SHAPE).split('\n')
  const [here, there] = [steps('HEAD'), steps('FETCH_HEAD')]
  return [
    ...here.filter((step) => !there.includes(step)),
    ...there.filter((step) => !here.includes(step)),
  ].map((step) => step.slice(step.indexOf('\t') + 1))
}

const why = held()
const due = why === undefined
if (due) {
  // The bundles are named by the one, the update by the other.
  const bundled = versionIn('src-tauri/tauri.conf.json')
  if (bundled !== version) {
    console.error(`package.json says ${version}, tauri.conf.json ${bundled}`)
    process.exit(1)
  }
  const steps = early ? apart() : []
  if (steps.length > 0) {
    console.error(`an early build shapes the data as main does (ADR 0310): ${steps.join(', ')}`)
    process.exit(1)
  }
}
console.log(due ? `${tag} goes out from this commit` : `nothing to put out: ${why}`)

if (process.env.GITHUB_OUTPUT) {
  const os = JSON.stringify(due && !early ? RELEASE : EVERY_PUSH)
  appendFileSync(
    process.env.GITHUB_OUTPUT,
    `due=${due}\nversion=${version}\nearly=${early}\nos=${os}\n`,
  )
}
