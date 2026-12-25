import type { AccessDeparture } from './accessPull.ts'
import { motionCard, motionText } from './motionText.ts'
import { type Artwork } from '../cards/artwork.ts'
import type { BoardEvent, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { awardMessage, departingHQ, type Award } from './agendaFeedback.ts'
import { drawAccent } from './playAccent.ts'
import { orbitalTag, kineticTiming } from './kineticStrike.ts'
import { arcTally } from './counterCircuit.ts'
import { boardFlash, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import { clearFlight, finishDeparture, groupFlights, trackFlight } from './motionLifecycle.ts'
import { departingArt, handClip } from './handPickup.ts'
import { departureBox } from './pileAnchor.ts'
import { appendFanFlight, inHostFan } from './fanOrigins.ts'
import { cardLocations } from './choiceLabels.ts'
import { previousHandSlot, takeHandSlot } from './handOrigins.ts'
import './agendaArc.css'

// Reveal a fixed rim down both sides and light the live action. Keeping
// these layers on the copy lets it move or scroll without measuring it.
export function animateScoreReady(table: Element, uids: string[]) {
  if (table.hasAttribute('data-seek')) return
  const color = '#ffcf76'
  const rims: Element[] = []
  const moves: Animation[] = []
  for (const uid of uids) {
    const card = table.querySelector('.arena .roots .face[data-uid="' + CSS.escape(uid) + '"]')
    if (!card) continue
    const mask = document.createElement('span')
    mask.className = 'boardFlash scoreOutline'
    mask.dataset.motionLayer = ''
    mask.setAttribute('aria-hidden', 'true')
    mask.style.setProperty('--flash-color', color)
    const rim = document.createElement('mark')
    rim.className = 'boardFlash'
    rim.dataset.light = 'rim'
    mask.append(rim)
    card.append(mask)
    rims.push(mask)
    // Move a clipping window over the stationary glow. The mask is
    // 40px taller than the rim. Opposite translations avoid repainting
    // the shadow on every frame of an animated clip-path.
    const timing = { delay: duration(145), duration: duration(710) }
    moves.push(mask.animate([
      { transform: 'translateY(calc(-100% + 24px))', opacity: 0 },
      { transform: 'translateY(calc(-100% + 24px))', opacity: 1, offset: .15 },
      { transform: 'none', opacity: 1, offset: .49 },
      { transform: 'none', opacity: 1, offset: .67 },
      { transform: 'none', opacity: 0 },
    ], timing), rim.animate([
      { transform: 'translateY(calc(100% + 16px)) scaleX(.02)' },
      { transform: 'translateY(calc(100% + 16px)) scaleX(1)', offset: .15 },
      { transform: 'none', offset: .49 },
      { transform: 'none' },
    ], timing))
    const chip = card.querySelector(':scope > .cardChip.activation')
    if (chip) moves.push(boardFlash(chip, { color, style: 'ring', ms: 435, delay: 385, peak: .28 }))
  }
  if (moves.length) return trackFlight(moves, () => rims.forEach(rim => rim.remove()), undefined)
}

// The face starts edge-on. Effects leaving it use its revealed position.
export const agendaOrigins = new WeakMap<Element, { x: number; y: number; delay: number }>()

// The score tray is optional and may omit this particular copy. The score
// button opens the whole pile. A match result has its own visible target.
function destination(table: Element, award: Award) {
  const result = table.querySelector('.matchStats')
  const seat = table.querySelector('.pilot.' + award.side)
  const track = result
    ? result.querySelector('.statScore [data-side="' + award.side + '"]')
    : seat?.querySelector('.track')
  const row = result
    ? result.querySelector('.decisive[data-card="' + CSS.escape(award.id) + '"]')
    : seat?.querySelector('.scoreTray [data-uid="' + CSS.escape(award.uid ?? '') + '"]')
  const thumb = visibleBox(row?.querySelector('img'))
  const box = thumb ?? visibleBox(track)
  if (box && track) return { box, track, row: thumb && row, result }
}

type Play = Extract<BoardEvent, { kind: 'play' }>

// Read the filled pips so negative totals and changes to the victory
// threshold can't light points outside the visible part of the track.
function pointLights(track: Element, before: number, delay = 0) {
  const pips = [...track.querySelectorAll(':scope > span > i')]
  const changed = pips.filter((pip, i) => pip.classList.contains('point') !== (i < before))
  const loss = changed.length > 0 && !changed[0].classList.contains('point')
  if (loss) changed.reverse()
  return changed.map((pip, i) => pip.animate([
    { opacity: .55 }, { opacity: 1, background: loss ? '#ff947d' : '#fffade', scale: '1 1.6', offset: .25 }, {},
  ], { duration: duration(165), delay: duration(delay + Math.min(i, 4) * 34), easing: 'ease-out' }))
}

// Forfeits, delayed points and a score behind a damage receipt all
// change the same track, without a flying card to time the lights to.
export function animatePointChange(table: Element, side: View['side'], before: View['corp'], after: View['corp']) {
  if (document.documentElement.classList.contains('still')) return
  const track = table.querySelector('.pilot.' + side + ' .track')
  if (!track) return
  const moves = visibleBox(track) ? pointLights(track, before.points) : []
  for (const face of after.scored) {
    const prior = before.scored.find(f => f.uid === face.uid)
    if (!prior || prior.points === face.points) continue
    const selector = ' [data-uid="' + CSS.escape(face.uid) + '"] .token[data-stat=points]'
    const badge = document.querySelector('dialog[open] [data-score-pile]' + selector) ??
      table.querySelector('.scoreTray' + selector)
    if (badge) moves.push(boardFlash(badge, { color: '#ffe8b4', style: 'ring', ms: 485, peak: .24 }))
  }
  if (moves.length) return clearFlight([], moves, track)
}

// Stagger arrivals within one beat. Only the last arrival on each track
// lights the change in the total. All entries stay in the match log.
export function animateAgendas(awards: Award[], previous: View, events: BoardEvent[], positions: Map<string, DOMRect>,
  cardArt: Artwork, advance?: string, lock = false, departure?: AccessDeparture) {
  const table = document.querySelector('.table')
  if (!table || document.documentElement.classList.contains('still')) return
  // An ongoing Archives decision already shows the departure and points.
  // Don't fly a second card or repaint its trail underneath the backdrop.
  const latest = awards.at(-1)
  if (latest?.kind === 'steal') {
    const receipt = table.querySelector<HTMLElement>('dialog[open] .archivesAward')
    if (receipt?.dataset.agenda === (latest.uid ?? latest.id)) return
  }
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const limit = table.querySelector('dialog[open], .matchStats') ? 1 : mat.width < 366 ? 2 : 3
  const group = awards.slice(-limit)
  const stops = group.map((award, index) => {
    const play = award.uid && events.find((e): e is Play => e.kind === 'play' && e.uid === award.uid)
    const last = index === group.findLastIndex(a => a.side === award.side)
    return animateAgenda(table, mat, award, previous, positions, cardArt, {
      departure: departure?.event === award ? departure : undefined,
      lock: lock && award.kind === 'score' && award.id === 'orbital_superiority',
      index, count: group.length, last, play: play || undefined, advance: award === latest ? advance : undefined,
    })
  })
  return groupFlights(stops)
}

function animateAgenda(table: Element, mat: DOMRect, award: Award, previous: View, positions: Map<string, DOMRect>,
  cardArt: Artwork, { index, count, last, play, advance, lock, departure }: {
    departure?: AccessDeparture
    lock: boolean; index: number; count: number; last: boolean; play?: Play; advance?: string
  }) {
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
  const rig = previous.rig.find(f => f.uid === award.uid)
  const fan = award.uid && inHostFan(positions.get(award.uid)) ? positions.get(award.uid) : undefined
  const installed = rig ?? site?.root.find(f => f.uid === award.uid) ??
    (fan && cardLocations(previous).get(award.uid!)?.face)
  const server = site && table.querySelector('[data-site="' + CSS.escape(site.id) + '"]')
  const prior = installed && positions.get(installed.uid)
  // A rendered agenda can fly directly from HQ. A collapsed or scrolled
  // hand has no visible origin and retains the central server animation.
  const stolen = installed ? undefined : departingHQ(award, previous.corp.hand, previous.focus)
  const pickup = departure?.slot ?? (stolen ? previousHandSlot(positions, stolen.uid)
    : play?.zone === 'hand' ? takeHandSlot(positions, play.side, play.uid) : undefined)
  const hand = pickup?.back ? undefined : pickup
  const playBox = play && departureBox(table, previous.side, play, positions, mat)
  const origin = fan ?? hand?.box ?? pickup?.box ?? playBox ?? (prior && visibleBox(table.querySelector('.arena'), prior)) ??
    visibleBox(server?.querySelector('.roots')) ?? visibleBox(server?.querySelector('.sitename'))
  const start = origin ?? mat

  const layer = document.createElement('div')
  layer.className = 'agendaArc ' + award.side
  layer.dataset.side = award.side
  layer.dataset.agenda = award.uid ?? award.id
  const accent = lock && !dest.result && count === 1 ? orbitalTag() : undefined
  if (!dest.result) {
    const cell = Math.floor((mat.width - 12) / count) - 14
    const preferred = count > 1 ? 146 : Math.max(116, Math.min(172, innerHeight * .19))
    // On a short landscape mat, leave room for the title by cropping the
    // art vertically. Shrinking a portrait card would break names mid-word.
    const compact = !accent && mat.height < 205
    const width = Math.min(accent ? mat.width / (accent.width + .14) : cell, compact ? 142 : Math.min(mat.height * .56, preferred))
    layer.style.setProperty('--size', Math.max(78, width) + 'px')
    if (compact) {
      layer.classList.add('arcCompact')
      layer.style.setProperty('--height', Math.max(74, mat.height * .76) + 'px')
    }
  }
  layer.setAttribute('aria-hidden', 'true')
  const svg = document.createElementNS(svgNS, 'svg')
  const owner = cards[award.id].side
  const played = play?.zone === 'hand' && previous.side === owner ? previous[owner].hand :
    play?.zone === 'discard' ? previous[owner].discard : undefined
  const back = hand ? undefined : pickup ? document.createElement('div') :
    previousFace(owner, installed ?? played?.find(f => f.uid === award.uid), cardArt)
  back?.classList.add('arcBack')
  // Rotate the flight around the tilted sleeve. Its artwork already
  // faces the other seat and must keep that orientation through the lift.
  if (pickup?.back && back) back.append(departingArt(pickup))
  const front = document.createElement('div')
  front.className = 'arcCard'
  if (accent) front.dataset.orbital = ''
  front.style.backgroundImage = 'url(' + cardArt(cards[award.id].art) + ')'
  const label = document.createElement('div')
  const verb = document.createElement('span')
  verb.textContent = motionText(awardMessage(award))
  label.append(verb, motionCard(cards[award.id]))
  const foil = document.createElement('i')
  front.append(foil, label)
  layer.append(svg)
  if (back) layer.append(back)
  layer.append(front)
  if (fan) appendFanFlight(layer)
  else table.append(layer)

  const moves: Animation[] = []
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0, easing = 'ease-out') {
    const move = el.animate(frames, {
      duration: duration(ms), delay: duration(delay), easing, fill: 'backwards',
    })
    moves.push(move)
    return move
  }
  const { width, height } = front.getBoundingClientRect()
  if ((pickup || hand || fan) && layer.classList.contains('arcCompact')) {
    // Start with a full printing even when the score caption has to
    // crop the art to fit a short mat.
    const full = width / .715 + 'px'
    if (back) back.style.height = full
    else fx(front, [{ height: full }, { height: height + 'px' }], 180)
  }
  const x = midX(start), y = midY(start)
  const tx = midX(dest.box), ty = midY(dest.box)
  const clamp = (x: number, margin: number, bound: number) => Math.max(margin, Math.min(x, bound - margin))
  const toward = x + Math.sign(tx - x) * Math.min(70, Math.abs(tx - x) / 4)
  let hx = mat.left + clamp(toward - mat.left, width * (accent ? 1.06 : .58), mat.width)
  let hy = mat.top + clamp(y + 8 - mat.top, height * .55, mat.height)
  if (count > 1) {
    hx = midX(mat) + (index - (count - 1) / 2) * (width + 14)
    hy = midY(mat)
  }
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
  const source = pickup ?? fan
  const size = source ? source.width / width : origin ? Math.min(1, Math.max(.48, origin.width / width)) : .68
  // Match the fan's parallel projection when a steal catches either printing mid-turn.
  const perspective = pickup?.turn === undefined ? 'perspective(640px)' : ''
  const turn = (x: number, y: number, size: number, roll: number, angle = 0) =>
    `translate(${x}px,${y}px) translate(-50%,-50%) ${perspective} scale(${size}) rotate(${roll}deg) rotateY(${angle}deg)`
  const halfway = (angle: number) => turn((x + hx) / 2, (y + hy) / 2, .95, -4, angle)
  if (pickup) fx(layer, [{ clipPath: handClip(pickup) }, { clipPath: 'inset(0px)' }], 108)
  if (back) fx(back, [
    { opacity: 1, transform: turn(x, y, size, pickup?.angle ?? 0, -(pickup?.turn ?? 0)) }, { opacity: 1, transform: halfway(-90) },
  ], 70, 0, 'ease-in')

  // A short hold at the top of the flip, then one curved flight.
  // Sample the same quadratic as the light trail. No per-frame JS.
  const bend = ty > hy ? -24 : 40
  const shrink = dest.row ? dest.box.width / width : .21
  const flip = hand ? 0 : 70
  const pause = accent ? kineticTiming.tag : 0
  const durationMs = 506 - flip + pause
  const flight = Array.from({ length: 17 }, (_, i) => {
    const t = i / 16, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
    return {
      offset: 1 - (1 - t) * 218 / durationMs,
      opacity: Math.min(1, (1 - t) * 5),
      transform: turn(hx + (tx - hx) * u, hy + (ty - hy) * u + bend * bow,
        1 + (shrink - 1) * u + .08 * bow, -2 * (1 - u) + Math.sign(bend) * 11 * bow),
    }
  })
  if (hand) {
    const scale = hand.width / width
    const inset = Math.max(0, height * scale - hand.strip)
    // Uncover the rest of the same face and introduce the score label
    // as it leaves the hand. Reach the shared arc at the same instant.
    fx(front, [
      { opacity: 1, transform: turn(x, y + inset / 2, scale, hand.angle, hand.turn),
        clipPath: `inset(0 0 ${inset / scale}px)`, easing: 'cubic-bezier(.2,.65,.27,1)' },
      { opacity: 1, transform: turn(hx, hy, 1.03, -4), clipPath: 'inset(-36px)', offset: .36, easing: 'ease-out' },
      ...flight,
    ], durationMs, 0, 'linear')
    fx(label, [{ opacity: 0, translate: '0 20%' }, { opacity: 1, translate: '0 0' }], 105, 75)
  } else fx(front, [
    { opacity: 1, transform: halfway(90), easing: 'cubic-bezier(.2,.65,.27,1)' },
    { opacity: 1, transform: turn(hx, hy, 1.03, -4, -9), offset: .25 * (durationMs - pause) / durationMs, easing: 'ease-out' },
    ...(accent ? [{ opacity: 1, transform: turn(hx, hy, 1, 0), offset: 205 / durationMs }] : []),
    ...flight,
  ], durationMs, flip, 'linear')
  if (accent) drawAccent(accent, front, (el, frames) => fx(el, frames, pause, 255, 'linear'))
  else fx(foil, [
    { opacity: 0, translate: '-95%' }, { opacity: .9, offset: .38 }, { opacity: 0, translate: '95%' },
  ], 190, 90, 'linear')
  trace(svg, moves, `M${hx} ${hy} Q${(hx + tx) / 2} ${(hy + ty) / 2 + bend * 2} ${tx} ${ty}`, 272 + pause, 298)
  trace(svg, moves, `M${tx} ${ty}m-4 -6l-8 -12 m17 11l8 -14 M${tx} ${ty}m-4 6l-7 13 m15 -12l9 14`, 470 + pause, 155)

  const hue = getComputedStyle(layer).getPropertyValue('--c').trim()
  if (last) {
    moves.push(...pointLights(dest.track, previous[award.side].points, 480 + pause))
    moves.push(boardFlash(dest.track, { color: hue, ms: 310, delay: 480 + pause, peak: .23, easing: 'ease-out' }))
  }
  if (dest.row) fx(dest.row, [
    { opacity: dest.result ? 1 : .55 }, { opacity: 1, borderColor: hue, offset: .24 }, {},
  ], 300, 450 + pause)
  const total = installed?.counters?.advancement
  // Briefly finish the counter at its old slot. Controls are already live.
  const tally = advance && total && prior && origin === prior ? arcTally(advance, total) : undefined
  const hold = Math.max(duration(index * 58), tally ? Math.min(164, duration(108)) : 0)
  if (hold) for (const move of moves) {
    const effect = move.effect!
    effect.updateTiming({ delay: (effect.getTiming().delay ?? 0) + hold })
  }
  if (tally) {
    Object.assign(tally.style, { left: x + 'px', top: y + 'px',
      width: size * width + 'px', height: size * height + 'px' })
    layer.append(tally)
    moves.unshift(tally.animate([{ opacity: 1 }, { opacity: 1, offset: .78 }, { opacity: 0 }], hold + 25))
  }
  agendaOrigins.set(layer, { x: hx, y: hy, delay: 165 + hold / duration(1) })
  return finishDeparture(layer, moves, dest.row || dest.track)
}
