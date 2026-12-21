import { Component, useLayoutEffect, useRef, type RefObject } from 'react'
import { eventRewind } from '../../engine/eventWindow.ts'
import type { Face, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { glide } from './glide.ts'
import { hostedRows } from './hosted.ts'
import { captureFanSlot } from './fanOrigins.ts'
import { midX, midY } from './motionElements.ts'
import { onMotionEnd } from './motionLifecycle.ts'
import type { BoardControls } from './useTableControls.ts'

type Boxes = Map<HTMLElement, DOMRect>
type Props = {
  fan: RefObject<HTMLElement | null>; boxes: RefObject<Boxes | null>
  host: Face; view: View; timeline: string
}

// Read the painted copy before React removes it, including any scroll
// or interrupted glide. A pending command alone never moves a card.
class FanCapture extends Component<Props> {
  getSnapshotBeforeUpdate(previous: Props) {
    const { host, view, timeline } = this.props
    const fan = this.props.fan.current
    if (!fan || previous.view === view || previous.timeline !== timeline || previous.host.uid !== host.uid ||
        eventRewind(previous.view, view) || fan.hasAttribute('data-yield') || fan.closest('.still')) return null
    const next = hostedRows(host).map(row => row.face.uid)
    const old = hostedRows(previous.host)
    if (old.length === next.length && old.every((row, i) => row.face.uid === next[i])) return null
    const kept = new Set(next)
    const boxes: Boxes = new Map()
    const port = fan.querySelector('.hostFanScroll')?.getBoundingClientRect()
    for (const el of fan.querySelectorAll<HTMLElement>('.hostFanPanel, .hostFanHeader > *, [data-host-slot]')) {
      const uid = el.dataset.hostSlot
      if (!uid || kept.has(uid)) boxes.set(el, el.getBoundingClientRect())
      else {
        const box = el.querySelector('.cardart, .cardback')?.getBoundingClientRect()
        if (box?.width && port && midX(box) >= port.left && midX(box) < port.right &&
            midY(box) >= port.top && midY(box) < port.bottom) captureFanSlot(view, uid, box)
      }
    }
    return boxes
  }
  componentDidUpdate(_previous: Props, _state: unknown, boxes?: Boxes | null) {
    this.props.boxes.current = boxes ?? null
  }
  render() { return null }
}

export function useHostFanMotion(fan: Props['fan'], host: Face, { v, timeline }: BoardControls, close: () => void) {
  const boxes = useRef<Boxes | null>(null)
  const moves = useRef<Animation[]>([])
  const empty = !host.hosted?.length
  const cancel = () => {
    for (const move of moves.current) move.cancel()
    moves.current = []
  }
  useLayoutEffect(() => cancel, [host.uid, timeline])
  useLayoutEffect(() => {
    const before = boxes.current
    if (!before || empty) return
    boxes.current = null
    cancel()
    // Let the blade cross the old slot before the row closes the gap.
    // Only the backdrop stretches. Keep labels and controls undistorted.
    const ends = [...before].filter(([el]) => el.isConnected).map(([el, old]) =>
      ({ el, old, end: el.getBoundingClientRect() }))
    for (const { el, old, end } of ends) {
      if (!end.width || !end.height) continue
      const shell = el.matches('.hostFanPanel')
      const move = glide(el, undefined, midX(old) - midX(end), midY(old) - midY(end), duration(312),
        shell ? old.width / end.width : 1, shell ? old.height / end.height : 1, 'cubic-bezier(.69,0,.29,1)')
      if (move) moves.current.push(move.move)
    }
  })
  useLayoutEffect(() => {
    if (!empty) return
    const el = fan.current
    const panel = el?.querySelector<HTMLElement>('.hostFanPanel')
    const box = panel && boxes.current?.get(panel)
    if (!el || !box || el.closest('.still')) { close(); return }
    // A second trash may catch the panel mid-glide. Hold its painted
    // rectangle for the fade. The last cut outlives the fan.
    cancel()
    el.style.left = box.left + 'px'
    el.style.top = box.top + 'px'
    el.style.width = box.width + 'px'
    el.style.height = box.height + 'px'
    const fade = el.animate([{ opacity: 1 }, { opacity: 0 }], { duration: duration(145), fill: 'forwards' })
    fade.id = 'boardMotion'
    let live = true
    onMotionEnd(fade, () => { if (live) close() })
    return () => { live = false; fade.cancel(); el.style.width = ''; el.style.height = '' }
  }, [empty, timeline, host.uid])
  return <FanCapture fan={fan} boxes={boxes} host={host} view={v} timeline={timeline} />
}
