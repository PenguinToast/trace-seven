import { useCardArt } from '../cards/artwork.ts'
import { duration, stopBoardAnimations } from '../animationSpeed.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import type { View, Action } from '../../types.ts'
import type { Snapshot } from '../../protocol.ts'
import { boardEvents } from '../../logEvents.ts'
import { PlayMotion } from './playMotion.ts'
import { isAward } from './agendaFeedback.ts'
import { animateAgendas, animatePointChange } from './agendaArc.ts'
import { CounterMotion } from './counterCircuit.ts'
import { animateDamage } from './damageMotion.ts'
import { animateDraw, markHandArrivals } from './drawMotion.ts'
import { drawBatches } from './drawFeedback.ts'
import { animateRedraw } from './foldMotion.ts'
import { animateDiscards, discardGrid } from './discardMotion.ts'
import { zoneMoves } from './zoneMoves.ts'
import { animateZoneMoves } from './zoneMotion.ts'
import { animateShuffle } from './shuffleMotion.ts'
import { animateTrash } from './trashFlight.ts'
import { animateInstall } from './installMotion.ts'
import { hostedPositions, hostArrivals } from './hostMotion.ts'
import { useIceMotion } from './iceMotion.ts'
import { animateRunStep } from './runUplink.ts'
import { animateSwitchback, switchbackTime } from './runSwitchback.ts'
import { animateRunOutcome } from './runOutcome.ts'
import { animateBridge, bridgeLaunch } from './runBridge.ts'
import { animateIntercept } from './runIntercept.ts'
import { animateTrace } from './traceMotion.ts'
import { runCaption } from './boardChanges.ts'
import { useDamageCue } from './DamageFeedback.tsx'
import { followPlay, followReplay, runTarget, stopPan } from './focus.ts'
import type { Review } from './Review.tsx'
import { animateDepartures } from './changeMotion.ts'
import { CardRows } from './cardRows.ts'
import { flightTile, installedSelector, visibleBox } from './motionElements.ts'
import { holdGlides } from './glide.ts'

// A click and its resulting frame arrive separately. Preserve the originating
// card rectangle across both steps so installs can fly from their actual seat.
export function useTableMotion(snap: Snapshot, review: Review | undefined, stackCopies: boolean) {
  const cardArt = useCardArt()
  const table = useRef<HTMLDivElement>(null)
  const { view: v, brief: b } = snap
  const playback = review?.playback
  const [plays] = useState(() => new PlayMotion())
  const flight = useRef<{ uid: string; box: DOMRect } | undefined>(undefined)
  const grid = useRef<ReturnType<typeof discardGrid>>(undefined)
  const prev = useRef<View>(v),
    positions = useRef(new Map<string, DOMRect>())
  // A final payout can remove its own source before the balance renders.
  const origins = useRef(positions.current)
  const [rows] = useState(() => new CardRows())
  const timeline = [b.id, b.branch, v.side, playback?.segment ?? (review ? 'final' : 'live')].join('/')
  const branch = useRef(timeline)
  const damage = useDamageCue()
  const [counters] = useState(() => new CounterMotion())
  const stopArc = useRef<(() => void) | undefined>(undefined)
  const pileFlights = useRef<(() => void)[]>([])
  const stopRunStep = useRef<(() => void) | undefined>(undefined)
  const stopOutcome = useRef<(() => void) | undefined>(undefined)
  const stopTrace = useRef<(() => void) | undefined>(undefined)
  useLayoutEffect(() => () => plays.clear(), [timeline, plays])
  useLayoutEffect(() => () => stopArc.current?.(), [timeline])
  function stopPileFlights() {
    for (const stop of pileFlights.current.splice(0)) stop()
  }
  useLayoutEffect(() => stopPileFlights, [timeline])
  useLayoutEffect(() => () => stopRunStep.current?.(), [timeline])
  useLayoutEffect(() => () => stopOutcome.current?.(), [timeline])
  useLayoutEffect(() => () => stopTrace.current?.(), [timeline])
  useLayoutEffect(holdGlides, [])
  useLayoutEffect(() => {
    document.addEventListener('scroll', rows.scrolled, true)
    return () => {
      document.removeEventListener('scroll', rows.scrolled, true)
      rows.clear()
    }
  }, [rows, timeline])
  useLayoutEffect(() => {
    if (!review) return
    // A restored position can mount a whole hand and change every counter.
    // Settle CSS once before measuring. Forward moves and hover stay on
    // this timeline, so they still get their usual transitions.
    for (const move of table.current!.getAnimations({ subtree: true })) {
      if (move instanceof CSSAnimation || move instanceof CSSTransition) move.cancel()
    }
    if (playback) return () => { stopPan(); stopBoardAnimations() }
  }, [timeline])
  // A redraw or discard can start from a scrolled fan in a replay.
  // Follow it even when there is no local click to update the origins.
  const watchHand = v.phase === 'mulligan' || v[v.side].hand.length > v[v.side].handSize
  useLayoutEffect(() => {
    if (!watchHand) return
    const arena = table.current!.querySelector('.arena')!
    const locate = () => {
      for (const el of arena.querySelectorAll<HTMLElement>('.hand [data-uid]'))
        positions.current.set(el.dataset.uid!, el.getBoundingClientRect())
    }
    arena.addEventListener('scroll', locate, true)
    window.addEventListener('resize', locate)
    return () => {
      arena.removeEventListener('scroll', locate, true)
      window.removeEventListener('resize', locate)
    }
  }, [watchHand])
  function rememberPlay(a?: Action, trashInstalled?: string[], drop?: DOMRect) {
    if (a?.discardCount) grid.current = discardGrid(table.current!)
    // The player may have scrolled to the card since the last frame.
    for (const uid of [a?.card, ...(trashInstalled ?? a?.replaces ?? [])]) {
      if (!uid || !positions.current.has(uid)) continue
      const el = document.querySelector('.arena [data-uid="' + CSS.escape(uid) + '"]')
      if (el) positions.current.set(uid, flightTile(el).getBoundingClientRect())
    }
    if (a?.kind === 'play' && a.card && positions.current.has(a.card)) {
      flight.current = { uid: a.card, box: drop ?? positions.current.get(a.card)! }
    } else if (v.phase === 'action') flight.current = undefined
  }

  useLayoutEffect(() => {
    const p = prev.current
    if (p !== v) origins.current = positions.current
    const rewound = branch.current !== timeline
    const events = rewound || p.winner ? [] : boardEvents(p, v)
    const runEvent = events.findLast(e =>
      e.kind === 'run' ? e.start || e.redirect || e.outcome : e.kind === 'successfulRun' && e.outcome)
    const start = runEvent?.kind === 'run' ? runEvent.start : undefined
    const outcome = runEvent && 'outcome' in runEvent ? runEvent.outcome : undefined
    const bridge = events.findLast(e => e === runEvent || (e.kind === 'run' && e.replacement))
    const replacement = bridge?.kind === 'run' ? bridge.replacement : undefined
    // A redirect can immediately reach the new server. Don't carry one
    // across the start of a second run, or infer one from ice changing sites.
    const route = outcome ? events.findLast(e => e.kind === 'run' && (e.start || e.redirect)) : runEvent
    const redirect = route?.kind === 'run' && route.redirect?.server === (outcome?.server ?? v.run?.server)
      ? route.redirect : undefined
    const awards = events.filter(isAward)
    const hits = events.filter(e => e.kind === 'damage')
    const showPile = !v.winner && !awards.length && !hits.length
    const { redraws, draws } = v.winner ? { redraws: [], draws: [] } : drawBatches(events, p, v)
    const dealing = !!draws.length || !!redraws.length
    // Damage losses have their own receipt. Any separate trash is still a
    // real departure, including hosted cards leaving a scored agenda.
    const trash = v.winner ? [] : events.filter(e => e.kind === 'trash' || e.kind === 'sabotage')
      .filter(e => e.kind === 'sabotage' || (e.zone && !e.removed))
    const { transfers, discards, reveals } = showPile && !rewound ? zoneMoves(events, p, v) : { transfers: [], discards: [], reveals: [] }
    const picker = grid.current
    if (v !== p || rewound) grid.current = undefined
    const shuffles = showPile ? events.filter(e => e.kind === 'shuffle') : []
    const handArrivals = new Set<string>()
    for (const deal of [...redraws, ...draws]) for (const uid of deal.cards.keys()) handArrivals.add(uid)
    for (const e of transfers) if (e.side === v.side && e.handUid) handArrivals.add(e.handUid)
    if (rewound || events.length || transfers.length || v.winner || v.turn !== p.turn) {
      stopPileFlights()
      markHandArrivals(handArrivals, redraws.some(r => r.side === v.side))
    }
    if (rewound || (playback && !hits.length)) damage.reset()
    if (rewound) {
      // Restoring an agenda or returning to an encounter is not a new
      // score or run. Leave the rewind notice and restored cards in view.
      branch.current = timeline
      flight.current = undefined
      plays.clear()
      prev.current = v
    } else if (p !== v) {
      if (awards.length || hits.length || v.winner || events.some(e => e.kind === 'play')) stopArc.current?.()
      // Let the rail allocate space for newly scored cards before measuring.
      if (awards.length && !hits.length) {
        const origins = positions.current
        const award = awards.at(-1)!
        const advance = award.kind === 'score' ? counters.recentAdvance(award.uid) : undefined
        const id = requestAnimationFrame(() => {
          stopArc.current = animateAgendas(awards, p, events, origins, cardArt, advance)
        })
        stopArc.current = () => cancelAnimationFrame(id)
      }
      if (hits.length) {
        damage.show(playback?.index ?? b.revision, hits)
        flight.current = undefined
      } else if (v.winner && !p.winner) damage.reset()
      prev.current = v
    }
    const moved = v.run?.server !== p.run?.server ||
      v.run?.traversal?.iceAhead !== p.run?.traversal?.iceAhead ||
      v.run?.traversal?.reached !== p.run?.traversal?.reached
    if (v.run && (rewound || v === p || v.run.ice !== p.run?.ice || moved || start || replacement?.target)) {
      const target = runTarget()
      // Lessons frame the run and next control in one pan, after scripted replies.
      if (target && !target.closest('[data-lesson]')) {
        if (!playback) followPlay(target)
        else if (playback.forward && !rewound) followReplay(target, review.speed)
      }
    }
    const bypassed = v.run?.traversal?.bypassed
    if (runEvent || moved || bypassed !== p.run?.traversal?.bypassed || v.run?.phase === 'run-end' || v.winner) {
      stopRunStep.current?.()
      stopRunStep.current = undefined
    }
    if (runEvent || replacement || v.winner || hits.length || awards.length || v.turn !== p.turn ||
        (v.run && moved) || events.some(e => e.kind === 'play' || e.kind === 'install')) {
      stopOutcome.current?.()
      stopOutcome.current = undefined
    }
    // Winchester can resolve one trace and offer the next in the same
    // frame. Show the result while the new bid is already interactive.
    const resolved = events.findLast(e => e.kind === 'trace')
    const bidding = v.traceBid?.uid !== p.traceBid?.uid || v.traceBid?.corp !== p.traceBid?.corp
    if (resolved || bidding || v.winner || start || v.turn !== p.turn) {
      stopTrace.current?.()
      stopTrace.current = undefined
      const contest = resolved ?? (bidding ? v.traceBid : undefined)
      if (contest && !rewound && !v.winner) stopTrace.current = animateTrace(contest, resolved?.success)
    }
    // A replay has no selection to bring the two pieces into view. Leave
    // the camera alone if either end of the swap is already on screen.
    const swap = events.findLast(e => e.kind === 'iceSwap')
    if (swap && review?.playback?.forward && !v.run && !v.winner) {
      const slots = [swap.first, swap.second].map(uid =>
        table.current!.querySelector<HTMLElement>('.arena .icebank .face[data-uid="' + CSS.escape(uid) + '"]'))
      if (slots[0] && !slots.some(el => visibleBox(el))) followReplay(slots[0], review.speed)
    }
    const installs = events.filter(e => e.kind === 'install')
    const installed = installs.findLast(e => playback || e.side === v.side)
    if (installed?.uid && !v.prompt && !v.run && !v.winner &&
        !document.querySelector('dialog[open], .table.guided, .arena [data-hint]')) {
      const slot = document.querySelector<HTMLElement>('.arena :is(.serverrow, .rig) ' + installedSelector(installed.uid))
      if (slot) {
        if (playback) followReplay(slot, review.speed)
        else followPlay(slot)
      }
    }
    if (document.documentElement.classList.contains('still')) {
      plays.clear()
      positions.current.clear()
      rows.clear()
      flight.current = undefined
      return
    }
    // Finish measuring the board before any new animation invalidates layout.
    const elements = [...document.querySelectorAll<HTMLElement>('.arena [data-uid]')]
    const m = new Map(elements.map((el) => [el.dataset.uid!, flightTile(el).getBoundingClientRect()] as const))
    hostedPositions(m)
    const handled = rows.update(elements, !rewound)
    if (rewound) {
      positions.current = m
      return
    }
    // The grip can take damage and the run can end in the same step
    // (Diviner). Give the hit or redirect a head start on the marker.
    const showRoute = !v.winner && !awards.length
    if (redirect && showRoute) {
      stopRunStep.current = animateSwitchback(redirect, v.side, outcome?.kind === 'success' || !!v.run?.traversal?.reached)
    } else if (v.run?.traversal && v.run.phase !== 'run-end' && !v.winner && !outcome) {
      const launch = start?.server === v.run.server ? start : undefined
      const passed = moved && p.run?.server === v.run.server && p.run.traversal?.iceAhead === v.run.traversal.iceAhead + 1
      if (launch || (passed && bypassed)) stopRunStep.current = animateRunStep(v.side, launch, bypassed)
      // A later stop or redirect in this same frame owns the rail. Never
      // suggest the Runner escaped it just because an earlier effect failed.
      else if (!runEvent && events.some(e => e.kind === 'prevent' && e.intercept)) {
        const site = table.current!.querySelector('.site[data-site="' + CSS.escape(v.run.server) + '"]')
        stopRunStep.current?.()
        if (site) stopRunStep.current = animateIntercept(site, passed)
      }
    }
    const routeDelay = redirect ? switchbackTime : hits.length ? 190 : 0
    if (outcome && showRoute) {
      const caption = v.run?.replacement ? undefined : runCaption(outcome, p, v)
      stopOutcome.current = animateRunOutcome(outcome, caption, v.side, routeDelay)
    }
    const pending = flight.current
    if (v.winner) plays.clear()
    else {
      const play = events.findLast(e => e.kind === 'play')
      const fromHand = pending && play?.side === v.side && play.uid === pending.uid && play.zone === 'hand'
      const busy = !!(awards.length || hits.length || dealing || trash.length || transfers.length || discards.length || shuffles.length || reveals.length)
      plays.update(p, v, events, positions.current, busy, cardArt, fromHand ? pending.box : undefined)
      if (play) flight.current = undefined
    }
    const arriving = new Map(installs.map(e => [e.uid, e]))
    const landings: (() => void)[] = []
    if (v !== p && showPile) landings.push(...hostArrivals(p, v, cardArt, uid => {
      const hand = arriving.get(uid)?.handUid
      return hand && pending?.uid === hand ? pending.box : positions.current.get(hand ?? uid)
    }))
    const movements: Animation[] = []
    const track = (stop?: () => void) => { if (stop) pileFlights.current.push(stop) }
    if (replacement && showRoute)
      track(animateBridge(table.current!, replacement, v.side, routeDelay + (outcome ? bridgeLaunch : 0)))
    if (!v.winner && p !== v) for (const side of ['corp', 'runner'] as const) {
      if (p[side].points !== v[side].points && (hits.length || !awards.some(a => a.side === side)))
        track(animatePointChange(table.current!, side, p[side].points))
    }
    if (hits.length && !v.winner) track(animateDamage(hits, p, v, positions.current, cardArt))
    if (trash.length) track(animateTrash(trash, p, v, positions.current, cardArt))
    if (discards.length) track(animateDiscards(discards, p, positions.current, picker, cardArt))
    for (const redraw of redraws) track(animateRedraw(redraw, p, positions.current, cardArt))
    for (const draw of draws) {
      // Stagger the artwork only. Input is already live and clears the
      // whole sequence, including draws still waiting for a loss to land.
      const first = events.find(e => (e.kind === 'sabotage' || e.kind === 'trash' || e.kind === 'draw') && e.side === draw.side)
      const delay = redraws.some(r => r.side === draw.side) ? 1020 :
        hits.length ? 635 : awards.length || redraws.length || first?.kind === 'sabotage' ? 455 :
        first?.kind === 'trash' || discards.some(d => d.side !== draw.side) ? 305 : 0
      track(animateDraw(draw, cardArt, delay))
    }
    // A returning piece of ice can trash its hosted cards in the same step.
    if (transfers.length || reveals.length)
      track(animateZoneMoves(transfers, reveals, p, v, positions.current, cardArt))
    if (shuffles.length) track(animateShuffle(shuffles, transfers))
    if (v !== p && !v.winner) {
      const surfaces = [...v.rig, ...v.servers.flatMap(s => [...s.root, ...s.ice])]
      const remaining = new Set(surfaces.map(f => f.uid))
      for (const award of awards) if (award.uid) remaining.add(award.uid)
      for (const event of trash) if (event.kind === 'trash' && event.uid) remaining.add(event.uid)
      for (const event of transfers) if (event.uid) remaining.add(event.uid)
      for (const event of events) {
        if ((event.kind === 'remove' || (event.kind === 'trash' && event.removed)) && event.uid)
          remaining.add(event.uid)
      }
      const departed = [...p.rig, ...p.servers.flatMap(s => [...s.root, ...s.ice])]
        .filter(f => !remaining.has(f.uid) && !m.has(f.uid))
      if (departed.length) animateDepartures(departed, positions.current, movements, cardArt)
    }
    for (const el of elements) {
      const key = el.dataset.uid!,
        now = m.get(key)!,
        old = positions.current.get(key)
      if (handArrivals.has(key)) continue
      const piece = el.closest('.cardWrap') ?? el
      const install = arriving.get(key)
      if (install && showPile && !el.closest('.hand')) {
        // The incoming Runner card can spend a decision off the mat
        // while its host or memory payment is chosen.
        const held = install.handUid && pending?.uid === install.handUid ? pending : undefined
        const hand = install.handUid ? held?.box ?? positions.current.get(install.handUid)
          : install.zone === 'hosted' ? old : undefined
        if (held) flight.current = undefined
        const stop = animateInstall(el, install, hand)
        if (stop) {
          landings.push(stop)
          continue
        }
      }
      if (handled.has(key)) continue
      const dx = (old?.x ?? now.x) - now.x
      const dy = (old?.y ?? now.y) - now.y
      if (old && Math.hypot(dx, dy) > 65)
        movements.push(piece.animate(
          [
            { translate: dx + 'px ' + dy + 'px', scale: 1.1 },
            { translate: '0 0' },
          ],
          { duration: duration(410), easing: 'cubic-bezier(.16,.7,.21,1)' },
        ))
      if (!old && v !== p && positions.current.size)
        movements.push(piece.animate(
          [
            { opacity: 0, translate: el.closest('.hand') ? '60px 45px' : '0 -24px' },
            { opacity: 1, translate: '0' },
          ],
          { duration: duration(325), easing: 'ease-out' },
        ))
    }
    positions.current = m
    for (const move of movements) move.id = 'boardMotion'
    // Screen-space flights expire at the next frame. Row glides use
    // local layout positions and can continue into the new decision.
    return () => {
      movements.forEach(move => move.cancel())
      landings.forEach(stop => stop())
    }
  }, [v, timeline, stackCopies])

  useIceMotion(v, timeline)
  return { table, timeline, rememberPlay, counters, origins, plays, impact: damage.impact }
}
