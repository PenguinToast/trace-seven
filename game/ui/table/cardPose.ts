import { midX, midY } from './motionElements.ts'

// Sample the flat carrier outside the rotating front and back. The
// viewport box gives the center. Its width includes tilt, so recover
// the printed dimensions from the matrix and individual CSS scale.
export function paintedPose(el: HTMLElement) {
  const style = getComputedStyle(el)
  const m = new DOMMatrix(style.transform === 'none' ? undefined : style.transform)
  const scale = parseFloat(style.scale) || 1
  return {
    box: el.getBoundingClientRect(),
    width: parseFloat(style.width) * scale * Math.hypot(m.a, m.b),
    strip: parseFloat(style.height) * scale * Math.hypot(m.c, m.d),
    angle: (parseFloat(style.rotate) || 0) + Math.atan2(m.b, m.a) * 180 / Math.PI,
    opacity: Number(style.opacity),
  }
}

export function smallCard(box: DOMRect) {
  const h = Math.min(160, Math.max(78, box.height))
  return new DOMRect(midX(box) - h * 5 / 14, midY(box) - h / 2, h * 5 / 7, h)
}
