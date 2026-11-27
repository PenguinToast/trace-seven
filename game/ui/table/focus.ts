import type { Side } from '../../types.ts'

export const discardButton = (s: Side) =>
  document.querySelector<HTMLElement>('.sitename[data-discard="' + s + '"]') ||
  document.querySelector<HTMLElement>('.zones [data-discard="' + s + '"]')

export const runTarget = () =>
  document.querySelector<HTMLElement>('.icebank .encounter') ??
  document.querySelector<HTMLElement>('[data-run-ice=current] .face') ??
  document.querySelector<HTMLElement>('.site.invasion .roots')

export function reveal(button: HTMLElement) {
  const row = button.closest<HTMLElement>('.hand, .rig, .serverrow')
  if (!row) {
    button.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    return
  }
  // Use the wrapper for hand cards, whose faces tilt and slide as they enter.
  const site = button.closest<HTMLElement>('.site')
  const tile = site && site.offsetWidth + 12 <= row.clientWidth ? site : button.closest('.cardWrap, .site')!
  const bounds = row.getBoundingClientRect()
  const rect = tile.getBoundingClientRect()
  if (rect.left < bounds.left + 6 || rect.right > bounds.right - 6)
    row.scrollLeft += rect.left - bounds.left - (row.clientWidth - rect.width) / 2
  if (row.matches('.serverrow')) {
    // Keep the target clear of the server name, pinned at the Corp end.
    const area = button.closest('.icebank > div, .roots, .siteVerb')
    if (area && row.scrollHeight > row.clientHeight) {
      const style = getComputedStyle(row)
      const top = bounds.top + (parseFloat(style.scrollPaddingTop) || 0)
      const bottom = bounds.bottom - (parseFloat(style.scrollPaddingBottom) || 0)
      const r = area.getBoundingClientRect()
      if (r.top < top || r.bottom > bottom)
        row.scrollTop += r.top - top - Math.max(6, (bottom - top - r.height) / 2)
    }
  }
  const arena = row.closest<HTMLElement>('.arena')!
  const scroller = getComputedStyle(arena).overflowY === 'auto'
  const { top: ceiling, bottom: floor } = scroller
    ? arena.getBoundingClientRect()
    : { top: 0, bottom: innerHeight }
  // The action tab faces the Runner and the mark faces the Corp.
  // Anchor to the row so neither clips as the last install settles.
  if (scroller && button.matches('.siteVerb, .markFlag') && bounds.height > floor - ceiling) {
    const corp = !!arena.closest('.table.corp')
    const alignTop = button.matches('.markFlag') ? !corp : corp
    arena.scrollTop += alignTop ? bounds.top - ceiling : bounds.bottom - floor
    return
  }
  const r = row.matches('.serverrow')
    ? bounds.height <= floor - ceiling ? bounds : button.getBoundingClientRect()
    : tile.getBoundingClientRect()
  const top = Math.max(bounds.top, r.top - 12)
  const bottom = Math.min(bounds.bottom, r.bottom + 8)
  if (top < ceiling || bottom > floor) {
    const delta = Math.min(top - ceiling, bottom > floor ? bottom - floor : 0)
    if (scroller) arena.scrollTop += delta
    else window.scrollBy(0, delta)
  }
}

export const focusServer = (button?: HTMLElement | null) => {
  if (button) {
    reveal(button)
    button.focus({ preventScroll: true })
  }
}

// Rotation can move the only legal lesson target outside either scroll
// area. Recover the relevant part of the mat without changing focus or
// any pending selection.
export function reframeBoard() {
  const table = document.querySelector<HTMLElement>('.table')
  if (!table || document.querySelector('dialog[open]') || table.querySelector('.arena[inert]')) return
  const tray = table.querySelector('.discardHand') ??
    (table.dataset.phase === 'mulligan' || table.dataset.topic === 'hand' ? table.querySelector('.hand') : null)
  tray?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const mark = table.querySelector<HTMLElement>('button[data-guide], button[data-hint]')
  if (mark) reveal(mark)
  else if (!tray) {
    const target = runTarget() ?? table.querySelector<HTMLElement>('.site.target button.sitename, .addSite')
    if (target) reveal(target)
  }
}
