// Writes latest.json: what an installed kilna reads to learn that a newer one
// is out, where to take it and how it is signed (v1.28, ADR 0185).
//
//   node tools/latest-json.mjs <version> <folder with the .sig files>
//
// Every bundle an update can come as has to be there with its signature: a
// platform left out would never hear of an update. An early build is made for
// Windows and Linux alone (ADR 0192), and a kilna on macOS passes it over.

import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

/** How many versions back the notes reach: kilna shows the ones it missed. */
const VERSIONS = 30

const [version, folder] = process.argv.slice(2)
if (!/^\d+\.\d+\.\d+(-alpha\.\d+)?$/.test(version ?? '') || folder === undefined) {
  console.error('usage: node tools/latest-json.mjs <version> <folder with the .sig files>')
  process.exit(2)
}

const BUNDLES = {
  'windows-x86_64': `kilna_${version}_x64-setup.exe`,
  'linux-x86_64': `kilna_${version}_amd64.AppImage`,
  'linux-x86_64-deb': `kilna_${version}_amd64.deb`,
  'linux-x86_64-rpm': `kilna-${version}-1.x86_64.rpm`,
  ...(!version.includes('-') && {
    'darwin-aarch64': `kilna_${version}_aarch64.app.tar.gz`,
  }),
}

const missing = Object.values(BUNDLES).filter((file) => !existsSync(join(folder, `${file}.sig`)))
if (missing.length > 0) {
  console.error(`no signature for ${missing.join(', ')}`)
  process.exit(1)
}

const sections = readFileSync('CHANGELOG.md', 'utf8')
  .replaceAll('\r\n', '\n')
  .split(/^(?=## \[)/m)
  .slice(1, VERSIONS + 1)
if (!sections[0]?.startsWith(`## [${version}]`)) {
  console.error(`CHANGELOG.md does not begin with ${version}`)
  process.exit(1)
}

const latest = {
  version,
  notes: sections.join('').trim(),
  pub_date: new Date().toISOString(),
  platforms: Object.fromEntries(
    Object.entries(BUNDLES).map(([platform, file]) => [
      platform,
      {
        signature: readFileSync(join(folder, `${file}.sig`), 'utf8').trim(),
        url: `https://github.com/lacodda/kilna/releases/download/v${version}/${file}`,
      },
    ]),
  ),
}
writeFileSync(join(folder, 'latest.json'), `${JSON.stringify(latest, null, 2)}\n`)
console.log(`latest.json: ${version}, ${Object.keys(BUNDLES).length} platforms`)
