// Fit before the first paint. On rotation WebKit can deliver intermediate
// sizes, so finish the resize notifications before changing layout again.
export function observeLayout(update: () => void, ...targets: Element[]) {
  update()
  return observeResize(update, ...targets)
}

export function observeResize(update: () => void, ...targets: Element[]) {
  let frame: number | undefined
  const observer = new ResizeObserver(() => {
    if (frame !== undefined) return
    frame = requestAnimationFrame(() => {
      frame = undefined
      update()
    })
  })
  for (const target of targets) observer.observe(target)
  return () => {
    observer.disconnect()
    if (frame !== undefined) cancelAnimationFrame(frame)
  }
}
