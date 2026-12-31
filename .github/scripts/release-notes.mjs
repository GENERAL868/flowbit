// Writes the text of a release: release-notes.md, filled with what the changelogs say
// about the version in both languages, and links to its files.
// Usage: node .github/scripts/release-notes.mjs <version>
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { changelog } from './changelog.mjs'

const version = process.argv[2]
const english = changelog('CHANGELOG.md')
const at = english.findIndex((release) => release.version === version)
if (at < 0) throw new Error(`CHANGELOG.md has nothing about ${version}`)
const arabic = changelog('CHANGELOG.ar.md').find((release) => release.version === version)
if (!arabic) throw new Error(`CHANGELOG.ar.md has nothing about ${version}`)

// The same words as in Flowbit's own list of changes (ui/i18n.js)
const HEADINGS = { Added: ['New', 'جديد'], Changed: ['Changed', 'تغييرات'], Fixed: ['Fixed', 'إصلاحات'], Security: ['Security', 'الأمان'] }
const named = (notes, language) => notes.replace(/^### (\w+)$/gm, (_, heading) => `### ${HEADINGS[heading][language]}`)
const values = {
  version,
  before: english[at + 1].version,
  news: named(english[at].notes, 0),
  // Speeds, sizes and names like .torrent keep their own direction
  arabic: named(arabic.notes, 1)
    .replace(/\d+ [KMG]B(?:\/s)?/g, '<span dir="ltr">$&</span>')
    .replace(/`(\.[^`]+)`/g, '<code dir="ltr">$1</code>')
}
const template = readFileSync(join(import.meta.dirname, '../release-notes.md'), 'utf8').replaceAll('\r\n', '\n')
process.stdout.write(template.replace(/\{(\w+)\}/g, (_, key) => values[key]))
