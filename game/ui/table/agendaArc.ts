import { type Artwork } from '../cards/artwork.ts'
import type { View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { awardCaption, type Award } from './agendaFeedback.ts'
import { arcTally } from './counterCircuit.ts'
import { boardFlash, clearOnInteraction, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import './agendaArc.css'

// The face starts edge-on. Effects leaving it use its revealed position.
export const agendaOrigins = new WeakMap<Element, { x: number; y: number; delay: number }>()

// The score tray is optional and may omit this particular copy. The score
// button opens the whole pile. A match result has its own visible target.
function destination(table: Element, award: Award) {
  const result = table.querySelector('.ending')
  const seat = table.querySelector('.pilot.' + award.side)
  const track = result
    ? result.querySelector('.endingScore [data-side="' + award.side + '"]')
    : seat?.querySelector('.track')
  const row = result
    ? result.querySelector('.decisive[data-card="' + CSS.escape(award.id) + '"]')
    : seat?.querySelector('.scoreTray [data-uid="' + CSS.escape(award.uid ?? '') + '"]')
  const thumb = visibleBox(row?.querySelector('img'))
  const box = thumb ?? visibleBox(track)
  if (box && track) return { box, track, row: thumb && row, result }
}

export function animateAgenda(award: Award, previous: View, positions: Map<string, DOMRect>, cardArt: Artwork, advance?: string) {
  const table = document.querySelector('.table')
  if (!table || document.documentElement.classList.contains('still')) return
  const choice = table.querySelector('dialog[open] .choiceAward[data-agenda="' + CSS.escape(award.uid ?? award.id) + '"] img')
  if (choice) {
    const flip = choice.animate([
      { transform: 'perspective(240px) rotateY(85deg)' },
      { transform: 'perspective(240px) rotateY(-8deg)', offset: .72 }, {},
    ], { duration: duration(240), easing: 'ease-out' })
    flip.id = 'boardMotion'
    return () => flip.cancel()
  }
  const dest = destination(table, award)
  if (!dest) return
  const site = previous.servers.find(s => s.id === award.from)
  const installed = site?.root.find(f => f.uid === award.uid)
  const server = site && table.querySelector('[data-site="' + CSS.escape(site.id) + '"]')
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const prior = installed && positions.get(installed.uid)
  // A remote can vanish on scoring. Central steals start at the server,
  // never at an individual card in the Corp's hand or deck.
  const origin = prior && midX(prior) >= mat.left && midX(prior) <= mat.right &&
    midY(prior) >= mat.top && midY(prior) <= mat.bottom ? prior :
    visibleBox(server?.querySelector('.roots')) ?? visibleBox(server?.querySelector('.sitename'))
  const start = origin ?? mat

  const layer = document.createElement('div')
  layer.className = 'agendaArc ' + award.side
  layer.dataset.side = award.side
  layer.dataset.agenda = award.uid ?? award.id
  layer.setAttribute('aria-hidden', 'true')
  const svg = document.createElementNS(svgNS, 'svg')
  const back = previousFace('corp', installed, cardArt)
  back.classList.add('arcBack')
  const front = document.createElement('div')
  front.className = 'arcCard'
  front.style.backgroundImage = 'url(' + cardArt(cards[award.id].art) + ')'
  const label = document.createElement('div')
  const verb = document.createElement('span')
  verb.textContent = awardCaption(award)
  label.append(verb, cards[award.id].title)
  const foil = document.createElement('i')
  front.append(foil, label)
  layer.append(svg, back, front)
  table.append(layer)

  const moves: Animation[] = []
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0, easing = 'ease-out') {
    moves.push(el.animate(frames, {
      duration: duration(ms), delay: duration(delay), easing, fill: 'backwards',
    }))
  }
  const { width, height } = front.getBoundingClientRect()
  const x = midX(start), y = midY(start)
  const tx = midX(dest.box), ty = midY(dest.box)
  const clamp = (x: number, margin: number, bound: number) => Math.max(margin, Math.min(x, bound - margin))
  let hx = clamp(x + Math.sign(tx - x) * Math.min(70, Math.abs(tx - x) / 4), width * .58, innerWidth)
  let hy = clamp(y + 8, height * .55, innerHeight)
  const result = dest.result?.closest('.panel')?.getBoundingClientRect()
  if (result) {
    // Stage the reveal beside the outcome where space permits.
    if (result.left > width * 1.25) {
      hx = result.left - width * .65
      hy = clamp(ty - height * .48, height * .56, innerHeight)
    } else {
      const top = table.getBoundingClientRect().top
      hy = Math.max(top + height * .56, result.top - height * .54)
    }
  }
  const size = origin ? Math.min(1, Math.max(.48, origin.width / width)) : .68
  const turn = (x: number, y: number, size: number, roll: number, angle = 0) =>
    `translate(${x}px,${y}px) translate(-50%,-50%) perspective(640px) scale(${size}) rotate(${roll}deg) rotateY(${angle}deg)`
  const halfway = (angle: number) => turn((x + hx) / 2, (y + hy) / 2, .95, -4, angle)
  fx(back, [
    { opacity: 1, transform: turn(x, y, size, 0) }, { opacity: 1, transform: halfway(-90) },
  ], 70, 0, 'ease-in')

  // A short hold at the top of the flip, then one curved flight.
  // Sample the same quadratic as the light trail. No per-frame JS.
  const bend = ty > hy ? -24 : 40
  const shrink = dest.row ? dest.box.width / width : .21
  const flight = Array.from({ length: 17 }, (_, i) => {
    const t = i / 16, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
    return {
      offset: .5 + t * .5,
      opacity: Math.min(1, (1 - t) * 5),
      transform: turn(hx + (tx - hx) * u, hy + (ty - hy) * u + bend * bow,
        1 + (shrink - 1) * u + .08 * bow, -2 * (1 - u) + Math.sign(bend) * 11 * bow),
    }
  })
  fx(front, [
    { opacity: 1, transform: halfway(90), easing: 'cubic-bezier(.2,.65,.27,1)' },
    { opacity: 1, transform: turn(hx, hy, 1.03, -4, -9), offset: .25, easing: 'ease-out' },
    ...flight,
  ], 436, 70, 'linear')
  fx(foil, [
    { opacity: 0, translate: '-95%' }, { opacity: .9, offset: .38 }, { opacity: 0, translate: '95%' },
  ], 190, 90, 'linear')
  trace(svg, moves, `M${hx} ${hy} Q${(hx + tx) / 2} ${(hy + ty) / 2 + bend * 2} ${tx} ${ty}`, 272, 298)
  trace(svg, moves, `M${tx} ${ty}m-4 -6l-8 -12 m17 11l8 -14 M${tx} ${ty}m-4 6l-7 13 m15 -12l9 14`, 470, 155)

  const hue = getComputedStyle(layer).getPropertyValue('--c').trim()
  const chips = [...dest.track.querySelectorAll('.point')].slice(Math.max(0, previous[award.side].points))
  chips.forEach((chip, i) => fx(chip, [
    { opacity: .55 }, { opacity: 1, background: '#fffade', scale: '1 1.6', offset: .25 }, {},
  ], 165, 480 + Math.min(i, 4) * 34))
  if (dest.row) fx(dest.row, [
    { opacity: dest.result ? 1 : .55 }, { opacity: 1, borderColor: hue, offset: .24 }, {},
  ], 300, 450)
  moves.push(boardFlash(dest.track, { color: hue, ms: 310, delay: 480, peak: .23, easing: 'ease-out' }))
  const total = installed?.counters?.advancement
  let hold = 0
  if (advance && total && prior && origin === prior) {
    // Briefly finish the counter at its old slot. The new score and
    // all controls are already live. The pause never scales past 164 ms.
    hold = Math.min(164, duration(108))
    for (const move of moves) {
      const effect = move.effect!
      effect.updateTiming({ delay: (effect.getTiming().delay ?? 0) + hold })
    }
    const tally = arcTally(advance, total)
    Object.assign(tally.style, { left: x + 'px', top: y + 'px',
      width: size * width + 'px', height: size * height + 'px' })
    layer.append(tally)
    moves.unshift(tally.animate([{ opacity: 1 }, { opacity: 1, offset: .78 }, { opacity: 0 }], hold + 25))
  }
  agendaOrigins.set(layer, { x: hx, y: hy, delay: 165 + hold / duration(1) })
  for (const move of moves) move.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    layer.remove()
    for (const move of moves) if (move.playState === 'running') move.cancel()
  }, dest.row || dest.track)
}
