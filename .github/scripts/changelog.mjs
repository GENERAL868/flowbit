// Reads CHANGELOG.md and CHANGELOG.ar.md, for the text of releases and the website.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '../..')

// "## [1.2.3] - 2026-01-31" and the lines below it, newest first. Lines that were wrapped are joined.
export function changelog (file) {
  const text = readFileSync(join(root, file), 'utf8').replaceAll('\r\n', '\n').split(/^\[[^\]]+\]: /m)[0]
  return [...text.matchAll(/^## \[(\d+\.\d+\.\d+)\](?: - (\S+))?\n([^]*?)(?=^## |$(?![^]))/gm)]
    .map(([, version, date = '', notes]) =>
      ({ version, date, notes: notes.trim().replace(/([^\n])\n[ \t]*(?=[^\s#-])/g, '$1 ') }))
}
