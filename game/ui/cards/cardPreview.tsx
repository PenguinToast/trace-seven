import { cardLabel } from './names.ts'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect } from 'react'
import { isHoverMove } from '../device.ts'
import type { Language } from '../i18n/translator.ts'
import { cardSurface, fullArt, preparePrint, previewTranslation, rememberCardPrint, showLoadedPrint } from './cardArt.ts'
import { previewArt, useCardArt } from './artwork.ts'
import { systemPrintingForArt } from './systemArt.ts'
import { systemPreview } from './SystemRules.tsx'
import { counterIcon } from './CardTokens.tsx'
import { decisionAreas, freeRegions } from '../table/fanPlacement.ts'

// Mirror only the values this seat can see. A face-down card may have
// public counters even though it has no art URL.
function updateSummary(preview: HTMLElement, source: HTMLElement, t: Translate, reading: boolean) {
  preview.querySelector('.tokenSummary')?.remove()
  const summary = document.createElement('div')
  summary.className = 'tokenSummary'
  if (source.dataset.seen) {
    const item = document.createElement('span')
    item.className = 'tokenSummaryItem'
    item.dataset.stat = 'seen'
    item.append(counterIcon('seen'), source.dataset.seen)
    summary.append(item)
  }
  for (const token of source.querySelectorAll<HTMLElement>('.tokens .token[data-stat][data-description]')) {
    if (token.closest('[data-preview]') !== source) continue
    const item = document.createElement('span')
    item.className = 'tokenSummaryItem'
    for (const field of ['stat', 'stealth', 'empty']) {
      const value = token.dataset[field]
      if (value !== undefined) item.dataset[field] = value
    }
    const icon = token.querySelector('svg')
    if (icon) item.append(icon.cloneNode(true))
    item.append(t(catalogKey(token.dataset.description!)))
    summary.append(item)
  }
  if (source.dataset.limitNote) {
    const limits = document.createElement('span')
    limits.className = 'ability-limit-detail'
    limits.textContent = source.dataset.limitNote
    summary.append(limits)
  }
  if (source.dataset.actionNote) {
    const note = document.createElement('span')
    note.className = 'previewAction'
    // Action notes already contain localized card names, amounts and actions.
    note.textContent = reading && source.dataset.seen ? t('Inspect') : source.dataset.actionNote
    summary.append(note)
  }
  const notes = preview.querySelector('.previewNotes')
  if (notes && source.dataset.seen) notes.prepend(summary)
  else if (summary.childElementCount) (notes ?? preview).append(summary)
}

// Measure the full card even on an overlapping stack or a hosted-card tab.
// Workshop rows also need space for the quantity controls beside the title.
function previewAnchor(source: HTMLElement) {
  const row = source.closest('.ws-card')
  if (row) return row.getBoundingClientRect()
  const face = source.closest('.cardWrap')?.querySelector(':scope > .face')
  const rect = (face ? cardSurface(face) : source).getBoundingClientRect()
  const tabs = face?.parentElement?.querySelectorAll(':scope > :is(.hostTab, .choiceBadge)')
  if (!tabs?.length) return rect
  // Keep the path between the host and its exposed attachment clear.
  let { left, top, right, bottom } = rect
  for (const tab of tabs) {
    const strip = tab.getBoundingClientRect()
    left = Math.min(left, strip.left)
    top = Math.min(top, strip.top)
    right = Math.max(right, strip.right)
    bottom = Math.max(bottom, strip.bottom)
  }
  return new DOMRect(left, top, right - left, bottom - top)
}

// Start beside the source, then move just far enough to clear a nearby
// panel. A wide dialog shouldn't send the preview across the screen.
function place(preview: HTMLElement, source: HTMLElement) {
  const anchor = previewAnchor(source)
  const { left, right, top, bottom } = anchor
  const w = document.documentElement.clientWidth, h = window.innerHeight
  const gap = 12, ratio = 5 / 7
  const space = (n: number) => Math.max(0, n - gap * 2)
  // Read the anchor first, then mount at the final wrapping width.
  // Only previews with notes or counters need a layout to measure text.
  function show(width: string) {
    preview.style.width = width
    if (preview.isConnected) return
    const parent = source.closest('dialog') ?? document.body
    parent.append(preview)
    preview.showPopover?.()
  }
  const position = (x: number, y: number, width: number, height: number) => {
    x = Math.max(gap, Math.min(w - gap - width, x))
    y = Math.max(gap, Math.min(h - gap - height, y))
    preview.style.translate = `${x}px ${y}px`
  }
  // Leave a highlighted counterpart and its connecting line readable
  // whenever the preview has room on both sides of its source.
  const here = source.closest('[data-linked]')
  function preferLeft(width: number) {
    if (!here || Math.min(space(left), space(w - right)) < width) return
    let east = 0, west = 0
    for (const end of document.querySelectorAll('[data-linked]')) {
      if (end === here) continue
      const box = end.getBoundingClientRect()
      if (box.left >= right) east++
      if (box.right <= left) west++
    }
    return west === east ? undefined : west < east
  }
  const art = preview.querySelector('img')
  const fan = source.closest('.hostFan')
  if (fan) {
    // Keep all the choices readable, including counters on sibling
    // cards. Explicit inspection still works when no preview fits.
    const cx = (left + right) / 2, cy = (top + bottom) / 2
    const regions = freeRegions(anchor, fan.getBoundingClientRect()).map(r => {
      const height = space(r.bottom - r.top)
      const width = Math.min(375, space(r.right - r.left), height * (art ? ratio : 4))
      const distance = Math.hypot(Math.max(0, r.left - cx, cx - r.right), Math.max(0, r.top - cy, cy - r.bottom))
      return { r, width, height, distance }
    })
    const best = regions.sort((a, b) => b.width - a.width || a.distance - b.distance)[0]
    if (!best || best.width < 90 || fan.hasAttribute('data-yield')) return preview.remove()
    const { r, width } = best
    show(width + 'px')
    const extra = art ? art.nextElementSibling ? preview.offsetHeight - art.offsetHeight : 0 : preview.offsetHeight
    const size = art ? Math.min(width, (best.height - extra) * ratio) : 0
    if (extra > best.height || (art && size <= anchor.width)) return preview.remove()
    if (art) art.style.width = size + 'px'
    const height = size / ratio + extra
    return position(Math.max(r.left + gap, Math.min(r.right - gap - width, cx - width / 2)),
      Math.max(r.top + gap, Math.min(r.bottom - gap - height, cy - height / 2)), width, height)
  }
  if (!art) {
    // Keep a counters-only tooltip adjacent to the face-down card.
    show('max-content')
    const { offsetWidth: width, offsetHeight: height } = preview
    const x = (left + right - width) / 2
    if (here && Math.max(space(left), space(w - right)) >= width) {
      const west = preferLeft(width) ?? left >= w - right
      return position(west ? left - gap - width : right + gap, (top + bottom - height) / 2, width, height)
    }
    if (space(top) >= height) return position(x, top - gap - height, width, height)
    if (space(h - bottom) >= height) return position(x, bottom + gap, width, height)
    const west = left >= w - right
    preview.style.width = Math.min(width, space(west ? left : w - right)) + 'px'
    return position(west ? left - gap - preview.offsetWidth : right + gap,
      (top + bottom - preview.offsetHeight) / 2, preview.offsetWidth, preview.offsetHeight)
  }
  const size = Math.min(375, space(w), space(h) * ratio)
  const container = source.closest('dialog, .desk, .players')
  const panel = container?.getBoundingClientRect()
  // Trade at most a fifth of the image width to leave the rest of a
  // picker visible. Measure both sides before choosing the closer edge.
  const nearLeft = panel && left - panel.left <= size / 2 && space(panel.left) >= size * .8
  const nearRight = panel && panel.right - right <= size / 2 && space(w - panel.right) >= size * .8
  const west = nearLeft ? panel.left : left
  const east = nearRight ? panel.right : right
  const useLeft = preferLeft(size * .85) ?? (nearLeft && nearRight ? left - west <= east - right
    : nearLeft || (!nearRight && west >= w - east))
  const beside = space(useLeft ? west : w - east)
  // A narrow picker can fill the screen. Leave its close control clear
  // when the preview has to share that space with the list.
  const close = container?.querySelector('.exit')?.getBoundingClientRect()
  const inset = close && close.bottom < top && close.bottom < h / 5 &&
    !nearLeft && !nearRight ? Math.max(0, close.bottom) : 0
  const above = space(top - inset), below = space(h - bottom)
  // Give translated rules and system consequences enough room to read when a short window
  // would otherwise squeeze them into a sliver beside the selected card.
  const notes = art.nextElementSibling?.classList.contains('previewNotes')
  const vertical = !notes && !nearLeft && !nearRight && beside < size && Math.max(above, below) * ratio > beside
  const room = notes ? Math.max(beside, Math.min(320, space(w))) : vertical ? space(w) : beside
  const width = Math.min(art.nextElementSibling ? 375 : size, room)
  show(width + 'px')
  // Measure the wrapped summary at its final width. Shrink only the art
  // if needed so wrapping cannot repeatedly change the available height.
  const extra = art.nextElementSibling ? preview.offsetHeight - art.offsetHeight : 0
  const maxHeight = vertical ? Math.max(above, below) : space(h - inset)
  const artWidth = Math.max(0, Math.min(width, (maxHeight - extra) * ratio))
  art.style.width = artWidth < width ? artWidth + 'px' : ''
  const height = artWidth / ratio + extra
  // Leave the rest of the hand visible while moving across the fan.
  if (vertical || (above >= height && source.closest('.hand'))) {
    const y = above >= below || above >= height ? top - gap - height : bottom + gap
    return position((left + right - width) / 2, y, width, height)
  }
  const y = Math.max(inset + gap, (top + bottom - height) / 2)
  return position(useLeft ? west - gap - width : east + gap, y, width, height)
}

// A modal keeps a held card above a pile dialog and consumes the tap
// that closes it. Leave it up on release so the finger is out of the way.
function pin(preview: HTMLElement, x: number, close: () => void, t: Translate) {
  const dialog = document.createElement('dialog')
  dialog.className = 'touchPreview'
  dialog.setAttribute('aria-label', t('Card preview'))
  if (x < innerWidth / 2) dialog.dataset.right = ''
  const button = document.createElement('button')
  button.className = 'bare'
  button.textContent = t('Tap to close')
  const layout = document.createElement('div')
  layout.append(preview, button)
  dialog.append(layout)
  dialog.onclick = close
  dialog.oncancel = close
  document.body.append(dialog)
  dialog.showModal()
  return dialog
}

// Supply readable text alongside a stock image when only the English
// printing is available. Resolve precisely the face already being shown.
function translatedPreview(art: string, language: Language) {
  const face = previewTranslation(art, language)
  if (!face) return
  const notes = document.createElement('div')
  notes.className = 'previewNotes'
  const copy = document.createElement('div')
  copy.className = 'previewTranslation'
  const heading = document.createElement('strong')
  heading.textContent = cardLabel(face.title)
  copy.append(heading, language.text(face.text))
  notes.append(copy)
  return notes
}

// Delegate across the application. Only a held or hovered card loads
// large art, and pointer motion never rerenders the board.
export function CardPreview() {
  const cardArt = useCardArt()
  const language = useLanguage()
  const { t } = language
  useEffect(() => {
    let source: HTMLElement | undefined
    let preview: HTMLElement | undefined
    let dialog: HTMLDialogElement | undefined
    let timer: number | undefined
    let warm: number | undefined
    let press: PointerEvent | undefined
    let keyboard = false
    let reading = false
    let consumed = false
    const clear = () => {
      clearTimeout(timer)
      clearTimeout(warm)
      changes.disconnect()
      dialog?.close()
      dialog?.remove()
      preview?.remove()
      preview = undefined
      dialog = undefined
      source = undefined
      press = undefined
      keyboard = false
      reading = false
    }
    const changes = new MutationObserver((records) => {
      const el = source
      if (!preview || !el?.isConnected || el.dataset.preview !== preview.dataset.thumb) return clear()
      if (!dialog && el.closest('.hostFan') && records.some(({ target }) => target instanceof Element &&
          target.closest('.hostFan, ' + decisionAreas) && !el.contains(target))) return clear()
      if (records.some(record => el.contains(record.target))) {
        if (!dialog && el.dataset.seen) reading = !!el.querySelector(keyboard ? '.seenBadge:focus' : '.seenBadge:hover')
        updateSummary(preview, el, t, reading)
        if (!preview.childElementCount) return clear()
        if (!dialog) place(preview, el)
      }
    })
    function schedule(el: HTMLElement, touch?: PointerEvent, focus = false) {
      source = el
      press = touch
      keyboard = focus
      const thumb = el.dataset.preview
      // A held card gets a head start. Skip quick taps, scrolling, blank
      // backs and data-saving connections. Only the preview needs the original.
      if (touch && thumb && !(navigator as Navigator & { connection?: { saveData?: boolean } }).connection?.saveData) {
        warm = window.setTimeout(() => {
          if (el.isConnected && thumb === el.dataset.preview) preparePrint(previewArt(cardArt, el, thumb))
        }, 120)
      }
      timer = window.setTimeout(() => {
        if (!el.isConnected || thumb !== el.dataset.preview || (!touch && !el.matches(keyboard ? ':focus-within' : ':hover'))) return clear()
        preview = document.createElement('div')
        preview.className = 'hoverPreview'
        if (thumb !== undefined) preview.dataset.thumb = thumb
        if (thumb) {
          const img = new Image()
          img.alt = ''
          img.draggable = false
          img.className = 'hoverArt'
          const art = previewArt(cardArt, el, thumb)
          img.decoding = 'async'
          img.src = fullArt(art)
          showLoadedPrint(img)
          preview.append(img)
          const print = systemPrintingForArt(thumb)
          const notes = print ? systemPreview(print, language) : translatedPreview(art, language)
          if (notes) preview.append(notes)
        } else if (touch) {
          const label = document.createElement('h3')
          label.textContent = t(el.dataset.choice ? 'Active choices' : 'Facedown')
          preview.append(label)
        }
        updateSummary(preview, el, t, reading)
        if (!preview.childElementCount) return clear()
        if (touch) {
          consumed = true
          dialog = pin(preview, touch.clientX, clear, t)
        } else {
          preview.setAttribute('popover', 'manual')
          preview.setAttribute('aria-hidden', 'true')
          place(preview, el)
          if (!preview.isConnected) return clear()
          const fan = el.closest('.hostFan')
          if (fan) changes.observe(fan, { attributeFilter: ['style', 'data-yield'] })
        }
        changes.observe(document.body, { childList: true, subtree: true })
        changes.observe(el, { attributeFilter: ['data-preview', 'data-seen', 'data-description', 'data-stat', 'data-action-note', 'data-limit-note'], subtree: true })
      }, touch ? 375 : 170)
    }
    // Inline definitions inside an inspect button own hover and long press.
    const cardAt = (e: PointerEvent, selector: string) =>
      e.target instanceof Element && !e.target.closest('.lessonTerm, .statTip, .hostTab, .hostLink')
        ? e.target.closest<HTMLElement>(selector) : null
    const enter = (e: PointerEvent) => {
      if (dialog) return
      if (press) {
        if (e.pointerId === press.pointerId && Math.hypot(e.clientX - press.clientX, e.clientY - press.clientY) > 10)
          clear()
        return
      }
      if (e.buttons || !isHoverMove(e)) return
      const el = cardAt(e, '[data-preview]:not([data-custom-hover])')
      if (!el) {
        if (source) clear()
        return
      }
      const badge = !!el.dataset.seen && !!cardAt(e, '.seenBadge')
      if (el === source) {
        keyboard = false
        // Moving between the back and its inspect button changes the
        // action hint without restarting the preview or loading the art again.
        if (reading !== badge && preview) {
          updateSummary(preview, el, t, badge)
          place(preview, el)
        }
        reading = badge
        return
      }
      clear()
      // A wide match log already shows the card and its rules in the side pane.
      if (el.closest('.eventBody')?.querySelector<HTMLElement>('.eventPreview')?.offsetWidth) return
      reading = badge
      schedule(el)
    }
    const leave = (e: PointerEvent) => {
      if (press || dialog || keyboard) return
      if (source && (!(e.relatedTarget instanceof Node) || !source.contains(e.relatedTarget))) clear()
    }
    const down = (e: PointerEvent) => {
      if (e.isPrimary) consumed = false
      if (dialog) return
      clear()
      // A blank back has no hover content. Still consume a hold on it
      // so releasing it doesn't start a run or select a hidden card.
      const el = e.isPrimary && e.pointerType === 'touch' && cardAt(e, '[data-preview], .cardWrap')
      if (el) {
        reading = !!cardAt(e, '.seenBadge')
        schedule(el, e)
      }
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
    document.addEventListener('load', rememberCardPrint, options)
    document.addEventListener('pointermove', enter, options)
    document.addEventListener('focusin', e => {
      if (dialog || press || !(e.target instanceof Element) || !e.target.matches(':focus-visible')) return
      const el = e.target.closest<HTMLElement>('[data-preview]')
      if (el?.dataset.seen) {
        clear()
        reading = e.target.matches('.seenBadge')
        schedule(el, undefined, true)
      }
    }, options)
    document.addEventListener('focusout', () => { if (keyboard) clear() }, options)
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
  }, [cardArt, language, t])
  return null
}
