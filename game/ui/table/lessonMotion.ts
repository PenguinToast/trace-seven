import { duration } from '../animationSpeed.ts'

export type GuideHeight = { height: number; below: boolean; guided: boolean; stop?: () => void }

// Keep the tools pinned. On a phone the top edge moves, beside the mat
// the bottom edge moves. Measure the new layout before animating either
// edge so the board can aim its glides at the final slots.
export function fitGuide(arena: HTMLElement, old: GuideHeight | undefined, time: number) {
  const table = arena.parentElement!
  // Carry the last step into the first independent decision. Later moves
  // use the ordinary table, including its own limits on the decision area.
  const guided = table.hasAttribute('data-lesson')
  if (!guided && !(old?.guided && table.hasAttribute('data-independent'))) return
  const below = guided ? !!getComputedStyle(table).getPropertyValue('--guide-limit') : old!.below
  const panel = table.querySelector<HTMLElement>(below ? '.desk' : '.desk > .task')!
  const height = panel.getBoundingClientRect().height
  const from = old?.height ?? height
  const next: GuideHeight = { height, below, guided }
  const delta = height - from
  if (!from || !height || Math.abs(delta) < 1) return next
  const timing = { duration: time, easing: 'cubic-bezier(.2,.72,.3,1)' }
  const move = panel.animate([
    { height: from + 'px', maxHeight: 'none', marginTop: below ? delta + 'px' : '0px' },
    { height: height + 'px', maxHeight: 'none', marginTop: '0px' },
  ], timing)
  move.id = 'boardMotion'
  let mat: Animation | undefined
  if (below && delta > 0) {
    // Let the fan travel through the space the guide is about to occupy.
    // Opposite padding and margin preserve the mat's content dimensions.
    mat = arena.animate([
      { paddingBottom: delta + 'px', marginBottom: -delta + 'px' },
      { paddingBottom: '0px', marginBottom: '0px' },
    ], timing)
    mat.id = 'boardMotion'
  }
  next.stop = () => {
    // A fast reply can replace this step halfway through the slide.
    next.height = from + delta * (move.effect?.getComputedTiming().progress ?? 1)
    move.cancel()
    mat?.cancel()
    next.stop = undefined
  }
  return next
}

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
