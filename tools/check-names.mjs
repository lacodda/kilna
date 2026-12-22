// Holds the repository to made-up names.
//
// Fixtures, examples and comments are easiest to write from the works at hand,
// and that is how the names of real channels, songs and characters reach a
// public repository. A rule nobody checks does not hold, so this one is
// checked - against a list that is itself private and never committed:
//
//   KILNA_PRIVATE_NAMES     the list itself, which CI takes from a secret
//   <git dir>/info/private-names    the same list on the maintainer's machine
//
// One name a line; `#` starts a comment. A name is matched by its whole words,
// whatever stands between them, and in its own case; a line starting with `~`
// is matched in any case.
//
// What is found is reported by its place alone. The log is as public as the
// repository, and naming the name there would publish it a second time.
//
//   node tools/check-names.mjs [--require]
//
// Without a list there is nothing to check against: that is said, and passes,
// since a contributor has none. `--require` makes it a failure.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = fileURLToPath(new URL('../', import.meta.url))

/** How many of the latest commit messages are read. */
const MESSAGES = 50

const git = (...args) =>
  execFileSync('git', args, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28 })

function list() {
  if (process.env.KILNA_PRIVATE_NAMES) return process.env.KILNA_PRIVATE_NAMES
  const shared = git('rev-parse', '--path-format=absolute', '--git-common-dir').trim()
  const file = join(shared, 'info', 'private-names')
  return existsSync(file) ? readFileSync(file, 'utf8') : ''
}

const names = list()
  .split(/\r?\n/)
  .map((line) => line.trim())
  .filter((line) => line && !line.startsWith('#'))

if (names.length === 0) {
  console.log('names: no private list here, nothing checked')
  process.exit(process.argv.includes('--require') ? 1 : 0)
}

const WORD = /[\p{L}\p{N}_]+/gu

const wordsOf = (text) => text.match(WORD) ?? []

/**
 * Names by their first word, so a text is walked once however long the list
 * is: one pattern of three thousand names took minutes over this repository.
 */
function index(some, fold) {
  const byFirst = new Map()
  for (const name of some) {
    const words = wordsOf(fold(name))
    if (words.length === 0) continue
    byFirst.set(words[0], [...(byFirst.get(words[0]) ?? []), words])
  }
  return { byFirst, fold }
}

const indexes = [
  index(
    names.filter((name) => !name.startsWith('~')),
    (text) => text,
  ),
  index(
    names.filter((name) => name.startsWith('~')).map((name) => name.slice(1)),
    (text) => text.toLowerCase(),
  ),
]

const found = []

/** Every place in `text` that says a name, by its line. */
function read(where, text) {
  const words = [...text.matchAll(WORD)]
  for (const { byFirst, fold } of indexes) {
    const said = words.map((word) => fold(word[0]))
    said.forEach((word, at) => {
      const here = byFirst.get(word)
      if (!here?.some((name) => name.every((part, step) => said[at + step] === part))) return
      const line = text.slice(0, words[at].index).split('\n').length
      found.push(`${where}:${line}`)
    })
  }
}

for (const path of git('ls-files', '-z').split('\0').filter(Boolean)) {
  read('a path', path)
  const file = join(ROOT, path)
  if (!existsSync(file)) continue
  const bytes = readFileSync(file)
  if (!bytes.includes(0)) read(path, bytes.toString('utf8'))
}

for (const entry of git('log', `-${MESSAGES}`, '--format=%h%x00%B%x01').split('\x01')) {
  const [hash, message] = entry.trim().split('\0')
  if (message) read(`the message of ${hash}`, message)
}

if (found.length > 0) {
  console.error('names: a private name stands in the repository; use a made-up one:')
  for (const place of new Set(found)) console.error(`  ${place}`)
  process.exit(1)
}
console.log(`names: none of the ${names.length} private names is here`)
