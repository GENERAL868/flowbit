'use strict'

// How far down the page you are, as a torrent's pieces
{
  const strip = document.getElementById('strip')
  const pieces = Array.from({ length: 24 }, () => strip.appendChild(document.createElement('i')))
  const draw = () => {
    const way = document.documentElement.scrollHeight - innerHeight
    const now = way > 0 ? Math.min(23, Math.round(scrollY / way * 23)) : -1
    pieces.forEach((el, i) => { el.className = scrollY > 0 && i <= now ? (i === now ? 'now' : 'got') : '' })
  }
  addEventListener('scroll', draw, { passive: true })
  addEventListener('resize', draw)
  draw()
}

// Commands get a button that copies them
for (const pre of document.querySelectorAll('ol[data-copy] pre')) {
  const { copy, copied } = pre.closest('ol').dataset
  const box = document.createElement('div')
  const button = document.createElement('button')
  box.className = 'command'
  button.type = 'button'
  button.textContent = copy
  button.addEventListener('click', async () => {
    await navigator.clipboard.writeText(pre.textContent)
    button.textContent = copied
    setTimeout(() => { button.textContent = copy }, 2000)
  })
  pre.replaceWith(box)
  box.append(pre, button)
}

// Compares a file with every file ever published. It's read here and never sent anywhere.
if (document.getElementById('drop')) {
  const drop = document.getElementById('drop')
  const input = document.getElementById('file')
  const verdict = document.getElementById('verdict')
  const say = (result, words = {}) => {
    verdict.className = result
    // Names in Latin letters keep their own direction inside an Arabic sentence
    verdict.replaceChildren(...drop.dataset[result].split(/\{(\w+)\}/).map((part, i) => {
      if (i % 2 === 0) return part
      const name = document.createElement('bdi')
      name.textContent = words[part]
      return name
    }))
  }
  let turn = 0
  const check = async (file) => {
    if (!file) return
    const mine = ++turn
    say('reading', { file: file.name })
    try {
      const known = await (await fetch(drop.dataset.files)).json()
      if (!known.length) throw new Error('no list of files')
      const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', await file.arrayBuffer()))
      const sha256 = Array.from(hash, (byte) => byte.toString(16).padStart(2, '0')).join('')
      if (mine !== turn) return
      const match = known.find((one) => one.sha256 === sha256)
      if (!match) say('unknown')
      else say(match.version === known[0].version ? 'real' : 'older', { name: match.name, version: known[0].version })
    } catch {
      if (mine === turn) say('failed')
    }
  }
  input.addEventListener('change', () => { check(input.files[0]); input.value = '' })
  // A file dropped next to the box would open or download otherwise
  addEventListener('dragover', (e) => { e.preventDefault(); drop.classList.toggle('over', drop.contains(e.target)) })
  addEventListener('dragleave', () => drop.classList.remove('over'))
  addEventListener('drop', (e) => {
    e.preventDefault()
    drop.classList.remove('over')
    if (drop.contains(e.target)) check(e.dataTransfer.files[0])
  })
}

// The first button fits the visitor's system. Without JavaScript it's the Windows installer.
if (document.getElementById('get')) {
  const get = document.getElementById('get')
  const say = (text, href) => { get.lastElementChild.textContent = text; get.href = href }
  const ua = navigator.userAgent
  if (/Android|iPhone|iPad|Mobile/i.test(ua)) {
    say(get.dataset.any, '#download')
    const facts = document.getElementById('facts')
    facts.textContent = facts.dataset.phone
  } else if (/Linux|X11/i.test(ua)) say(get.dataset.linux, '#linux')
  else if (!/Windows/i.test(ua)) say(get.dataset.any, '#download')
}

// Animations follow the visitor's system setting, and the button changes that for this visit
const motion = { on: !matchMedia('(prefers-reduced-motion: reduce)').matches, changed: () => {} }
if (document.getElementById('motion')) {
  const button = document.getElementById('motion')
  const source = document.querySelector('#demo source')
  const show = () => {
    button.textContent = motion.on ? button.dataset.stop : button.dataset.play
    source.media = motion.on ? 'not all' : 'all'
  }
  button.addEventListener('click', () => { motion.on = !motion.on; show(); motion.changed() })
  button.hidden = false
  show()
}

// How streaming works: pieces right after the playhead come first, others in between
if (document.getElementById('grid')) {
  const COUNT = 96
  const AHEAD = 9
  const grid = document.getElementById('grid')
  const seek = document.getElementById('seek')
  const pieces = Array.from({ length: COUNT }, () => grid.appendChild(document.createElement('i')))
  const got = new Set()
  let now = 0
  let ticks = 0

  const draw = () => {
    pieces.forEach((el, i) => {
      el.className = i === now ? 'now' : !got.has(i) ? '' : i > now && i <= now + AHEAD ? 'next' : 'got'
    })
    seek.value = now
  }
  const missing = (from, to) => {
    for (let i = from; i < Math.min(to, COUNT); i++) if (!got.has(i)) return i
    return -1
  }
  const jump = (to) => {
    now = to
    ticks = 1
    if (!motion.on) for (let i = now; i <= now + AHEAD && i < COUNT; i++) got.add(i)
    draw()
  }
  const step = () => {
    ticks++
    const urgent = missing(now, now + AHEAD + 1)
    if (urgent >= 0) got.add(urgent)
    else if (ticks % 3 === 0) {
      const rest = pieces.map((_, i) => i).filter((i) => !got.has(i))
      if (rest.length) got.add(rest[Math.floor(Math.random() * rest.length)])
    }
    // Plays on only when the next piece is there
    if (ticks % 6 === 0 && got.has(now + 1)) now++
    if (now >= COUNT - 1) { now = 0; got.clear() }
    draw()
  }

  seek.addEventListener('input', () => jump(Number(seek.value)))
  grid.addEventListener('click', (e) => {
    const i = pieces.indexOf(e.target)
    if (i >= 0) jump(i)
  })

  for (let i = 0; i < 8; i++) got.add(i)
  jump(3)
  let timer = null
  let visible = false
  motion.changed = () => {
    clearInterval(timer)
    if (visible && motion.on) timer = setInterval(step, 130)
  }
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; motion.changed() }).observe(grid)
}
