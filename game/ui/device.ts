import { useRef, type MouseEvent, type PointerEvent } from 'react'

// Use the primary input so a narrow desktop window keeps desktop defaults.
export const touchDevice = () => matchMedia('(pointer: coarse)').matches

// WebKit can emit a stationary mouse move over the card uncovered by a
// tap on Back. A mouse on a tablet can still move or report hover.
export function isHoverMove(e: Pick<globalThis.PointerEvent, 'pointerType' | 'movementX' | 'movementY'>) {
  return e.pointerType === 'mouse' && (e.movementX !== 0 || e.movementY !== 0 || matchMedia('(any-hover: hover)').matches)
}

// WebKit can label a tap's click as a mouse event. Remember what started
// the press so only mouse and keyboard activation focus a new text field.
export function useFieldOpener(open: (focus: boolean) => void) {
  const mouse = useRef(false)
  return {
    onPointerDown: (e: PointerEvent) => { mouse.current = e.pointerType === 'mouse' },
    onClick: (e: MouseEvent) => open(e.detail === 0 || mouse.current),
  }
}
