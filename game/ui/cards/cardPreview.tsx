import { useEffect } from 'react'
import { fullArt } from './cardArt.ts'

// Prefer the left rail on the table. In dialogs take the roomier side,
// or the space above/below a full-width row. Never cover the source.
function place(preview: HTMLElement, source: HTMLElement) {
  const { left, right, top, bottom } = source.getBoundingClientRect()
  const w = document.documentElement.clientWidth, h = window.innerHeight
  const gap = 12, ratio = 5 / 7
  const size = Math.min(375, w - gap * 2, (h - gap * 2) * ratio)
  const space = (n: number) => Math.max(0, n - gap * 2)
  const available = [space(left), space(w - right), space(top) * ratio, space(h - bottom) * ratio]
  const dialog = source.closest('dialog')?.getBoundingClientRect()
  const rail = !dialog && source.closest('.table')
  if (dialog && space(w - dialog.right) >= size * .74) {
    const width = Math.min(size, space(w - dialog.right))
    preview.style.width = width + 'px'
    preview.style.left = (dialog.right + gap) + 'px'
    preview.style.top = (h - width / ratio) / 2 + 'px'
    return
  }
  let edge = (rail && available[0] >= size) || available[0] >= available[1] ? 0 : 1
  if (available[edge] < size * 0.82) edge = available.indexOf(Math.max(...available))
  const width = Math.min(size, available[edge])
  const height = width / ratio
  preview.style.width = width + 'px'
  preview.style.left = (edge === 0 ? gap : edge === 1 ? w - gap - width : (w - width) / 2) + 'px'
  preview.style.top = (edge === 2 ? gap : edge === 3 ? h - gap - height : (h - height) / 2) + 'px'
}

// Delegate across the application so moving along a row of cards never
// rerenders the board. Only the card the mouse settles on loads large art.
export function CardPreview() {
  useEffect(() => {
    let source: HTMLElement | undefined
    let timer: number | undefined
    const img = new Image()
    img.alt = ''
    img.className = 'hoverArt'
    img.setAttribute('popover', 'manual')
    const clear = () => {
      clearTimeout(timer)
      changes.disconnect()
      img.remove()
      img.removeAttribute('src')
      source = undefined
    }
    const changes = new MutationObserver(() => {
      if (!source?.isConnected || source.dataset.preview !== img.dataset.thumb) clear()
    })
    const enter = (e: PointerEvent) => {
      const el = e.target instanceof Element && e.target.closest<HTMLElement>('[data-preview]')
      if (!el || el === source || e.pointerType !== 'mouse' || e.buttons) return
      clear()
      source = el
      timer = window.setTimeout(() => {
        const thumb = el.dataset.preview
        if (!thumb || !el.isConnected || !el.matches(':hover')) return clear()
        img.dataset.thumb = thumb
        img.src = fullArt(thumb)
        place(img, el)
        // The top layer escapes scrolling and animated dialog bounds.
        const parent = el.closest('dialog') ?? document.body
        parent.append(img)
        img.showPopover?.()
        changes.observe(document.body, { childList: true, subtree: true })
        changes.observe(el, { attributeFilter: ['data-preview'] })
      }, 170)
    }
    const leave = (e: PointerEvent) => {
      if (source && (!(e.relatedTarget instanceof Node) || !source.contains(e.relatedTarget))) clear()
    }
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    document.addEventListener('pointerover', enter, options)
    document.addEventListener('pointerout', leave, options)
    document.addEventListener('pointerdown', clear, options)
    document.addEventListener('keydown', clear, options)
    document.addEventListener('scroll', e => {
      if (source && e.target instanceof Node && e.target.contains(source)) place(img, source)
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
