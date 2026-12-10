// Top-layer help must stay on the same display as its control.
export function paneBounds(anchor: DOMRect) {
  const style = getComputedStyle(document.documentElement)
  const size = (property: string) => parseFloat(style.getPropertyValue('--' + property)) || 0
  const viewport = window.visualViewport
  let left = Math.max(size('safe-left'), viewport?.offsetLeft ?? 0)
  let right = Math.min(innerWidth - size('safe-right'), viewport ? viewport.offsetLeft + viewport.width : innerWidth)
  let top = Math.max(size('safe-top'), viewport?.offsetTop ?? 0)
  let bottom = Math.min(innerHeight - size('safe-bottom'), viewport ? viewport.offsetTop + viewport.height : innerHeight)
  if (size('left-pane-end')) {
    if (anchor.left + anchor.width / 2 < size('left-pane-end')) right = Math.min(right, size('left-pane-end'))
    else left = Math.max(left, size('right-pane-start'))
  }
  if (size('upper-pane-end')) {
    if (anchor.top + anchor.height / 2 < size('upper-pane-end')) bottom = Math.min(bottom, size('upper-pane-end'))
    else top = Math.max(top, size('lower-pane-start'))
  }
  return { left: left + 6, right: right - 6, top: top + 6, bottom: bottom - 6 }
}
