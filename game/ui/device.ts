import { useRef, type MouseEvent, type PointerEvent } from 'react'

// Use the primary input so a narrow desktop window keeps desktop defaults.
export const touchDevice = () => matchMedia('(pointer: coarse)').matches

// iPadOS may advertise a desktop user agent even in a Home Screen app.
export function mobilePlatform() {
  if (/iPhone|iPad|iPod/.test(navigator.userAgent) ||
      (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) return 'ios'
  const hints = (navigator as Navigator & { userAgentData?: { platform?: string; mobile?: boolean } }).userAgentData
  if (/Android/.test(navigator.userAgent) || hints?.platform === 'Android') return 'android'
  if (hints?.mobile) return 'mobile'
}

export const standalone = () => matchMedia('(display-mode: standalone)').matches ||
  !!(navigator as Navigator & { standalone?: boolean }).standalone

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
