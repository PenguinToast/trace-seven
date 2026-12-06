import { duration } from '../animationSpeed.ts'

// Open a server from its title at the Corp end. Clip only the two
// decorative layers. The server, its tab and cards stay hittable.
export function revealServer(site: HTMLElement, corp: boolean) {
  const frame = site.querySelector<HTMLElement>('.siteFrame')!
  const time = Math.min(850, duration(385))
  const easing = 'cubic-bezier(.28,.04,.27,1)'
  const moves: Animation[] = []
  function play(el: Element, frames: Keyframe[], start = 0, end = 1) {
    const move = el.animate(frames, {
      duration: time * (end - start), delay: time * start, easing, fill: 'backwards',
    })
    move.id = 'boardMotion'
    moves.push(move)
    return move
  }
  const light = document.createElement('span')
  light.className = 'serverScan'
  frame.append(light)
  const edge = corp ? '100% 0 0' : '0 0 100%'
  for (const layer of site.querySelectorAll('.siteFrame, .siteRim'))
    play(layer, [{ clipPath: 'inset(' + edge + ')' }, { clipPath: 'inset(0)' }], 0, .79)
  play(light, [
    { translate: corp ? '0 100%' : '0 -100%', opacity: 0 },
    { opacity: 1, offset: .12 },
    { opacity: 1, offset: .79 },
    { translate: '0 0', opacity: 0 },
  ], 0, .79)
  play(site.querySelector('.sitename')!, [{ opacity: 0 }, {}], 0, .27)
  const node = site.querySelector('.node')
  if (node) {
    play(node, [{ opacity: 0, scale: '.78' }, { opacity: 1, scale: '1.04', offset: .74 }, {}], .14, .8)
    play(node.querySelector('span')!, [
      {}, { color: 'white', boxShadow: '0 0 21px var(--zone)', offset: .37 }, {},
    ], .24, .94)
  }
  for (const el of site.querySelectorAll('.serverDivider, .icebank > small, .siteEdge'))
    play(el, [{ opacity: 0 }, {}], .32, .78)
  // Hand over to the gold guide ring after the border has taken shape.
  const last = play(site, [{ boxShadow: 'none' }, {}], .51)
  const events = new AbortController()
  const clear = () => {
    if (events.signal.aborted) return
    events.abort()
    light.remove()
    for (const move of moves) move.cancel()
  }
  last.onfinish = last.oncancel = clear
  for (const name of ['pointerdown', 'keydown'])
    window.addEventListener(name, clear, { capture: true, signal: events.signal })
}
