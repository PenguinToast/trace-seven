import { type Artwork } from '../cards/artwork.ts'
import type { BoardEvent, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { clearOnInteraction, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { departureBox, smallCard } from './pileAnchor.ts'
import { landCards } from './playLanding.ts'
import { relayArrival, relayBox } from './runUplink.ts'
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

function reveal(table: Element, viewer: Side, play: Play, from: DOMRect | undefined, compact: boolean, cardArt: Artwork) {
  const tile = document.createElement('div')
  tile.className = 'flash'
  tile.dataset.playId = play.id
  if (play.uid) tile.dataset.playUid = play.uid
  tile.setAttribute('aria-hidden', 'true')
  const card = document.createElement('div')
  card.className = 'playFace ' + play.side
  const image = document.createElement('img')
  image.src = cardArt(cards[play.id].art)
  const title = document.createElement('strong')
  title.textContent = cards[play.id].title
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
  else fitFlash(tile)

  const moves: Animation[] = []
  // From a concealed pile, turn the back over as it rises.
  // A public card from Archives stays faceup.
  const opponent = viewer !== play.side
  const hidden = opponent && (play.zone === 'hand' || play.zone === 'deck')
  const dx = from ? midX(from) - tile.offsetLeft : 0
  const dy = from ? midY(from) - tile.offsetTop : 38
  const scale = hidden ? .22 : .8
  const holdTime = relay ? relayArrival + 80 : 830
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
    moves.push(
      back.animate([{ opacity: 1 }, { transform: 'perspective(620px) rotateY(-90deg)', opacity: 1 }],
        { delay: duration(68 * flip), duration: duration(97 * flip), fill: 'backwards', easing: 'ease-in' }),
      image.animate([{ transform: 'perspective(620px) rotateY(90deg)', opacity: 0 }, { opacity: 1, offset: .02 }, {}],
        { delay: duration(165 * flip), duration: duration(121 * flip), fill: 'backwards', easing: 'ease-out' }),
      title.animate([{ opacity: 0 }, { opacity: 1 }],
        { delay: duration(165), duration: duration(105), fill: 'backwards' }),
    )
  }
  if (!relay) moves.push(tile.animate([{}, { opacity: 0, transform: 'translateY(-12px) scale(.93)' }],
    { delay: duration(holdTime), duration: duration(250), easing: 'ease', fill: 'forwards' }))
  for (const move of moves) move.id = 'boardMotion'
  const stop = clearOnInteraction(relay ? hold : moves.at(-1)!, () => {
    tile.remove()
    for (const move of moves) move.cancel()
  }, table)

  let destination: Resolution | undefined
  let landing: (() => void) | undefined
  function finish(hurry = false) {
    if (!destination || !tile.isConnected) return
    if (!hurry && hold.playState !== 'finished') return
    const box = visibleBox(card) ?? smallCard(title.getBoundingClientRect())
    // The landing continues from the same rectangle as the enlarged
    // face. Leave the caption to fade on its own.
    card.style.visibility = 'hidden'
    landing = landCards(table, play.side, destination.destination, [{ box, face: destination }], cardArt, hurry)
    destination = undefined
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
    resolve(event: Resolution) {
      destination = event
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
    const table = document.querySelector('.table')!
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
    if (play) {
      const from = hand ?? departureBox(table, before.side, play, positions, arena) ?? identityBox(table, play.side)
      this.face = reveal(table, after.side, play, from, busy || !!removed.length, cardArt)
    }
    for (const event of resolutions) {
      const face = this.face
      if (beforeRelay?.uid === event.uid) {
        this.stops.push(landCards(table, event.side, event.destination, [{ box: smallCard(beforeRelay.box), face: event }], cardArt))
      } else if (face?.tile.isConnected && face.play.uid === event.uid && face.play.side === event.side) {
        face.resolve(event)
      } else if (!play) {
        // After a run, a choice or an interruption, the spotlight is
        // already gone. Use a small face from the acting seat.
        const badge = identityBox(table, event.side)
        this.stops.push(landCards(table, event.side, event.destination, [{ box: badge && smallCard(badge), face: event }], cardArt))
      }
    }
    if (!removed.length) return
    for (const side of sides) {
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
