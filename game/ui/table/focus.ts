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
    // Keep the label of tall servers visible. For stacked ice, reveal the ice itself.
    const area = button.closest('.icebank > div') || tile
    const r = area.getBoundingClientRect()
    if (r.top < bounds.top || r.bottom > bounds.bottom)
      row.scrollTop += r.top - bounds.top - Math.max(6, (row.clientHeight - r.height) / 2)
  }
  const panel = button.closest('.table')!.querySelector<HTMLElement>('.desk')!
  const floor = innerHeight - (getComputedStyle(panel).position === 'sticky' ? panel.offsetHeight : 0)
  const r = tile.getBoundingClientRect()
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
