// Writes latest.json, which Flowbit reads to find updates: the version, what's new in
// English and Arabic, and the signed files. Checks every signature the way the app does,
// so a release that people couldn't update to never gets out.
// Usage: latest-json.mjs <folder with the files and their .sig> <address they'll be at>
import crypto from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

const [folder, address] = process.argv.slice(2)
const root = path.join(import.meta.dirname, '../..')
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8').replaceAll('\r\n', '\n')

const config = JSON.parse(process.env.TAURI_CONF ?? read('src-tauri/tauri.conf.json'))
const { version } = config
const { pubkey } = config.plugins.updater

const FILES = {
  'windows-x86_64': `Flowbit-${version}-setup.exe`,
  'linux-x86_64': `Flowbit-${version}-linux-x86_64.AppImage`
}

function fail (message) {
  console.error(`::error::${message}`)
  process.exit(1)
}

// Tauri keeps minisign's text files in base64. The second line of each is:
// key: "Ed", 8 bytes of key id, 32 bytes of public key
// signature: "ED" (of the file's BLAKE2b hash), 8 bytes of key id, 64 bytes of signature
const lines = (base64) => Buffer.from(base64, 'base64').toString().split('\n')
const key = Buffer.from(lines(pubkey)[1] ?? '', 'base64')
if (key.length !== 42) fail('plugins.updater.pubkey in tauri.conf.json is not a public key')
const publicKey = crypto.createPublicKey({
  format: 'der',
  type: 'spki',
  key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), key.subarray(10)])
})

function signature (file) {
  const text = fs.readFileSync(path.join(folder, `${file}.sig`), 'utf8').trim()
  const [, line, trusted, global] = lines(text)
  const sig = Buffer.from(line, 'base64')
  const comment = trusted.replace(/^trusted comment: /, '').trimEnd()
  const hash = crypto.createHash('blake2b512').update(fs.readFileSync(path.join(folder, file))).digest()
  const valid = sig.subarray(0, 2).toString() === 'ED' &&
    sig.subarray(2, 10).equals(key.subarray(2, 10)) &&
    crypto.verify(null, hash, publicKey, sig.subarray(10)) &&
    crypto.verify(null, Buffer.concat([sig.subarray(10), Buffer.from(comment)]), publicKey, Buffer.from(global, 'base64'))
  if (!valid) fail(`${file} isn't signed with the key in tauri.conf.json`)
  if (!comment.split('\t').includes(`version:${version}`)) fail(`${file} is signed for another version`)
  return text
}

// "## [1.2.3] - 2026-01-31" and the lines below it, as in src-tauri/src/changelog.rs
function changelog (file) {
  const text = read(file).split(/^\[[^\]]+\]: /m)[0]
  return new Map([...text.matchAll(/^## \[(\d+\.\d+\.\d+)\](?: - (\S+))?\n([^]*?)(?=^## |$(?![^]))/gm)]
    .map(([, version, date = '', notes]) => [version, { date, notes: notes.trim() }]))
}

const english = changelog('CHANGELOG.md')
const arabic = changelog('CHANGELOG.ar.md')
if (!english.has(version)) fail(`CHANGELOG.md has nothing about ${version}`)
if (!arabic.has(version)) fail(`CHANGELOG.ar.md has nothing about ${version}`)

// Someone who skipped versions sees what was new in each
const releases = [...english].slice(0, 20).map(([version, { date, notes }]) =>
  ({ version, date, en: notes, ar: arabic.get(version)?.notes ?? '' }))

const platforms = Object.fromEntries(Object.entries(FILES).map(([platform, file]) =>
  [platform, { url: `${address}/${file}`, signature: signature(file) }]))

fs.writeFileSync(path.join(folder, 'latest.json'), JSON.stringify({
  version,
  notes: english.get(version).notes,
  pub_date: new Date().toISOString(),
  platforms,
  releases
}, null, 2))
console.log(`latest.json is about ${version}: ${Object.keys(platforms).join(', ')}`)
