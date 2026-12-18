import { duration } from '../animationSpeed.ts'
import { boardFlash } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'

// Each rail runs from the edge of the mat to the caption. Keeping the
// lights on the rails lets the caption grow, e.g. for a start-of-turn choice.
const sweep: Keyframe[] = [
  { transform: 'translateX(0) scaleX(0)', easing: 'ease-in' },
  { transform: 'translateX(0) scaleX(.5)', offset: 1 / 3 },
  { transform: 'translateX(16%) scaleX(.68)', offset: .5 },
  { transform: 'translateX(50%) scaleX(.5)', offset: 2 / 3, opacity: 1, easing: 'ease-out' },
  { transform: 'translateX(100%) scaleX(0)', opacity: 0 },
]

export function showShift(ownTurn: boolean, refreshed?: number) {
  if (document.documentElement.classList.contains('still')) return
  const mat = document.querySelector('.table')
  const title = mat?.querySelector('.divider .turnTitle')
  const seat = mat?.querySelector('.pilot.active')
  if (!mat || !title || !seat) return
  const moves: Animation[] = []
  const play = (el: Element, frames: Keyframe[], ms: number, delay = 0) => {
    const move = el.animate(frames, { duration: duration(ms), delay: duration(delay) })
    moves.push(move)
  }
  const avatar = seat.querySelector<HTMLElement>('.avatar')
  const portrait = avatar && avatar.offsetWidth > 0
  const side = seat.classList.contains('runner') ? 'runner' : 'corp'
  const counters = Array.from(mat.querySelectorAll('[data-click-side=' + side + ']'), counter => {
    const full = [...counter.querySelectorAll('.clickSlot > svg[fill=currentColor]')].slice(0, refreshed)
    const number = counter.querySelector('.clickNumber')
    return full.length && number && getComputedStyle(number).display !== 'none' ? [number] : full
  })
  const lights = Array.from(mat.querySelectorAll('.turnRail'), rail => {
    const light = document.createElement('span')
    light.className = 'shiftStreak'
    rail.append(light)
    play(light, sweep, 315)
    return light
  })
  play(title, [{ translate: ownTurn ? '0 5px' : '0 -5px', opacity: .7, easing: 'ease-out' }, {}], 208)
  moves.push(boardFlash(title.parentElement!, { color: 'var(--c)', ms: 316, delay: 75, peak: .25 }))
  for (const lit of counters) {
    for (const [index, pip] of lit.entries()) {
      // Both seat colors reach white at the peak without animating the SVG fill.
      play(pip, [{}, { scale: '1.09', filter: 'drop-shadow(0 0 6px currentColor) brightness(2.4)', offset: .26 }, {}], 245, 70 + index * 42)
    }
  }
  const last = boardFlash(portrait ? avatar : seat.querySelector('.introSeat, .ident h3') ?? seat,
    { color: 'var(--c)', style: portrait ? 'portrait' : 'wash', ms: 292, delay: 100, peak: .17 })
  moves.push(last)
  return clearFlight(lights, moves, mat)
}
