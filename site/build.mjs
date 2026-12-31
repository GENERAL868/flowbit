// Builds the website into site/dist, every page in both languages: layout.html around
// home.html, changes.html and get.html, with the words in text.mjs and the changelogs.
// Usage: node site/build.mjs [releases.json]
// The file is GitHub's list of releases (gh api repos/GENERAL868/flowbit/releases). Without
// it, the site is about the version in tauri.conf.json, and has no file sizes or checksums.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { changelog } from '../.github/scripts/changelog.mjs'
import text from './text.mjs'

const site = dirname(fileURLToPath(import.meta.url))
const root = join(site, '..')
const dist = join(site, 'dist')
const read = (name) => readFileSync(join(site, name), 'utf8').replaceAll('\r\n', '\n')

const url = 'https://general868.github.io/flowbit/'
const repo = 'https://github.com/GENERAL868/flowbit'

// What people can download: the page it has, and how its file's name ends
const FILES = {
  windows: 'setup.exe',
  portable: 'portable.zip',
  deb: 'linux-amd64.deb',
  rpm: 'linux-x86_64.rpm',
  appimage: 'linux-x86_64.AppImage'
}

const releases = process.argv[2]
  ? JSON.parse(readFileSync(process.argv[2], 'utf8'))
    .filter((release) => !release.draft && !release.prerelease)
    .map(({ tag_name: tag, assets }) => ({ version: tag.slice(1), assets }))
  : [{ version: JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8')).version, assets: [] }]
for (const { version } of releases) if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`Not a version: ${version}`)
const number = (version) => version.split('.').reduce((sum, part) => sum * 1000 + Number(part), 0)
releases.sort((a, b) => number(b.version) - number(a.version))
const { version, assets } = releases[0]
const nameOf = (version, kind) => `Flowbit-${version}-${FILES[kind]}`

// Texts from the changelog: bold, code, and links to the web
const inline = (text) => text
  .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
  .replace(/`([^`]+)`/g, '<code>$1</code>')
  .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
  .replace(/\d+ [KMG]B(?:\/s)?/g, '<bdi dir="ltr">$&</bdi>') // the number stays first in Arabic
  .replace(/\[([^\]]+)\]\((https:[^)"]+)\)/g, '<a href="$2">$1</a>')

function notes (markdown, headings) {
  return markdown.split(/\n{2,}/).map((block) => {
    if (block.startsWith('### ')) return `<h3>${headings[block.slice(4)]}</h3>`
    if (block.startsWith('- ')) return `<ul>${block.slice(2).split('\n- ').map((item) => `<li>${inline(item)}</li>`).join('')}</ul>`
    return `<p>${inline(block)}</p>`
  }).join('\n          ')
}

function versions (lang, words) {
  const published = new Set(releases.map((release) => release.version))
  const day = new Intl.DateTimeFormat(lang === 'ar' ? 'ar-EG-u-nu-latn' : 'en-GB', { dateStyle: 'long', timeZone: 'UTC' })
  return changelog(lang === 'ar' ? 'CHANGELOG.ar.md' : 'CHANGELOG.md')
    .filter((release) => published.has(release.version) || releases.length === 1)
    .map((release) => `<article id="v${release.version}">
        <header>
          <h2 dir="ltr">${release.version}</h2>
          <time datetime="${release.date}">${day.format(new Date(release.date))}</time>
          <a href="${repo}/releases/tag/v${release.version}">${words.filesOf.replace('{version}', release.version)}</a>
        </header>
        <div>
          ${notes(release.notes, words.headings)}
        </div>
      </article>`).join('\n      ')
}

rmSync(dist, { recursive: true, force: true })
const paths = []

function write (lang, page, template, extra = {}) {
  const words = text[lang]
  const path = (lang === 'en' ? '' : `${lang}/`) + page
  const base = '../'.repeat(path.split('/').length - 1) || './'
  const values = {
    ...words,
    lang,
    page,
    path,
    base,
    url,
    repo,
    version,
    dir: lang === 'ar' ? 'rtl' : 'ltr',
    locale: lang === 'ar' ? 'ar_AR' : 'en_US',
    home: lang === 'en' ? base : `${base}${lang}/`,
    otherPage: (lang === 'en' ? `${base}ar/` : base) + page,
    pageTitle: words.title,
    pageDescription: words.description,
    head: '',
    main: read(template),
    questions: words.questions.map(([q, a]) => `<details><summary>${q}</summary><p>${a}</p></details>`).join('\n        '),
    more: words.more.map(([title, detail]) => `<li><h3>${title}</h3><p>${detail}</p></li>`).join('\n        '),
    ...Object.fromEntries(Object.keys(FILES).map((kind) => {
      const size = assets.find((asset) => asset.name === nameOf(version, kind))?.size
      return [`size_${kind}`, size ? `${Math.round(size / 1048576)} MB` : '']
    })),
    ...extra
  }
  // Texts may use values too, such as {{repo}}
  const fill = (html) => html.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (typeof values[key] !== 'string') throw new Error(`${lang} has no text for ${key}`)
    return fill(values[key])
  })
  const file = page.endsWith('.html') ? page : `${path}index.html`
  mkdirSync(dirname(join(dist, file)), { recursive: true })
  writeFileSync(join(dist, file), fill(read('layout.html')))
  return path
}

for (const [lang, words] of Object.entries(text)) {
  // Tells search engines that this is an app, and that it's free
  const app = {
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Flowbit',
    description: words.description,
    url: url + (lang === 'en' ? '' : `${lang}/`),
    image: `${url}images/social-preview.png`,
    applicationCategory: 'UtilitiesApplication',
    operatingSystem: 'Windows 10, Windows 11, Linux',
    softwareVersion: version,
    downloadUrl: `${url}#download`,
    license: `${repo}/blob/main/LICENSE`,
    inLanguage: ['en', 'ar'],
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }
  }
  paths.push(write(lang, '', 'home.html', { head: `  <script type="application/ld+json">${JSON.stringify(app).replace(/</g, '\\u003c')}</script>\n` }))
  paths.push(write(lang, 'changes/', 'changes.html', {
    pageTitle: words.changesTitle,
    pageDescription: words.changesDescription,
    versions: versions(lang, words)
  }))
  // Each download has a page: it starts by itself, and the page says what to do next
  for (const kind of Object.keys(FILES)) {
    const filename = nameOf(version, kind)
    const file = `${repo}/releases/download/v${version}/${filename}`
    write(lang, `get/${kind}/`, 'get.html', {
      pageTitle: words.getTitle,
      head: `  <meta name="robots" content="noindex">\n  <meta http-equiv="refresh" content="1; url=${file}">\n`,
      file,
      filename,
      steps: words.get[kind].map((step) => `<li>${step}</li>`).join('\n          ')
    })
  }
}
// GitHub shows this page for any address that doesn't exist, so its links can't be relative
write('en', '404.html', '404.html', {
  pageTitle: 'This page isn’t here',
  head: '  <meta name="robots" content="noindex">\n',
  path: '',
  page: '',
  base: '/flowbit/',
  home: '/flowbit/',
  otherPage: '/flowbit/ar/'
})

writeFileSync(join(dist, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${paths.map((path) => `  <url><loc>${url}${path}</loc></url>`).join('\n')}
</urlset>
`)

// Every file ever published and its fingerprint, for "Is your file the real one?"
writeFileSync(join(dist, 'files.json'), JSON.stringify(releases.flatMap(({ version, assets }) => assets
  .filter(({ name, digest }) => digest?.startsWith('sha256:') && Object.values(FILES).some((end) => name === `Flowbit-${version}-${end}`))
  .map(({ name, digest }) => ({ name, version, sha256: digest.slice(7) })))))

const copies = {
  'site/site.css': 'site.css',
  'site/site.js': 'site.js',
  'site/fonts': 'fonts',
  'ui/fonts': 'fonts',
  'docs/screenshots/demo-en.webp': 'images/demo-en.webp',
  'docs/screenshots/demo-ar.webp': 'images/demo-ar.webp',
  'docs/screenshots/home-en.png': 'images/home-en.png',
  'docs/screenshots/home-ar.png': 'images/home-ar.png',
  'site/images': 'images',
  'assets/icon.png': 'images/icon.png',
  'assets/social-preview.png': 'images/social-preview.png'
}
for (const [from, to] of Object.entries(copies)) cpSync(join(root, from), join(dist, to), { recursive: true })
console.log(`Flowbit ${version}: ${join(dist, 'index.html')}`)
