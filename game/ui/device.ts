import { useRef, type MouseEvent, type PointerEvent } from 'react'

// Use the primary input so a narrow desktop window keeps desktop defaults.
export const touchDevice = () => matchMedia('(pointer: coarse)').matches

// WebKit can label a tap's click as a mouse event. Remember what started
// the press so only mouse and keyboard activation focus a new text field.
export function useFieldOpener(open: (focus: boolean) => void) {
  const mouse = useRef(false)
  return {
    onPointerDown: (e: PointerEvent) => { mouse.current = e.pointerType === 'mouse' },
    onClick: (e: MouseEvent) => open(e.detail === 0 || mouse.current),
  }
}
