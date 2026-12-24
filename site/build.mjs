// Builds the website into site/dist: one page per language, from template.html and text.mjs.
// Usage: node site/build.mjs [version]   (without one, the version in tauri.conf.json)
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import text from './text.mjs'

const site = dirname(fileURLToPath(import.meta.url))
const root = join(site, '..')
const dist = join(site, 'dist')
const version = process.argv[2] || JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'))).version
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`Not a version: ${version}`)

const template = readFileSync(join(site, 'template.html'), 'utf8')
rmSync(dist, { recursive: true, force: true })
mkdirSync(join(dist, 'ar'), { recursive: true })

for (const [lang, words] of Object.entries(text)) {
  const base = lang === 'en' ? '' : '../'
  const values = {
    ...words,
    lang,
    base,
    version,
    dir: lang === 'ar' ? 'rtl' : 'ltr',
    files: `https://github.com/GENERAL868/flowbit/releases/download/v${version}/Flowbit-${version}`,
    repo: 'https://github.com/GENERAL868/flowbit',
    url: 'https://general868.github.io/flowbit/',
    path: lang === 'en' ? '' : 'ar/',
    otherPage: lang === 'en' ? 'ar/index.html' : '../index.html',
    questions: words.questions.map(([q, a]) => `<details><summary>${q}</summary><p>${a}</p></details>`).join('\n        '),
    more: words.more.map(([title, detail]) => `<li><h3>${title}</h3><p>${detail}</p></li>`).join('\n        ')
  }
  // Texts may use values too, such as {{repo}}
  const fill = (html) => html.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (values[key] === undefined) throw new Error(`${lang} has no text for ${key}`)
    return fill(values[key])
  })
  writeFileSync(join(dist, lang === 'en' ? '' : lang, 'index.html'), fill(template))
}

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
