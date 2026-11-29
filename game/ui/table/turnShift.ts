import { duration } from '../animationSpeed.ts'
import { clearOnInteraction } from './motionElements.ts'

// Each rail runs from the edge of the mat to the caption. Keeping the
// lights on the rails lets the caption grow, e.g. for a start-of-turn choice.
const sweep: Keyframe[] = [
  { transform: 'translateX(0) scaleX(0)', easing: 'ease-in' },
  { transform: 'translateX(0) scaleX(.5)', offset: 1 / 3 },
  { transform: 'translateX(16%) scaleX(.68)', offset: .5 },
  { transform: 'translateX(50%) scaleX(.5)', offset: 2 / 3, opacity: 1, easing: 'ease-out' },
  { transform: 'translateX(100%) scaleX(0)', opacity: 0 },
]

export function showShift(ownTurn: boolean) {
  if (document.documentElement.classList.contains('still')) return
  const mat = document.querySelector('.table')
  const title = mat?.querySelector('.divider .turnTitle')
  const seat = mat?.querySelector('.pilot.active')
  if (!mat || !title || !seat) return
  const moves: Animation[] = []
  const play = (el: Element, frames: Keyframe[], ms: number, delay = 0) => {
    const move = el.animate(frames, { duration: duration(ms), delay: duration(delay) })
    move.id = 'boardMotion'
    moves.push(move)
    return move
  }
  const avatar = seat.querySelector<HTMLElement>('.avatar')
  const portrait = avatar && avatar.offsetWidth > 0
  const lights = Array.from(mat.querySelectorAll('.turnRail'), rail => {
    const light = document.createElement('span')
    light.className = 'shiftStreak'
    rail.append(light)
    play(light, sweep, 315)
    return light
  })
  play(title, [{ translate: ownTurn ? '0 5px' : '0 -5px', opacity: .7, easing: 'ease-out' }, {}], 208)
  const glow = { color: 'white', textShadow: '0 0 7px var(--c)' }
  play(title.parentElement!, [{}, {
    ...glow, borderColor: 'var(--c)', backgroundColor: 'color-mix(in srgb, var(--c) 24%, #10232f)', offset: .25,
  }, {}], 316, 75)
  for (const pip of seat.querySelectorAll('.clickPips svg[fill=currentColor]')) {
    play(pip, [{}, { color: 'white', scale: '1.09', filter: 'drop-shadow(0 0 6px var(--c))', offset: .26 }, {}], 245, 100)
  }
  const last = play(portrait ? avatar : seat.querySelector('.introSeat, .ident h3') ?? seat,
    [{}, { ...(portrait ? { boxShadow: 'var(--turn-ring), 0 0 16px var(--c)' } : glow), offset: .17 }, {}], 292, 100)
  return clearOnInteraction(last, () => {
    moves.forEach(move => move.cancel())
    lights.forEach(light => light.remove())
  }, mat)
}
