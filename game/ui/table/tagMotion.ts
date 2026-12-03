import { duration } from '../animationSpeed.ts'
import { identityName } from '../cards/names.ts'
import type { tagChange } from './changeSummary.ts'
import { boardFlash, midX, midY } from './motionElements.ts'
import './tagMotion.css'

type Anchor = { el: Element; box: DOMRect }
type Change = NonNullable<ReturnType<typeof tagChange>>

// The train of sparks follows the same curve, a few frames behind.
function trajectory(target: DOMRect, clearing: boolean, from?: DOMRect) {
  const x = midX(target), y = midY(target)
  const dx = clearing ? (x > innerWidth - 48 ? -25 : 25) : from ? midX(from) - x : 0
  const dy = clearing ? -Math.min(62, y - 16) : from ? midY(from) - y : 0
  const lift = !clearing && from ? Math.min(46, Math.hypot(dx, dy) * .24) : 0
  return Array.from({ length: 19 }, (_, i) => {
    const t = i / 18, u = t * t * (3 - 2 * t)
    const f = clearing ? u : 1 - u
    const scale = clearing ? 1 - u * .8 : 1.3 - u * .65
    return {
      opacity: Math.min(1, t * 7, (1 - t) * 5),
      transform: `translate(${dx * f}px, ${dy * f - lift * Math.sin(Math.PI * u)}px) scale(${scale}) rotate(${u * 90}deg)`,
    }
  })
}

export function animateTags({ layer, moves }: { layer: HTMLElement; moves: Animation[] },
  change: Change, target: Anchor, from?: Anchor) {
  const clearing = change.amount < 0
  const color = clearing ? '#72f3cc' : '#ff7892'
  const seat = target.el.closest('.pilot')!
  const space = seat.getBoundingClientRect().right - target.box.right
  layer.style.setProperty('--tag-color', color)
  const x = midX(target.box), y = midY(target.box)
  function part(name: string) {
    const el = document.createElement('div')
    el.className = name
    el.style.left = x + 'px'
    el.style.top = y + 'px'
    layer.append(el)
    return el
  }
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0) {
    const move = el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' })
    moves.push(move)
    return move
  }

  // Fly from the exact public copy or form the reticle in place. On
  // removal the reticle lifts off the count, even when other tags remain.
  if (from && !change.source?.identity)
    moves.push(boardFlash(from.el, { color, style: 'rim', ms: 342, peak: .17 }))
  const route = trajectory(target.box, clearing, from?.box)
  const travel = clearing ? 315 : from ? 395 : 220
  if (from || clearing) for (let n = 1; n <= 6; n++) {
    const spark = part('tagSpark')
    spark.style.width = spark.style.height = (5 - .5 * n) + 'px'
    fx(spark, route, travel, n * 12)
  }
  const reticle = part('tagReticle')
  reticle.append(target.el.querySelector('svg')!.cloneNode(true))
  fx(reticle, route, travel)

  const lock = part('tagLock')
  lock.style.width = target.box.width + 6 + 'px'
  lock.style.height = target.box.height + 4 + 'px'
  for (let i = 0; i < 4; i++) lock.append(document.createElement('i'))
  const at = clearing ? 0 : from ? 263 : 90
  const brackets = fx(lock, clearing ? [{ opacity: 1, scale: 1 }, { opacity: 0, scale: 1.8, rotate: '22deg' }] : [
    { opacity: 0, scale: 1.95 }, { opacity: 1, scale: .97, offset: .25 },
    { opacity: 1, scale: 1.05, offset: .7 }, { opacity: 0, scale: 1.1 },
  ], clearing ? 300 : 460, at)
  const halo = fx(part('tagHalo'), [
    { opacity: 0, scale: .25 }, { opacity: .95, scale: .62, offset: .18 }, { opacity: 0, scale: 1.8 },
  ], 398, at + 35)

  // If the stat row is full, light the actual receipt instead of covering
  // a pile, a click or the first server with a second copy of the text.
  const delay = clearing ? 48 : travel - 10
  if (space > 60 && !seat.querySelector('.extraPiles')) {
    const badge = part('tagResult')
    if (change.source) {
      const name = document.createElement('span')
      name.textContent = change.source.identity ? identityName(change.source.source) : change.source.source
      badge.append(name)
    }
    const label = document.createElement('b')
    label.textContent = change.label
    badge.append(label)
    if (badge.offsetWidth + 16 <= space) {
      badge.style.left = target.box.right + 10 + 'px'
      badge.style.top = y - badge.offsetHeight / 2 + 'px'
      return fx(badge, [
        { opacity: 0, translate: '0 5px' }, { opacity: 1, translate: '0', offset: .13 },
        { opacity: 1, offset: .75 }, { opacity: 0, translate: '0 -4px' },
      ], 714, delay)
    }
    badge.remove()
  }
  const line = seat.querySelector('.changeLine:has(.changeDelta[data-kind=tags])')
  if (!line) return clearing ? halo : brackets
  const pulse = boardFlash(line, { color, delay, ms: 640, peak: .18 })
  moves.push(pulse)
  return pulse
}
