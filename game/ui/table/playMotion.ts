import { motionCard } from './motionText.ts'
import { type Artwork } from '../cards/artwork.ts'
import type { BoardEvent, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { cards } from '../../catalog.ts'
import { isAnimatedCard, type CardAnimations } from '../../cardAnimations.ts'
import { duration } from '../animationSpeed.ts'
import { cardFlight, cardReveal, type CardFlight } from './cardFlight.ts'
import { midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { afterBoardScroll, appendEffect, clearFlight, groupFlights, trackFlight } from './motionLifecycle.ts'
import { departureBox } from './pileAnchor.ts'
import { smallCard } from './cardPose.ts'
import { takeHandSlot, type HandSlot } from './handOrigins.ts'
import { departingArt, liftCarry, liftHand } from './handPickup.ts'
import { landCards, pulseDiscard } from './playLanding.ts'
import type { PublicPileBatch } from './publicPileBatches.ts'
import { isAward } from './agendaFeedback.ts'
import { relayArrival, relayBox } from './runUplink.ts'
import { dockActivePlay } from './activePlayMotion.ts'
import { drawAccent, type PlayAccent } from './playAccent.ts'
import { playDesign } from './playDesigns.ts'
import { diveTiming } from './undertow.ts'
import { spotlight } from './receiptAccent.ts'
import { polarSky } from './polarNight.ts'
import { blastRadius, flyby } from './blastRadius.ts'
import './playMotion.css'

type Play = Extract<BoardEvent, { kind: 'play' }>
type Resolution = Extract<BoardEvent, { kind: 'resolve' }>

function identityBox(table: Element, side: Side) {
  const seat = table.querySelector('.pilot.' + side)!
  return visibleBox(seat.querySelector('.avatar')) ?? visibleBox(seat.querySelector('.ident h3, .introSeat'))
}

// A compact play and its effect can appear together. On a phone the
// viewport's top edge belongs to the player panels or the next decision.
function compactPlay(tile: HTMLElement) {
  const mat = tile.closest('.table')!.querySelector('.arena')!.getBoundingClientRect()
  tile.dataset.compact = ''
  tile.style.left = midX(mat) + 'px'
  tile.style.maxWidth = mat.width + 'px'
  tile.style.top = mat.top + tile.offsetHeight / 2 + 3 + 'px'
}

// Keep the effect beneath the receipt and cut cards, clear of controls.
const sky = { polarNight: polarSky, responseHit: blastRadius, responseFlyby: flyby }
function backdrop(table: Element, mat: DOMRect, kind: keyof typeof sky) {
  const { layer, fx, moves } = cardFlight(kind)
  Object.assign(layer.style, {
    left: mat.left + 'px', top: mat.top + 'px', width: mat.width + 'px', height: mat.height + 'px',
  })
  drawAccent(sky[kind](), layer, (el, frames) => fx(el, frames, 1030))
  if (kind === 'polarNight')
    for (const svg of layer.querySelectorAll('svg')) svg.setAttribute('preserveAspectRatio', 'none')
  appendEffect(table, layer)
  return clearFlight(layer, moves, table)
}

// Keep the caption as a source for the run and advancement trails.
// Never cover their targets with an enlarged card.
function fitFlash(flash: HTMLElement) {
  if (flash.hasAttribute('data-compact') || flash.hasAttribute('data-relay')) return
  const table = flash.closest('.table')!
  if (table.querySelector('.runTracer, .traceBid')) {
    compactPlay(flash)
    return
  }
  for (const el of table.querySelectorAll('.counterCircuit, .face[data-preparing], .installBuild')) {
    const r = el.getBoundingClientRect()
    if (Math.abs(flash.offsetLeft - midX(r)) < (flash.offsetWidth + r.width) / 2 &&
        Math.abs(flash.offsetTop - midY(r)) < (flash.offsetHeight + r.height) / 2) {
      compactPlay(flash)
      return
    }
  }
}

function turnOver(batch: CardFlight, image: HTMLElement, back: HTMLElement, rate = 1) {
  const { turn, edge, face } = cardReveal
  image.before(back)
  batch.fx(back, [{ rotate: 'y 0deg', opacity: 1 }, { rotate: 'y -90deg', opacity: 1 }],
    (edge - turn) * rate, turn * rate, 'ease-in')
  batch.fx(image, [{ rotate: 'y 90deg' }, { rotate: 'y 0deg' }], (face - edge) * rate, edge * rate, 'ease-out')
}

// An effect that needs the center of the mat gets only a caption. Carry
// the card into that caption, or into the source of a delayed landing.
function carry(table: Element, slot: HandSlot, end: DOMRect, play: Play, cardArt: Artwork, delay = 0) {
  const batch = cardFlight('playLift', { fill: 'backwards' })
  const card = document.createElement('div')
  card.className = 'playFace playCarry ' + play.side
  card.style.height = slot.strip + 'px'
  card.style.width = slot.width + 'px'
  const image = slot.back ? previousFace(play.side, { uid: '', id: play.id }, cardArt) : departingArt(slot)
  card.append(image)
  if (slot.back) turnOver(batch, image, departingArt(slot), .65)
  liftCarry(batch, slot).append(card)
  const pose = (box: DOMRect, angle: number, scale: number) =>
    `translate(${midX(box)}px,${midY(box)}px) translate(-50%,-50%) rotate(${angle}deg) scale(${scale})`
  batch.fx(card, [
    { opacity: 1, transform: pose(slot.box, slot.angle, 1), easing: 'ease-in-out' },
    { opacity: 1, offset: .84 },
    { opacity: delay ? 1 : 0, transform: pose(end, 0, delay ? end.width / slot.width : .16) },
  ], delay || 245)
  table.append(batch.layer)
  return trackFlight(batch.moves, () => batch.layer.remove(), [table], { input: 'finish' })
}

function reveal(table: Element, before: View, play: Play, from: DOMRect | undefined, compact: boolean,
  cardArt: Artwork, slot?: HandSlot, accent?: PlayAccent) {
  const flight = cardFlight('playLift', { fill: 'backwards' })
  const { layer, moves, fx } = flight
  const tile = document.createElement('div')
  tile.className = 'flash'
  tile.setAttribute('aria-hidden', 'true')
  if (play.uid) tile.dataset.playUid = play.uid
  const card = document.createElement('div')
  card.className = 'playFace ' + play.side
  const title = document.createElement('strong')
  title.textContent = motionCard(cards[play.id])
  tile.append(card, title)
  table.append(tile)
  // A run event lands in the ribbon and leaves its effect readable.
  // Rise from the Runner side so the live server controls stay clear.
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const opponent = before.side !== play.side
  let relay = !compact && relayBox(table, play.uid)
  let raisedX = 0
  let raisedY = opponent ? -38 : 38
  // Following HQ on a short mat can take the ribbon out of view.
  // Use the opposite edge for the inset card and the signal's origin.
  if (!compact && accent?.inset && play.uid && !relay &&
      table.querySelector('[data-run-source="' + CSS.escape(play.uid) + '"] .relayArt')) {
    tile.dataset.relay = ''
    const target = table.querySelector('.site.invasion')?.getBoundingClientRect()
    const margin = card.offsetWidth * accent.width / 2 + 4
    const x = target && midX(target) < midX(mat) ? mat.right - margin : mat.left + margin
    relay = new DOMRect(x - 18, midY(mat), 36, 0)
    raisedY = 0
  }
  if (relay) {
    tile.dataset.relay = ''
    tile.style.left = midX(relay) + 'px'
    tile.style.top = midY(relay) + 'px'
    title.hidden = true
    if (accent?.inset) {
      card.style.maxHeight = Math.min(mat.height, mat.width * 1.4 / accent.width) + 'px'
      const h = card.offsetHeight
      const reach = card.offsetWidth * accent.width / 2
      raisedX = Math.max(mat.left + reach, Math.min(mat.right - reach, midX(relay))) - midX(relay)
      const y = Math.max(mat.top + h / 2, Math.min(mat.bottom - h / 2, midY(relay) + h * raisedY / 100))
      raisedY = (y - midY(relay)) * 100 / h
    }
  } else if (compact) compactPlay(tile)
  else {
    // The mat can occupy only one corner of a landscape phone. Keep
    // the held card and caption clear of the next decision and seats.
    tile.style.left = midX(mat) + 'px'
    tile.style.top = midY(mat) + 'px'
    tile.style.maxWidth = mat.width * .96 + 'px'
    const space = mat.height * .96 - title.offsetHeight
    if (space < 72) compactPlay(tile)
    else {
      card.style.maxHeight = (accent?.inset ? Math.min(space, mat.width * 1.38 / accent.width) : space) + 'px'
      fitFlash(tile)
    }
  }

  // From a concealed pile, turn the back over as it rises.
  // A public card from Archives stays faceup.
  const archived = play.zone === 'discard' && play.uid && before[play.side].discard.find(f => f.uid === play.uid)
  const shown = play.zone === 'hand' && before[play.side].hand.some(f => f.uid === play.uid && f.id === play.id)
  const hidden = slot ? slot.back : opponent && ((play.zone === 'hand' && !shown) || play.zone === 'deck' || (archived && !archived.id))
  const lifted = tile.hasAttribute('data-compact') ? undefined : slot
  let pickup = slot && !lifted ? carry(table, slot, title.getBoundingClientRect(), play, cardArt) : undefined
  const image = tile.hasAttribute('data-compact') ? undefined
    : lifted && !lifted.back ? departingArt(lifted) : previousFace(play.side, { uid: '', id: play.id }, cardArt)
  if (image) card.append(image)
  // Rotate around the actual print, not the center of the print + caption.
  const box = card.getBoundingClientRect()
  if (lifted) tile.style.transformOrigin = 'center ' + (card.offsetTop + box.height / 2) + 'px'
  const dx = from ? midX(from) - (lifted ? midX(box) : tile.offsetLeft) : 0
  const dy = from ? midY(from) - (lifted ? midY(box) : tile.offsetTop) : 38
  const scale = lifted ? lifted.width / box.width : hidden ? .22 : .8
  const angle = lifted?.angle ?? (hidden ? 11 : -5)
  // A card lifted from a hand is already opaque. Keep its takeoff on
  // transform alone so the queued exit doesn't compete for the same
  // properties and force Chrome to sample the flight on the main thread.
  const takeoff = {
    ...(!lifted && { opacity: relay ? .5 : 0 }),
    transform: `translate(${dx}px,${dy}px) scale(${scale}) rotate(${angle}deg)`,
  }
  // An inset design stays clear of the server. Hold the face briefly
  // before it folds into the ribbon, then launch the usual run signal.
  const pause = relay && accent?.inset ? 420 : 0
  const rise = (relayArrival + 80) * .55
  const holdTime = relay ? relayArrival + 80 + pause : cardReveal.release
  if (pause) tile.dataset.relay = String(pause)
  const docked = !relay && (play.side === 'corp' || cards[play.id].subtypes.includes('current')) && dockActivePlay(tile, card, title, moves, holdTime)
  if (lifted) {
    liftHand(flight, lifted, 0).append(tile)
    table.append(layer)
  }
  const raised = { opacity: 1, transform: `translate(${raisedX}px,${raisedY}%) scale(1)` }
  const hold = tile.animate(relay ? [
    { ...takeoff, easing: 'ease-out' },
    ...(pause ? [{ ...raised, offset: rise / holdTime }] : []),
    { ...raised, offset: (rise + pause) / holdTime, easing: 'ease-in-out' },
    { opacity: 0, transform: `scale(${relay.width / card.offsetWidth})` },
  ] : [
    { ...takeoff, easing: 'ease' },
    { ...(!lifted && { opacity: 1 }), transform: `scale(${cardReveal.peakScale})`, offset: cardReveal.peak / holdTime, easing: 'ease' },
    { transform: 'none', offset: cardReveal.settle / holdTime }, {},
  ], duration(holdTime))
  moves.push(hold)
  if (hidden && image)
    turnOver(flight, image, lifted?.back ? departingArt(lifted) : previousFace(play.side), relay ? .65 : 1)
  if ((hidden || lifted) && !tile.hasAttribute('data-compact'))
    fx(title, [{ opacity: 0 }, { opacity: 1 }], 105, hidden ? cardReveal.edge : 100)
  if (image && accent && !docked) {
    if (pause) drawAccent(accent, card, (el, frames) => fx(el, frames, pause, rise))
    else if (!relay && box.width * accent.width <= mat.width) drawAccent(accent, card, fx)
  }
  if (!relay && !docked) moves.push(tile.animate([{}, { opacity: 0, translate: '-50% calc(-50% - 12px)', scale: '.93' }],
    { delay: duration(holdTime), duration: duration(250), easing: 'ease', fill: 'forwards' }))
  const stop = trackFlight(moves, () => {
    pickup?.()
    tile.remove()
    layer.remove()
  }, [table], { end: relay ? hold : undefined, input: 'finish' })

  let batch: Resolution[] | undefined
  let landing: (() => void) | undefined
  function finish(hurry = false) {
    if (!batch || !tile.isConnected) return
    if (!hurry && hold.playState !== 'finished') return
    const box = visibleBox(card) ?? smallCard(title.getBoundingClientRect())
    // The landing continues from the same rectangle as the enlarged
    // face. Leave the caption to fade on its own.
    card.style.visibility = 'hidden'
    landing = landCards(table, play.side, batch[0].destination, batch.map(face => ({ box, face })), cardArt, { hurry })
    batch = undefined
  }
  if (!relay) hold.onfinish = () => finish()
  return {
    tile, play,
    fit() {
      if (!tile.isConnected) return
      fitFlash(tile)
      // A simultaneous install or counter can reserve the center in a
      // later layout effect of this same frame. Hand off before takeoff.
      if (hold.pending && tile.hasAttribute('data-compact') && card.childElementCount) {
        for (const move of card.getAnimations({ subtree: true })) move.cancel()
        card.replaceChildren()
        if (lifted) pickup = carry(table, lifted, title.getBoundingClientRect(), play, cardArt)
      }
    },
    stop() {
      stop()
      landing?.()
    },
    // Consecutive opponent plays can arrive faster than the reveal.
    // Let the outgoing card land underneath the incoming one, but only
    // once the face is visible and the engine has confirmed its destination.
    handoff(replace: boolean) {
      if (replace && (hold.effect!.getComputedTiming().progress ?? 1) >= cardReveal.settle / cardReveal.release) finish(true)
      const outgoing = landing
      landing = undefined
      return outgoing
    },
    resolve(events: Resolution[]) {
      batch = events
      finish()
    },
  }
}

export class PlayMotion {
  private face?: ReturnType<typeof reveal>
  private stops = groupFlights()
  private relay?: { uid: string; box: DOMRect }

  clear() {
    this.face?.stop()
    this.face = undefined
    this.relay = undefined
    this.stops()
  }

  fit() {
    this.face?.fit()
  }

  // The latest play owns the spotlight. Never infer cleanup from a
  // title or count: another copy or another pile can change mid-effect.
  update(before: View, after: View, events: BoardEvent[], positions: Map<string, DOMRect>, busy: boolean,
    cardArt: Artwork, hand?: DOMRect, pool?: PublicPileBatch, choices?: Partial<Record<Side, CardAnimations>>) {
    const table = document.querySelector<HTMLElement>('.table')!
    const beforeRelay = this.relay
    const play = events.findLast(e => e.kind === 'play')
    const resolutions = events.filter(e => e.kind === 'resolve')
    const removed = events.filter(e => e.kind === 'remove' || e.kind === 'trash' || e.kind === 'forfeit')
      .filter(e => e.kind === 'trash' ? e.removed : e.uid !== undefined)
    const replace = play || busy || before.turn !== after.turn || before.active !== after.active ||
        events.some(e => e.kind === 'run' && (e.start || e.outcome)) ||
        (after.run?.phase === 'encounter-ice' && before.run?.phase !== 'encounter-ice')
    if (replace && this.face) {
      this.stops.add(this.face.handoff(!!play && !busy && play.uid !== this.face.play.uid))
      this.face.stop()
      this.face = undefined
    }
    if (replace || resolutions.length || removed.length) this.stops.advance()
    const uid = after.runSource?.uid
    const box = uid && relayBox(table, uid)
    this.relay = box ? { uid, box } : undefined
    // The Runner can answer Measured Response in a later decision. Only
    // a fresh, attributed hit warrants a blast, even without a new play.
    const hit = choices?.corp?.measured_response === 'Blast radius' &&
      events.some(e => e.kind === 'damage' && e.source === 'measured_response' && e.amount > 0 && !e.lethal)
    if (!play && !resolutions.length && !removed.length && !hit) return
    const arena = table.querySelector('.arena')!.getBoundingClientRect()
    // Damage and score reveals already identify the card. Its caller
    // can still be heading to Archives, e.g. Sudden Commandment → Myōshu.
    const delay = events.some(e => e.kind === 'damage') ? 430 : events.some(isAward) ? 365 : 0
    const scored = play?.uid && events.some(e => isAward(e) && e.uid === play.uid)
    const source = play?.zone === 'hand' && !scored ? takeHandSlot(positions, play.side, play.uid) : undefined
    const slot = source && hand ? { ...source, box: hand, width: hand.width, strip: hand.height, angle: 0, clip: 'inset(0px)' } : source
    const accent = play && isAnimatedCard(play.id) ? playDesign(play.id, choices?.[play.side]?.[play.id]) : undefined
    if (play && !delay) {
      // A matching public group already names this play. Carry to its
      // header instead of mounting a second caption over the mat.
      const header = busy && table.querySelector('.publicPool:not([data-play]) :is(.poolSource, .poolName)')
      if (play.id === 'deep_dive' && accent) {
        this.stops.add(spotlight(table, cardArt, play.id, accent, diveTiming.play, 'undertow'))
      } else if (header) {
        if (slot) this.stops.add(carry(table, slot, header.getBoundingClientRect(), play, cardArt))
      } else {
        const from = slot?.box ?? hand ?? departureBox(table, before.side, play, positions, arena) ?? identityBox(table, play.side)
        const warning = play.id === 'measured_response' && accent
        this.face = reveal(table, before, play, from, busy || !!removed.length, cardArt, slot, warning ? flyby() : accent)
        if (warning && this.face.tile.hasAttribute('data-compact'))
          this.stops.add(backdrop(table, arena, 'responseFlyby'))
      }
    }
    for (const side of sides) {
      // A nested operation can finish together with every card that
      // played it. Let cards going to the same pile land as one stack.
      for (const destination of ['discard', 'removed'] as const) {
        const group = resolutions.filter(e => e.side === side && e.destination === destination)
        if (!group.length) continue
        const face = this.face
        const relay = beforeRelay && group.some(e => e.uid === beforeRelay.uid)
        if (!relay && face?.tile.isConnected && face.play.side === side && group.some(e => e.uid === face.play.uid)) {
          face.resolve(group)
          continue
        }
        // The visible grid already names this play and its pile. Pulse
        // the destination without a second card, trail and pile caption
        // competing with the install. A dismissed grid or nested plays
        // still get the full landing.
        if (destination === 'discard' && pool?.destination === 'discard' && pool.side === side &&
            group.length === 1 && group[0].uid === pool.source?.uid && table.querySelector('.publicPool .poolName')) {
          this.stops.add(pulseDiscard(table, side))
          continue
        }
        // After a choice or an interruption the spotlight may be gone.
        const anchor = relay ? beforeRelay.box : identityBox(table, side)
        const box = anchor && smallCard(anchor)
        if (delay && play && slot && box && group.some(f => f.uid === play.uid))
          this.stops.add(carry(table, slot, box, play, cardArt, delay))
        const origins = group.map(face => {
          const dock = before[side].other.some(f => f.uid === face.uid && f.otherZone === 'resolving') && positions.get(face.uid)
          return { box: dock ? smallCard(dock) : box, face }
        })
        // Removing the dock can scroll Archives on a short mat. Measure
        // the landing after that scroll, keeping the old dock as origin.
        const land = () => landCards(table, side, destination, origins, cardArt, { delay })
        const stop = origins.some(o => o.box !== box) ? afterBoardScroll(table, land) : land()
        if (stop) this.stops.add(stop)
      }
      const batch = removed.filter(e => e.side === side)
      if (!batch.length) continue
      const origins = batch.map(e => ({
        box: departureBox(table, before.side, e.kind === 'forfeit' ? { ...e, zone: 'score' } : e, positions, arena),
        face: { id: e.id, uid: e.uid ?? '' },
      }))
      this.stops.add(landCards(table, side, 'removed', origins, cardArt))
    }
    // Landings read the source and pile geometry. Mount the damage
    // backdrop after those reads so it doesn't force another layout.
    if (accent && play?.id === 'end_of_the_line' && events.some(e => e.kind === 'damage' && e.source === play.id && !e.lethal))
      this.stops.add(backdrop(table, arena, 'polarNight'))
    if (hit) this.stops.add(backdrop(table, arena, 'responseHit'))
  }
}
