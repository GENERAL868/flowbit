'use strict'

// New versions of Flowbit: the card in the sidebar, the update window, and what's new
// after an update. The Rust side (src-tauri/src/updates.rs) finds, checks and installs them.

/* global state, invoke, icon, esc, tt, t, bytes, num, currentLang, openModal, closeModal,
   renderModal, renderPreferences, setHTML, showInfo, showProblem, $ */

const updates = {
  asked: false, // the window opened by itself since Flowbit was started
  releases: [],
  checking: false,
  result: null // what the last "Check now" said
}

// Changelogs are Markdown. Only what ours use becomes HTML, after esc(): headings, lists,
// bold, code and links' texts.
function markdown (text) {
  const inline = (s) => esc(s)
    .replace(/\*\*(.+?)\*\*/g, '<b>$1</b>')
    .replace(/`([^`]+)`/g, '<code dir="ltr">$1</code>')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
  const blocks = []
  for (const line of text.split(/\r?\n/)) {
    const last = blocks[blocks.length - 1]
    const heading = line.match(/^#{2,4} (.+)/)
    const point = line.match(/^\s*[-*] (.+)/)
    if (!line.trim()) blocks.push(null)
    else if (heading) blocks.push({ type: 'h', text: heading[1].trim() })
    else if (point) blocks.push({ type: 'li', text: point[1] })
    else if (last && last.type !== 'h') last.text += ' ' + line.trim()
    else blocks.push({ type: 'p', text: line.trim() })
  }
  let html = ''
  let list = false
  for (const block of blocks.filter(Boolean)) {
    if (list && block.type !== 'li') html += '</ul>'
    if (!list && block.type === 'li') html += '<ul>'
    list = block.type === 'li'
    if (block.type === 'h') {
      const kind = `news.${block.text.toLowerCase()}`
      const known = t(kind) !== kind
      html += `<h3 class="${known ? esc(block.text.toLowerCase()) : ''}">${known ? tt(kind) : esc(block.text)}</h3>`
    } else {
      html += `<${block.type}>${inline(block.text)}</${block.type}>`
    }
  }
  return html + (list ? '</ul>' : '')
}

// A text with the version in it. Name and number stay together, left to right, in Arabic too.
function withVersion (key, version) {
  return tt(key, { version: '\u0001' }).replace(/(Flowbit )?\u0001/, (m, name = '') => `<bdi dir="ltr">${name}${esc(version)}</bdi>`)
}

function releaseDate (date) {
  const day = new Date(date + 'T00:00:00')
  if (!/^\d{4}-\d\d-\d\d$/.test(date) || isNaN(day)) return ''
  return day.toLocaleDateString(currentLang === 'ar' ? 'ar-u-nu-latn-ca-gregory' : 'en', { year: 'numeric', month: 'long', day: 'numeric' })
}

function releaseNotes (releases) {
  const notes = releases.map((r) => {
    const arabic = currentLang === 'ar' && r.ar
    const text = arabic || r.en
    const title = releases.length > 1
      ? `<h2><bdi>${esc(r.version)}</bdi><span>${esc(releaseDate(r.date))}</span></h2>`
      : ''
    return `<section dir="${arabic ? 'rtl' : 'ltr'}">${title}${text ? markdown(text) : `<p>${tt('update.noNotes')}</p>`}</section>`
  }).join('')
  return `<div class="release-notes" tabindex="0">${notes}</div>`
}

async function openUpdate () {
  updates.releases = (await invoke('update_releases')).update
  const update = state.snapshot && state.snapshot.update
  if (update) openModal({ id: 'update', version: update.version })
}

// Once per start, when nothing else is open and the user isn't typing
function askToUpdate () {
  const update = state.snapshot && state.snapshot.update
  const typing = document.activeElement && /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName)
  if (!update || !update.ask || updates.asked || state.modal || typing) return
  updates.asked = true
  openUpdate()
}

function renderUpdateModal () {
  const update = state.snapshot.update
  const releases = updates.releases
  const date = releases[0] ? releaseDate(releases[0].date) : ''
  return `<div class="update-head"><span class="update-icon">${icon('sparkle', 24)}</span>
      <div><h1 id="update-title">${withVersion('update.title', update.version)}</h1>
        <p>${withVersion('update.have', state.info.version)}${date ? ` · ${esc(date)}` : ''}</p></div>
      ${update.security ? `<span class="badge-security">${icon('shield', 14)}${tt('update.security')}</span>` : ''}</div>
    <h2 class="news-title">${tt('update.new')}</h2>
    ${releaseNotes(releases)}
    <div id="update-state"></div>`
}

// The part of the window that changes while it downloads
function renderUpdateState () {
  const el = $('update-state')
  const update = state.snapshot && state.snapshot.update
  if (!el || !update) return
  const button = (action, label, kind = '') => `<button type="button" class="btn ${kind}" data-action="${action}">${tt(label)}</button>`
  let html
  if (update.status === 'downloading') {
    const percent = update.total ? Math.min(100, Math.round(100 * update.received / update.total)) : 0
    const size = update.total ? `${num(bytes(update.received))} / ${num(bytes(update.total))}` : num(bytes(update.received))
    html = `<div class="update-progress"><div class="row"><span>${tt('update.downloading')}</span><span class="mono" dir="ltr">${size}</span></div>
        <div class="progress thin" role="progressbar" aria-label="${tt('update.downloading')}" aria-valuenow="${percent}" aria-valuemin="0" aria-valuemax="100"><div class="fill" style="width:${percent}%"></div></div></div>
      <div class="modal-actions">${button('update-cancel', 'update.cancel')}${button('close-modal', 'update.background', 'primary')}</div>`
  } else if (update.status === 'ready' || update.status === 'installing') {
    const busy = update.status === 'installing'
    const downloading = state.snapshot.torrents.some((x) => x.state === 'live' && !x.finished)
    html = `<p class="update-note">${icon('check', 16)}${tt(downloading ? 'update.readyDownloads' : 'update.ready')}</p>
      <div class="modal-actions">${busy ? '' : button('close-modal', 'update.onQuit')}
        <button type="button" class="btn primary" data-action="update-install"${busy ? ' disabled' : ''}>${tt(busy ? 'update.installing' : 'update.restart')}</button></div>`
  } else {
    const error = update.error
      ? `<p class="field-error" role="alert">${problemText(update.error.code, 'text')}</p>`
      : update.canInstall ? '' : `<p class="update-note">${tt(state.info.platform === 'windows' ? 'update.portable' : 'update.package')}</p>`
    html = `${error}<div class="modal-actions">
        ${update.security || update.skipped ? '' : `<button type="button" class="btn quiet" data-action="update-skip">${tt('update.skip')}</button>`}
        ${button('update-later', 'update.later')}
        ${update.canInstall ? button('update-download', update.error ? 'problem.retry' : 'update.now', 'primary') : button('update-page', 'update.page', 'primary')}</div>`
  }
  const before = el.dataset.status
  setHTML(el, html)
  // The buttons were replaced: keep the keyboard in the window
  if (before !== update.status) {
    el.dataset.status = update.status
    const main = el.querySelector('.btn.primary')
    if (main) main.focus()
  }
}

function renderNews (m) {
  return `<div class="update-head"><span class="update-icon">${icon('sparkle', 24)}</span>
      <div><h1 id="update-title">${withVersion(m.updated ? 'news.updated' : 'news.title', state.info.version)}</h1>
        ${m.updated ? `<p>${tt('news.thanks')}</p>` : ''}</div></div>
    ${releaseNotes(m.releases)}
    <div class="modal-actions"><button type="button" class="btn primary" data-action="close-modal">${tt(m.updated ? 'news.ok' : 'common.close')}</button></div>`
}

// After an update, once
async function showNews () {
  if (!state.info.hasNews || state.modal) return
  state.info.hasNews = false
  const { news } = await invoke('update_releases')
  if (news.length) openModal({ id: 'news', releases: news, updated: true })
}

function updateCard () {
  const update = state.snapshot && state.snapshot.update
  if (!update || (update.skipped && update.status === 'available')) return ''
  const percent = update.total ? Math.min(100, Math.round(100 * update.received / update.total)) : 0
  const text = { downloading: 'update.downloading', ready: 'update.cardReady', installing: 'update.installing' }[update.status] || 'update.card'
  return `<button type="button" class="update-card" data-action="update-open">
      <span class="row">${icon(update.status === 'ready' ? 'check' : 'sparkle', 16)}<b>${tt(text)}</b>
        <span class="sub mono">${{ downloading: percent + '%', available: esc(update.version) }[update.status] || ''}</span></span>
      ${update.status === 'downloading' ? `<span class="bar"><span style="width:${percent}%"></span></span>` : ''}</button>`
}

function updatePreferences () {
  const update = state.snapshot && state.snapshot.update
  const status = updates.checking
    ? tt('update.checking')
    : update ? withVersion('update.title', update.version) : updates.result ? tt(updates.result) : tt('update.checkHint')
  return `<div class="pref-row"><div class="text"><span class="label"><bdi dir="ltr">Flowbit ${esc(state.info.version)}</bdi></span><span class="hint" id="update-result" aria-live="polite">${status}</span></div>
      <button type="button" class="btn" data-action="news-open">${tt('news.button')}</button>
      ${update
        ? `<button type="button" class="btn primary" data-action="update-open">${tt('update.view')}</button>`
        : `<button type="button" class="btn" data-action="update-check"${updates.checking ? ' disabled' : ''}>${tt('update.check')}</button>`}</div>`
}

async function checkUpdate () {
  updates.checking = true
  updates.result = null
  renderPreferences()
  let found = null
  try {
    found = await invoke('check_update')
    updates.result = 'update.newest'
  } catch (err) {
    updates.result = 'problem.update-check.text'
  }
  updates.checking = false
  if (found) {
    state.snapshot.update = found
    await openUpdate()
  }
  if (state.view === 'preferences') renderPreferences()
}

// Closing the window without an answer means later
function updateModalClosed (modal) {
  if (modal.id === 'news' && modal.updated) invoke('news_seen')
  if (modal.id === 'update' && state.snapshot.update && state.snapshot.update.ask) {
    state.snapshot.update.ask = false
    invoke('update_later')
  }
}

async function handleUpdateAction (action) {
  const update = state.snapshot && state.snapshot.update
  switch (action) {
    case 'update-open': return openUpdate()
    case 'update-check': return checkUpdate()
    case 'update-later': return closeModal()
    case 'news-open': return openModal({ id: 'news', releases: await invoke('changelog') })
    case 'update-skip':
      await invoke('skip_update')
      update.ask = false
      update.skipped = true
      closeModal()
      return showInfo(t('update.skippedMsg'))
    case 'update-page':
      await invoke('open_update_page')
      return closeModal()
    case 'update-download':
      await invoke('download_update')
      update.status = 'downloading'
      update.received = 0
      update.ask = false
      return renderUpdateState()
    case 'update-cancel':
      await invoke('cancel_update')
      return closeModal()
    case 'update-install':
      update.status = 'installing'
      renderUpdateState()
      try {
        await invoke('install_update')
      } catch (err) {
        update.status = 'ready'
        state.modal = null
        renderModal()
        showProblem(Object.assign({ retry: () => handleUpdateAction('update-install') }, err))
      }
  }
}
