import { motionCard } from './motionText.ts'
import { type Artwork } from '../cards/artwork.ts'
import type { BoardEvent, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { cardFlight } from './cardFlight.ts'
import { midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { afterBoardScroll, trackFlight } from './motionLifecycle.ts'
import { departureBox, smallCard } from './pileAnchor.ts'
import { landCards } from './playLanding.ts'
import { isAward } from './agendaFeedback.ts'
import { relayArrival, relayBox } from './runUplink.ts'
import { dockLockdown } from './lockdownMotion.ts'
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
  const mat = tile.parentElement!.querySelector('.arena')!.getBoundingClientRect()
  tile.dataset.compact = ''
  tile.style.left = midX(mat) + 'px'
  tile.style.maxWidth = mat.width + 'px'
  tile.style.top = mat.top + tile.offsetHeight / 2 + 3 + 'px'
}

// Keep the caption as a source for the run and advancement trails.
// Never cover their targets with an enlarged card.
function fitFlash(flash: HTMLElement) {
  if (flash.hasAttribute('data-compact') || flash.hasAttribute('data-relay')) return
  const table = flash.parentElement!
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

function reveal(table: Element, before: View, play: Play, from: DOMRect | undefined, compact: boolean, cardArt: Artwork) {
  const { layer: tile, moves, fx } = cardFlight('flash', { fill: 'backwards' })
  if (play.uid) tile.dataset.playUid = play.uid
  const card = document.createElement('div')
  card.className = 'playFace ' + play.side
  const image = document.createElement('img')
  image.src = cardArt(cards[play.id].art)
  const title = document.createElement('strong')
  title.textContent = motionCard(cards[play.id])
  card.append(image)
  tile.append(card, title)
  table.append(tile)
  // A run event lands in the ribbon and leaves its effect readable.
  // Rise from the Runner side so the live server controls stay clear.
  const relay = !compact && relayBox(table, play.uid)
  if (relay) {
    tile.dataset.relay = ''
    tile.style.left = midX(relay) + 'px'
    tile.style.top = midY(relay) + 'px'
    title.hidden = true
  } else if (compact) compactPlay(tile)
  else {
    // The mat can occupy only one corner of a landscape phone. Keep
    // the held card and caption clear of the next decision and seats.
    const mat = table.querySelector('.arena')!.getBoundingClientRect()
    tile.style.left = midX(mat) + 'px'
    tile.style.top = midY(mat) + 'px'
    tile.style.maxWidth = mat.width * .96 + 'px'
    const space = mat.height * .96 - title.offsetHeight
    if (space < 72) compactPlay(tile)
    else {
      card.style.maxHeight = space + 'px'
      fitFlash(tile)
    }
  }

  // From a concealed pile, turn the back over as it rises.
  // A public card from Archives stays faceup.
  const opponent = before.side !== play.side
  const archived = play.zone === 'discard' && play.uid && before[play.side].discard.find(f => f.uid === play.uid)
  const shown = play.zone === 'hand' && before[play.side].hand.some(f => f.uid === play.uid && f.id === play.id)
  const hidden = opponent && ((play.zone === 'hand' && !shown) || play.zone === 'deck' || (archived && !archived.id))
  const dx = from ? midX(from) - tile.offsetLeft : 0
  const dy = from ? midY(from) - tile.offsetTop : 38
  const scale = hidden ? .22 : .8
  const holdTime = relay ? relayArrival + 80 : 830
  const docked = !relay && play.side === 'corp' && dockLockdown(tile, card, title, moves, holdTime)
  const hold = tile.animate(relay ? [
    { opacity: .5, transform: `translate(${dx}px,${dy}px) scale(${scale}) rotate(${hidden ? 11 : -5}deg)`, easing: 'ease-out' },
    { opacity: 1, transform: `translateY(${opponent ? '-' : ''}38%) scale(1)`, offset: .55, easing: 'ease-in-out' },
    { opacity: 0, transform: `scale(${relay.width / card.offsetWidth})` },
  ] : [
    { opacity: 0, transform: `translate(${dx}px,${dy}px) scale(${scale}) rotate(${hidden ? 11 : -5}deg)`, easing: 'ease' },
    { opacity: 1, transform: 'scale(1.035)', offset: .286, easing: 'ease' },
    { transform: 'none', offset: .4 }, {},
  ], duration(holdTime))
  moves.push(hold)
  if (hidden && !tile.hasAttribute('data-compact')) {
    const back = previousFace(play.side)
    card.prepend(back)
    const flip = relay ? .65 : 1
    fx(back, [{ opacity: 1 }, { transform: 'perspective(620px) rotateY(-90deg)', opacity: 1 }],
      97 * flip, 68 * flip, 'ease-in')
    fx(image, [{ transform: 'perspective(620px) rotateY(90deg)', opacity: 0 }, { opacity: 1, offset: .02 }, {}],
      121 * flip, 165 * flip, 'ease-out')
    fx(title, [{ opacity: 0 }, { opacity: 1 }], 105, 165)
  }
  if (!relay && !docked) moves.push(tile.animate([{}, { opacity: 0, transform: 'translateY(-12px) scale(.93)' }],
    { delay: duration(holdTime), duration: duration(250), easing: 'ease', fill: 'forwards' }))
  const stop = trackFlight(moves, () => tile.remove(), [table], relay ? hold : undefined)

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
    stop() {
      stop()
      landing?.()
    },
    // Consecutive opponent plays can arrive faster than the reveal.
    // Let the outgoing card land underneath the incoming one, but only
    // once the face is visible and the engine has confirmed its destination.
    handoff() {
      if ((hold.effect!.getComputedTiming().progress ?? 1) >= .4) finish(true)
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
  private stops: (() => void)[] = []
  private relay?: { uid: string; box: DOMRect }

  clear() {
    this.face?.stop()
    this.face = undefined
    this.relay = undefined
    for (const stop of this.stops.splice(0)) stop()
  }

  fit() {
    if (this.face?.tile.isConnected) fitFlash(this.face.tile)
  }

  // The latest play owns the spotlight. Never infer cleanup from a
  // title or count: another copy or another pile can change mid-effect.
  update(before: View, after: View, events: BoardEvent[], positions: Map<string, DOMRect>, busy: boolean, cardArt: Artwork, hand?: DOMRect) {
    const table = document.querySelector<HTMLElement>('.table')!
    const beforeRelay = this.relay
    const play = events.findLast(e => e.kind === 'play')
    const resolutions = events.filter(e => e.kind === 'resolve')
    const removed = events.filter(e => e.kind === 'remove' || e.kind === 'trash' || e.kind === 'forfeit')
      .filter(e => e.kind === 'trash' ? e.removed : e.uid !== undefined)
    const outgoing = play && !busy && play.uid !== this.face?.play.uid ? this.face?.handoff() : undefined
    if (play || busy || before.turn !== after.turn || before.active !== after.active ||
        events.some(e => e.kind === 'run' && (e.start || e.outcome)) ||
        (after.run?.phase === 'encounter-ice' && before.run?.phase !== 'encounter-ice')) this.clear()
    else if (resolutions.length || removed.length) {
      for (const stop of this.stops.splice(0)) stop()
    }
    const uid = after.runSource?.uid
    const box = uid && relayBox(table, uid)
    this.relay = box ? { uid, box } : undefined
    if (outgoing) this.stops.push(outgoing)
    if (!play && !resolutions.length && !removed.length) return
    const arena = table.querySelector('.arena')!.getBoundingClientRect()
    // Damage and score reveals already identify the card. Its caller
    // can still be heading to Archives, e.g. Sudden Commandment → Myōshu.
    const delay = events.some(e => e.kind === 'damage') ? 430 : events.some(isAward) ? 365 : 0
    if (play && !delay) {
      const from = hand ?? departureBox(table, before.side, play, positions, arena) ?? identityBox(table, play.side)
      this.face = reveal(table, before, play, from, busy || !!removed.length, cardArt)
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
        // After a choice or an interruption the spotlight may be gone.
        const anchor = relay ? beforeRelay.box : identityBox(table, side)
        const box = anchor && smallCard(anchor)
        const origins = group.map(face => {
          const dock = before[side].other.some(f => f.uid === face.uid && f.otherZone === 'resolving') && positions.get(face.uid)
          return { box: dock ? smallCard(dock) : box, face }
        })
        // Removing the dock can scroll Archives on a short mat. Measure
        // the landing after that scroll, keeping the old dock as origin.
        const land = () => landCards(table, side, destination, origins, cardArt, { delay })
        const stop = origins.some(o => o.box !== box) ? afterBoardScroll(table, land) : land()
        if (stop) this.stops.push(stop)
      }
      const batch = removed.filter(e => e.side === side)
      if (!batch.length) continue
      const origins = batch.map(e => ({
        box: departureBox(table, before.side, e.kind === 'forfeit' ? { ...e, zone: 'score' } : e, positions, arena),
        face: { id: e.id, uid: e.uid ?? '' },
      }))
      this.stops.push(landCards(table, side, 'removed', origins, cardArt))
    }
  }
}
