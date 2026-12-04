import type { MouseEvent } from 'react'

// Some browsers send contextmenu on press. If we open a dialog then,
// releasing outside its bounds immediately dismisses it. Keyboard and
// post-release context menus can open directly.
export function inspectMenu(e: MouseEvent, inspect: () => void) {
  e.preventDefault()
  if (!e.buttons) return inspect()

  const { currentTarget, button } = e
  const pending = new AbortController()
  const options = { capture: true, once: true, signal: pending.signal }
  const cancel = () => pending.abort()
  // Focus moves to the dialog during inspection. Only leaving the window
  // should cancel the gesture.
  window.addEventListener('blur', cancel, { signal: pending.signal })
  window.addEventListener('pointercancel', cancel, options)
  window.addEventListener('pointerdown', cancel, options)
  window.addEventListener('mouseup', up => {
    if (up.button !== button || !currentTarget.isConnected ||
      !(up.target instanceof Node && currentTarget.contains(up.target))) return cancel()
    // WebKit follows a Control-click menu with a primary click. Consume
    // that click without affecting the next press or a keyboard activation.
    if (button === 0) {
      window.addEventListener('click', click => {
        cancel()
        if (click.detail && click.target instanceof Node && currentTarget.contains(click.target))
          click.stopPropagation()
      }, options)
    } else cancel()
    inspect()
  }, options)
}
