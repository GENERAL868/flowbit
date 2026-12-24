'use strict'

// The first button fits the visitor's system. Without JavaScript it's the Windows installer.
{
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
{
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
{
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
