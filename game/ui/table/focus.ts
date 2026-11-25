import type { Side } from '../../types.ts'

export const discardButton = (s: Side) =>
  document.querySelector<HTMLElement>('.sitename[data-discard="' + s + '"]') ||
  document.querySelector<HTMLElement>('.zones [data-discard="' + s + '"]')

export function reveal(button: HTMLElement) {
  const row = button.closest<HTMLElement>('.hand, .rig, .serverrow')
  if (!row) {
    button.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    return
  }
  // Use the wrapper for hand cards, whose faces tilt and slide as they enter.
  const tile = button.closest('.cardWrap, .site')!
  const bounds = row.getBoundingClientRect()
  const rect = tile.getBoundingClientRect()
  if (rect.left < bounds.left + 6 || rect.right > bounds.right - 6)
    row.scrollLeft += rect.left - bounds.left - (row.clientWidth - rect.width) / 2
  if (row.matches('.serverrow')) {
    // Keep the target clear of the server name, pinned at the Corp end.
    const area = button.closest('.icebank > div, .roots')
    if (area && row.scrollHeight > row.clientHeight) {
      const style = getComputedStyle(row)
      const top = bounds.top + (parseFloat(style.scrollPaddingTop) || 0)
      const bottom = bounds.bottom - (parseFloat(style.scrollPaddingBottom) || 0)
      const r = area.getBoundingClientRect()
      if (r.top < top || r.bottom > bottom)
        row.scrollTop += r.top - top - Math.max(6, (bottom - top - r.height) / 2)
    }
  }
  const panel = button.closest('.table')!.querySelector<HTMLElement>('.desk')!
  const floor = innerHeight - (getComputedStyle(panel).position === 'sticky' ? panel.offsetHeight : 0)
  const r = row.matches('.serverrow')
    ? bounds.height <= floor ? bounds : button.getBoundingClientRect()
    : tile.getBoundingClientRect()
  const top = Math.max(bounds.top, r.top - 12)
  const bottom = Math.min(bounds.bottom, r.bottom + 8)
  if (top < 0 || bottom > floor) window.scrollBy(0, Math.min(top, bottom > floor ? bottom - floor : 0))
}

export const focusServer = (button?: HTMLElement | null) => {
  if (button) {
    reveal(button)
    button.focus({ preventScroll: true })
  }
}
