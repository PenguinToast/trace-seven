import { useEffect } from 'react'
import { fullArt } from './cardArt.ts'

// Mirror only the values this seat can see. A face-down card may have
// public counters even though it has no art URL.
function updateSummary(preview: HTMLElement, source: HTMLElement) {
  preview.querySelector('.tokenSummary')?.remove()
  const summary = document.createElement('div')
  summary.className = 'tokenSummary'
  for (const token of source.querySelectorAll<HTMLElement>('.tokens .token[data-stat][data-description]')) {
    if (token.closest('[data-preview]') !== source) continue
    const item = document.createElement('span')
    item.className = 'tokenSummaryItem'
    item.dataset.stat = token.dataset.stat
    const icon = token.querySelector('svg')
    if (icon) item.append(icon.cloneNode(true))
    item.append(token.dataset.description!)
    summary.append(item)
  }
  if (source.dataset.actionNote) {
    const note = document.createElement('span')
    note.className = 'previewAction'
    note.textContent = source.dataset.actionNote
    summary.append(note)
  }
  if (summary.childElementCount) preview.append(summary)
}

// Prefer the left rail on the table. In dialogs take the roomier side,
// or the space above/below a full-width row. Never cover the source.
function place(preview: HTMLElement, source: HTMLElement) {
  // Rotated ice and overlapping root art extend beyond their wrappers.
  const card = source.querySelector(source.closest('.rootStack') ? '.cardart, .cardback' : ':scope > .face') ?? source
  const { left, right, top, bottom } = card.getBoundingClientRect()
  const w = document.documentElement.clientWidth, h = window.innerHeight
  const gap = 12, ratio = 5 / 7
  const space = (n: number) => Math.max(0, n - gap * 2)
  const position = (x: number, y: number) => {
    preview.style.left = x + 'px'
    preview.style.top = y + 'px'
  }
  const art = preview.querySelector('img')
  if (!art) {
    // Keep a counters-only tooltip adjacent to the face-down card.
    preview.style.width = 'max-content'
    const x = Math.max(gap, Math.min(w - gap - preview.offsetWidth, (left + right - preview.offsetWidth) / 2))
    if (space(top) >= preview.offsetHeight) return position(x, top - gap - preview.offsetHeight)
    if (space(h - bottom) >= preview.offsetHeight) return position(x, bottom + gap)
    const west = left >= w - right
    preview.style.width = Math.min(preview.offsetWidth, space(west ? left : w - right)) + 'px'
    return position(west ? left - gap - preview.offsetWidth : right + gap, (h - preview.offsetHeight) / 2)
  }
  const size = Math.min(375, space(w), space(h) * ratio)
  const available = [space(left), space(w - right), space(top) * ratio, space(h - bottom) * ratio]
  const dialog = source.closest('dialog')?.getBoundingClientRect()
  const rail = !dialog && source.closest('.table')
  const outside = dialog && space(w - dialog.right) >= size * .74
  let edge = (rail && available[0] >= size) || available[0] >= available[1] ? 0 : 1
  if (available[edge] < size * 0.82) edge = available.indexOf(Math.max(...available))
  if (outside) edge = 1
  const room = outside ? space(w - dialog.right) : edge < 2 ? available[edge] : space(w)
  const width = Math.min(art.nextElementSibling ? 375 : size, room)
  preview.style.width = width + 'px'
  // Measure the wrapped summary at its final width. Shrink only the art
  // if needed so wrapping cannot repeatedly change the available height.
  const extra = art.nextElementSibling ? preview.offsetHeight - art.offsetHeight : 0
  const maxHeight = edge < 2 ? space(h) : available[edge] / ratio
  const artWidth = Math.max(0, Math.min(width, (maxHeight - extra) * ratio))
  art.style.width = artWidth + 'px'
  const height = artWidth / ratio + extra
  const scores = source.closest('.scoreTray') && source.closest('.players')
  if (scores && edge === 1) {
    const x = Math.min(scores.getBoundingClientRect().right + gap, w - gap - width)
    return position(x, Math.max(gap, Math.min(h - gap - height, (top + bottom - height) / 2)))
  }
  position(
    outside ? dialog.right + gap : edge === 0 ? gap : edge === 1 ? w - gap - width : (w - width) / 2,
    edge === 2 ? gap : edge === 3 ? h - gap - height : (h - height) / 2,
  )
}

// Delegate across the application so moving along a row of cards never
// rerenders the board. Only the card the mouse settles on loads large art.
export function CardPreview() {
  useEffect(() => {
    let source: HTMLElement | undefined
    let timer: number | undefined
    const preview = document.createElement('div')
    preview.className = 'hoverPreview'
    preview.setAttribute('popover', 'manual')
    preview.setAttribute('aria-hidden', 'true')
    const clear = () => {
      clearTimeout(timer)
      changes.disconnect()
      preview.remove()
      preview.replaceChildren()
      source = undefined
    }
    const changes = new MutationObserver((records) => {
      const el = source
      if (!el?.isConnected || el.dataset.preview !== preview.dataset.thumb) return clear()
      if (records.some(record => el.contains(record.target))) {
        updateSummary(preview, el)
        if (!preview.childElementCount) return clear()
        place(preview, el)
      }
    })
    const enter = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse' || e.buttons) return
      const el = e.target instanceof Element && e.target.closest<HTMLElement>('[data-preview]')
      if (!el || el === source) return
      clear()
      source = el
      timer = window.setTimeout(() => {
        const thumb = el.dataset.preview
        if (thumb === undefined || !el.isConnected || !el.matches(':hover')) return clear()
        preview.dataset.thumb = thumb
        if (thumb) {
          const img = new Image()
          img.alt = ''
          img.className = 'hoverArt'
          img.src = fullArt(thumb)
          preview.append(img)
        }
        updateSummary(preview, el)
        if (!preview.childElementCount) return clear()
        // The top layer escapes scrolling and animated dialog bounds.
        const parent = el.closest('dialog') ?? document.body
        parent.append(preview)
        preview.showPopover?.()
        place(preview, el)
        changes.observe(document.body, { childList: true, subtree: true })
        changes.observe(el, { attributeFilter: ['data-preview', 'data-description', 'data-stat', 'data-action-note'], subtree: true })
      }, 170)
    }
    const leave = (e: PointerEvent) => {
      if (source && (!(e.relatedTarget instanceof Node) || !source.contains(e.relatedTarget))) clear()
    }
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    // A moving hand or a new result can put a card under a stationary
    // cursor. Wait for real pointer motion before covering the board.
    document.addEventListener('pointermove', enter, options)
    document.addEventListener('pointerout', leave, options)
    document.addEventListener('pointerdown', clear, options)
    document.addEventListener('keydown', clear, options)
    document.addEventListener('scroll', e => {
      if (source && preview.isConnected && e.target instanceof Node && e.target.contains(source)) place(preview, source)
    }, options)
    window.addEventListener('blur', clear, { signal: events.signal })
    window.addEventListener('resize', clear, options)
    return () => {
      clear()
      events.abort()
    }
  }, [])
  return null
}
