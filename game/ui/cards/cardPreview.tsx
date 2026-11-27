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

// A modal keeps a held card above a pile dialog and consumes the tap
// that closes it. Leave it up on release so the finger is out of the way.
function pin(preview: HTMLElement, x: number, close: () => void) {
  const dialog = document.createElement('dialog')
  dialog.className = 'touchPreview'
  dialog.setAttribute('aria-label', 'Card preview')
  if (x < innerWidth / 2) dialog.dataset.right = ''
  const button = document.createElement('button')
  button.className = 'bare'
  button.textContent = 'Tap to close'
  const layout = document.createElement('div')
  layout.append(preview, button)
  dialog.append(layout)
  dialog.onclick = close
  dialog.oncancel = close
  document.body.append(dialog)
  dialog.showModal()
  return dialog
}

// Delegate across the application. Only a held or hovered card loads
// large art, and pointer motion never rerenders the board.
export function CardPreview() {
  useEffect(() => {
    let source: HTMLElement | undefined
    let preview: HTMLElement | undefined
    let dialog: HTMLDialogElement | undefined
    let timer: number | undefined
    let press: PointerEvent | undefined
    let consumed = false
    const clear = () => {
      clearTimeout(timer)
      changes.disconnect()
      dialog?.close()
      dialog?.remove()
      preview?.remove()
      preview = undefined
      dialog = undefined
      source = undefined
      press = undefined
    }
    const changes = new MutationObserver((records) => {
      const el = source
      if (!preview || !el?.isConnected || el.dataset.preview !== preview.dataset.thumb) return clear()
      if (records.some(record => el.contains(record.target))) {
        updateSummary(preview, el)
        if (!preview.childElementCount) return clear()
        if (!dialog) place(preview, el)
      }
    })
    function schedule(el: HTMLElement, touch?: PointerEvent) {
      source = el
      press = touch
      const thumb = el.dataset.preview
      timer = window.setTimeout(() => {
        if (!el.isConnected || thumb !== el.dataset.preview || (!touch && !el.matches(':hover'))) return clear()
        preview = document.createElement('div')
        preview.className = 'hoverPreview'
        if (thumb !== undefined) preview.dataset.thumb = thumb
        if (thumb) {
          const img = new Image()
          img.alt = ''
          img.draggable = false
          img.className = 'hoverArt'
          img.src = fullArt(thumb)
          preview.append(img)
        } else if (touch) {
          const label = document.createElement('h3')
          label.textContent = 'Facedown'
          preview.append(label)
        }
        updateSummary(preview, el)
        if (!preview.childElementCount) return clear()
        if (touch) {
          consumed = true
          dialog = pin(preview, touch.clientX, clear)
        } else {
          preview.setAttribute('popover', 'manual')
          preview.setAttribute('aria-hidden', 'true')
          const parent = el.closest('dialog') ?? document.body
          parent.append(preview)
          preview.showPopover?.()
          place(preview, el)
        }
        changes.observe(document.body, { childList: true, subtree: true })
        changes.observe(el, { attributeFilter: ['data-preview', 'data-description', 'data-stat', 'data-action-note'], subtree: true })
      }, touch ? 375 : 170)
    }
    const cardAt = (e: PointerEvent, selector: string) =>
      e.target instanceof Element && e.target.closest<HTMLElement>(selector)
    const enter = (e: PointerEvent) => {
      if (dialog) return
      if (press) {
        if (e.pointerId === press.pointerId && Math.hypot(e.clientX - press.clientX, e.clientY - press.clientY) > 10)
          clear()
        return
      }
      if (e.pointerType !== 'mouse' || e.buttons) return
      const el = cardAt(e, '[data-preview]:not([data-custom-hover])')
      if (!el || el === source) return
      clear()
      schedule(el)
    }
    const leave = (e: PointerEvent) => {
      if (press || dialog) return
      if (source && (!(e.relatedTarget instanceof Node) || !source.contains(e.relatedTarget))) clear()
    }
    const down = (e: PointerEvent) => {
      if (e.isPrimary) consumed = false
      if (dialog) return
      clear()
      // A blank back has no hover content. Still consume a hold on it
      // so releasing it doesn't start a run or select a hidden card.
      const el = e.isPrimary && e.pointerType === 'touch' && cardAt(e, '[data-preview], .cardWrap')
      if (el) schedule(el, e)
    }
    const up = (e: PointerEvent) => {
      if (e.pointerId !== press?.pointerId) return
      if (dialog) press = undefined
      else clear()
    }
    // A browser can synthesize the click on the new dialog or the
    // underlying card. Neither should act on the hold's release.
    const suppress = (e: Event) => {
      e.preventDefault()
      e.stopPropagation()
    }
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    document.addEventListener('pointermove', enter, options)
    document.addEventListener('pointerout', leave, options)
    document.addEventListener('pointerdown', down, options)
    document.addEventListener('pointerup', up, options)
    document.addEventListener('pointercancel', up, options)
    document.addEventListener('click', e => { if (consumed && e.detail) suppress(e) }, options)
    document.addEventListener('contextmenu', e => { if (press || consumed) suppress(e) }, options)
    document.addEventListener('dragstart', e => {
      if (consumed) suppress(e)
      else if (press) clear()
    }, options)
    document.addEventListener('keydown', e => {
      if (!press) consumed = false
      if (dialog) e.stopPropagation() // Keep native Escape and the close button.
      else clear()
    }, options)
    document.addEventListener('scroll', e => {
      if (!source || dialog || !(e.target instanceof Node) || !e.target.contains(source)) return
      if (press) clear()
      else if (preview) place(preview, source)
    }, options)
    window.addEventListener('blur', clear, { signal: events.signal })
    window.addEventListener('resize', () => { if (!dialog) clear() }, options)
    return () => {
      clear()
      events.abort()
    }
  }, [])
  return null
}
