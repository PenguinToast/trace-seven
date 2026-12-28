import { sameJSON } from '../../engine/playbackDelta.ts'
import { decisionPrompt } from './prompts.ts'
import type { RigOrder } from './rigOrder.ts'
import { finaleFor } from './boundaryPolicy.ts'
import type { BoardControls } from './useTableControls.ts'
import type { OpponentFit } from './OpponentHand.tsx'
import { observeResize } from './observeLayout.ts'
import { useCardArt } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import { useMotionPreferences } from '../motionPreferences.tsx'
import { advanceFlight, groupFlights, stopBoardAnimations, type FlightStop } from './motionLifecycle.ts'
import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { Action, MovePlan } from '../../types.ts'
import { isAnimatedCard } from '../../cardAnimations.ts'
import type { Snapshot } from '../../protocol.ts'
import { rival } from '../../protocol.ts'
import { handPicks } from '../cards/pickMotion.ts'
import { boardEvents } from '../../logEvents.ts'
import { PlayMotion } from './playMotion.ts'
import { rememberActivePlays } from './activePlayMotion.ts'
import { departingHQ, isAward, ScoreReadiness } from './agendaFeedback.ts'
import { holdHand } from './handPickup.ts'
import { animateAgendas, animatePointChange, animateScoreReady } from './agendaArc.ts'
import { CounterMotion } from './counterCircuit.ts'
import { kineticTiming, orbitalTag } from './kineticStrike.ts'
import { spotlight } from './receiptAccent.ts'
import { animateDamage } from './damageMotion.ts'
import { animatePrevention } from './preventionMotion.ts'
import { animateDraw, markHandArrivals } from './drawMotion.ts'
import { drawBatches } from './drawFeedback.ts'
import { animateRedraw } from './foldMotion.ts'
import { animateDiscards, discardGrid } from './discardMotion.ts'
import { opponentDiscard, showArchives } from './opponentDiscard.ts'
import { archivesFlips, zoneMoves } from './zoneMoves.ts'
import { deckPeek } from './deckPeek.ts'
import { showDeckPeek } from './peekMotion.ts'
import { animateZoneMoves } from './zoneMotion.ts'
import { animateShuffle } from './shuffleMotion.ts'
import { accessWindow } from './accessHistory.ts'
import { AccessPull } from './accessPull.ts'
import { AsideMotion } from './asideMotion.ts'
import { rdLosses, trashDestination, type CardLoss } from './cardLoss.ts'
import { animateTrash } from './trashFlight.ts'
import { animateInstall } from './installMotion.ts'
import { hostChanges } from './hosted.ts'
import { takeFanSlots } from './fanOrigins.ts'
import { hostedPositions, hostArrivals, rememberHost } from './hostMotion.ts'
import { useStepChanges } from './ChangeFeedback.tsx'
import { RunMotion } from './runMotion.ts'
import { useIceMotion } from './iceMotion.ts'
import { animateObjective } from './objectiveMotion.ts'
import { animateTrace } from './traceMotion.ts'
import { useDamageCue } from './DamageFeedback.tsx'
import { followPlay, followReplay, runTarget, stopPan } from './focus.ts'
import type { Review } from './Review.tsx'
import { animateDepartures } from './changeMotion.ts'
import { CardRows } from './cardRows.ts'
import { useOpponentMotion } from './opponentMotion.ts'
import { dockedHandBounds, flightTile, hostedSelector, installedSelector, visibleBox } from './motionElements.ts'
import { holdGlides } from './glide.ts'
import type { SleevePlan } from './sleeveMotion.ts'
import { departingAccess } from './hqReturn.ts'
import { droppedHandSlot, handOrigin, prepareSleeves, previousHandSlot, rememberArrivals, rememberHandCard, rememberHands, takeHandSlot, type HandSlot } from './handOrigins.ts'

// A click and its resulting frame arrive separately. Preserve the originating
// card rectangle across both steps so installs can fly from their actual seat.
export function useTableMotion(snap: Snapshot, review: Review | undefined, stackCopies: boolean, groupRig: boolean, rigOrder: RigOrder) {
  const cardArt = useCardArt()
  const { reduce } = useMotionPreferences()
  const table = useRef<HTMLDivElement>(null)
  const { view: v, brief: b } = snap
  const playback = review?.playback
  const [plays] = useState(() => new PlayMotion())
  const [pull] = useState(() => new AccessPull())
  const [aside] = useState(() => new AsideMotion())
  const flight = useRef<{ uid: string; box: DOMRect; slot?: HandSlot; drop?: DOMRect } | undefined>(undefined)
  const change = useRef<SleevePlan | undefined>(undefined)
  const grid = useRef<ReturnType<typeof discardGrid>>(undefined)
  const paid = useRef<ReturnType<typeof handPicks>>(undefined)
  const handPick = useRef<{ uid: string; box: DOMRect }>(undefined)
  const step = playback?.index ?? snap.step ?? b.revision
  const prev = useRef({ view: v, step, accessView: v })
  const positions = useRef(new Map<string, DOMRect>())
  // A final payout can remove its own source before the balance renders.
  const origins = useRef(positions.current)
  const [rows] = useState(() => new CardRows())
  const previousOrder = useRef(rigOrder)
  const timeline = [b.id, b.branch, snap.admin ? 'admin' : snap.perspective, v.side, playback?.segment ?? (review ? 'final' : 'live')].join('/')
  const frame = useStepChanges(snap, timeline, step, playback)
  const branch = useRef(timeline)
  const accessView = useMemo(() => branch.current === timeline && !snap.spectator && !review
    ? accessWindow(prev.current.accessView, v) : v, [v, timeline, snap.spectator, !!review])
  const damage = useDamageCue()
  const [counters] = useState(() => new CounterMotion())
  const [readiness] = useState(() => new ScoreReadiness())
  const stopArc = useRef<FlightStop | undefined>(undefined)
  const receiptFlight = useRef<FlightStop | undefined>(undefined)
  const [pileFlights] = useState(() => groupFlights())
  const [runs] = useState(() => new RunMotion())
  const stopTrace = useRef<(() => void) | undefined>(undefined)
  useLayoutEffect(() => () => {
    plays.clear()
    runs.clear()
    pull.reset()
    aside.clear()
    pileFlights()
    receiptFlight.current?.()
    receiptFlight.current = undefined
    stopArc.current?.()
    stopTrace.current?.()
    stopBoardAnimations()
  }, [timeline, plays, runs])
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
    if (playback) return () => stopPan()
  }, [timeline])
  // A redraw or discard can start from a scrolled fan in a replay.
  // Follow it even when there is no local click to update the origins.
  const watchHand = v.phase === 'mulligan' || v[v.side].hand.length > v[v.side].handSize ||
    (v.side === 'corp' && (!!v.pickProgress || v.accessing?.from === 'hq'))
  const atHand = useRef(true)
  function rememberPlay(a: Action | undefined, plan: MovePlan, drop?: DOMRect) {
    if (reduce) return
    aside.remember(table.current!, accessView, a)
    if (a?.discardCount) grid.current = discardGrid(table.current!)
    const keys = plan.gripBreak?.cards ?? plan.pickKeys ?? (a?.pickPurpose === 'trash' ? [a.key] : undefined)
    paid.current = keys && handPicks(table.current!, keys)
    // A selection may finish lifting after the last frame was recorded.
    const fromHand = a?.card && v[v.side].hand.some(f => f.uid === a.card)
    if (v.pickProgress || keys || fromHand) rememberHands(table.current!, v, positions.current)
    // The chooser may be the only visible copy on a short board. Use
    // its rectangle only if the receipt identifies this hand handle.
    if (fromHand && a?.kind === 'select') {
      const box = visibleBox(table.current!.querySelector('.pickSheet [data-action="' + CSS.escape(a.key) + '"] img'))
      if (box) handPick.current = { uid: a.card!, box }
    }
    // The player may have scrolled to the card since the last frame.
    for (const uid of [a?.card, ...(plan.trashInstalled ?? a?.replaces ?? [])]) {
      if (!uid || !positions.current.has(uid)) continue
      // Keep the visible slot when the last pick resolves the whole group.
      if (previousHandSlot(positions.current, uid)) continue
      const el = document.querySelector('.arena [data-uid="' + CSS.escape(uid) + '"]')
      if (el) positions.current.set(uid, flightTile(el).getBoundingClientRect())
      rememberHost(positions.current, el ? el.nextElementSibling : document.querySelector('.arena ' + hostedSelector(uid)))
    }
    if (a?.kind === 'play' && a.card && positions.current.has(a.card)) {
      const slot = drop ? droppedHandSlot(table.current!, a.card, drop) : previousHandSlot(positions.current, a.card)
      flight.current = { uid: a.card, box: drop ?? positions.current.get(a.card)!, drop, slot }
    } else if (v.phase === 'action') flight.current = undefined
  }

  useLayoutEffect(() => {
    const { view: p, accessView: priorView, step: previousStep } = prev.current
    if (p !== v) origins.current = positions.current
    const rewound = branch.current !== timeline
    const readyScores = readiness.update(v, rewound, snap.perspective)
    // The victory scene owns the last move. Don't start a second score
    // flight or damage readout over it or measure destinations beneath it.
    const finale = !reduce && finaleFor(v, snap.cardAnimations)
    const events = rewound || p === v || p.winner || finale ? [] : boardEvents(p, v)
    const awards = events.filter(isAward)
    const eligible = !finale && !rewound && snap.perspective !== 'omni' && !snap.instruction &&
      !table.current!.matches('[data-seek], [data-lesson]')
    if (!eligible) pull.reset()
    const departure = eligible ? pull.advance(table.current!, priorView, accessView, events, cardArt, reduce) : undefined
    const hits = events.filter(e => e.kind === 'damage')
    const kinetic = snap.cardAnimations?.corp?.orbital_superiority === 'Kinetic strike'
    const lock = !reduce && kinetic && step > previousStep && v.resources?.some(r =>
      r.kind === 'tags' && r.amount > 0 && r.sourceId === 'orbital_superiority')
    const showPile = !v.winner && !awards.length && !hits.length
    // An empty hand has no row. Keep an outgoing slot for the final
    // departure, or let the first incoming card find its slot after fit.
    const far = rival(v.side)
    const openFan = table.current!.dataset.opponentHand === 'open' ||
      (!p[far].hand.length && v[far].hand.every(f => f.id)) ||
      (!v[far].hand.length && p[far].hand.some(f => f.id && positions.current.has(f.uid)))
    const { redraws, draws } = v.winner || !events.length ? { redraws: [], draws: [] } : drawBatches(events, p, v, openFan)
    const dealing = !!draws.length || !!redraws.length
    // A chooser made entirely of revealed faces already turns them over
    // in place. Keep that flight and suppress only the replaced ones.
    const publicEvents = frame.pools?.length ? new Set(frame.pools.flatMap(batch =>
      batch.destination === 'reveal' && table.current!.querySelector('.pickSheet .pickReveal') ? [] : batch.events)) : undefined
    const individual = publicEvents ? events.filter(e => !publicEvents.has(e)) : events
    // Damage losses have their own receipt. Any separate trash is still a
    // real departure, including hosted cards leaving a scored agenda.
    const trash = v.winner ? [] : individual.filter(e => e.kind === 'trash' || e.kind === 'sabotage')
      .filter(e => e.kind === 'sabotage' || (e.zone && trashDestination(e) === 'discard'))
    const archived = trash.flatMap(e => rdLosses(e, v.side))
    let grip: CardLoss[] | undefined
    const { transfers, discards, reveals } = showPile && !rewound && p !== v ? zoneMoves(events, p, v, openFan, publicEvents) : { transfers: [], discards: [], reveals: [] }
    // An older tape without public IDs keeps its original trip to the pile.
    // Keep just one reading area when a discard itself triggers a loss.
    const theirs = discards.length ? discards.filter(d => d.side === far) : discards
    const spread = theirs.length && !archived.length && !reveals.length && (far === 'corp' || theirs.every(d => d.id))
    // A chooser or an existing receipt owns its reading space. Archives
    // can turn the chooser's own portraits without adding a second fan.
    const free = showPile && !rewound && p !== v && !spread && !archived.length && !reveals.length && !publicEvents
    const flips = free && step === previousStep + 1 ? archivesFlips(v) : undefined
    const peek = free && !flips && step > previousStep ? deckPeek(events, v, snap.perspective) : undefined
    const picker = grid.current
    const payment = paid.current
    const pickedHand = handPick.current
    if (v !== p || rewound) {
      grid.current = undefined
      paid.current = undefined
      handPick.current = undefined
    }
    const shuffles = showPile ? events.filter(e => e.kind === 'shuffle') : []
    const handArrivals = new Set<string>()
    for (const deal of [...redraws, ...draws]) for (const uid of deal.cards.keys()) handArrivals.add(uid)
    for (const e of transfers) if (e.handUid) handArrivals.add(e.handUid)
    // The Runner can keep playing while the Corp reads a loss. Only
    // supersede it when another receipt or a new prompt needs the space.
    if (receiptFlight.current && (rewound || p !== v)) {
      const prompt = decisionPrompt(v)
      if (rewound || !showPile || spread || flips || peek || publicEvents || archived.length || reveals.length || (prompt && !sameJSON(prompt, decisionPrompt(p))) ||
          (v.traceBid && !p.traceBid)) {
        receiptFlight.current()
        receiptFlight.current = undefined
      } else if (!advanceFlight(receiptFlight.current)) receiptFlight.current = undefined
    }
    function showTrash() {
      const stop = animateTrash(trash, archived, p, v, positions.current, cardArt, payment, departure)
      if (archived.length) receiptFlight.current = stop
      else pileFlights.add(stop)
    }
    function showDamage() {
      const stop = animateDamage(hits, p, v, positions.current, cardArt, grip, kinetic, events)
      if (grip) receiptFlight.current = stop
      else pileFlights.add(stop)
    }
    if (rewound || events.length || transfers.length || v.winner || v.turn !== p.turn) {
      if (!rewound) rememberArrivals(positions.current)
      if (rewound || v.winner) pileFlights()
      else pileFlights.advance()
      markHandArrivals(handArrivals, redraws.some(r => r.side === v.side))
    }
    if (rewound || (playback && !hits.length)) damage.reset()
    if (rewound) {
      // Restoring an agenda or returning to an encounter is not a new
      // score or run. Leave the rewind notice and restored cards in view.
      branch.current = timeline
      flight.current = undefined
      plays.clear()
      prev.current = { view: v, step, accessView }
    } else if (p !== v) {
      const arc = stopArc.current
      if (arc && (v.winner || awards.length || hits.length || events.some(e => e.kind === 'play'))) {
        if (v.winner) arc()
        else if (advanceFlight(arc)) pileFlights.add(arc)
        stopArc.current = undefined
      }
      const focus = p.side === 'runner' && p.phase === 'access' && p.focus
      const loss = focus && events.find(e => (e.kind === 'steal' || e.kind === 'trash') &&
        departingHQ(e, p.corp.hand, focus)?.uid === focus.uid)
      const lifted = loss && departingAccess(positions.current, focus.uid)
      // Let the rail allocate space for newly scored cards before measuring.
      if (awards.length && !hits.length) {
        const origins = positions.current
        const award = awards.at(-1)!
        const advance = award.kind === 'score' ? counters.recentAdvance(award.uid) : undefined
        const source = departure?.event.kind === 'steal' ? departure.slot : lifted && loss.kind === 'steal' && lifted
        const hold = source ? holdHand([source]) : undefined
        if (hold) table.current!.append(hold)
        const id = requestAnimationFrame(() => {
          hold?.remove()
          stopArc.current = animateAgendas(awards, p, events, origins, cardArt, advance, lock, departure)
        })
        stopArc.current = () => { cancelAnimationFrame(id); hold?.remove() }
      }
      if (hits.length) {
        // Only one illustrated receipt occupies the mat. The Runner
        // already sees the cut at each lost card's original Grip slot.
        grip = damage.show(v, playback?.index ?? b.revision, hits, v.side === 'corp' && !v.winner && !archived.length)
        flight.current = undefined
      } else if (v.winner && !p.winner) damage.reset()
      prev.current = { view: v, step, accessView }
    }
    // The first action panel can be taller than the mulligan prompt.
    // Keep the bottom aligned before measuring the mandatory draw, unless
    // the player has already scrolled away to inspect another area.
    if (atHand.current && p.phase === 'mulligan' && v.phase === 'action' && v.decision === v.side &&
        !rewound && !review && !snap.spectator && !snap.instruction) {
      table.current!.querySelector('.hand')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    const run = runs.prepare(p, v, events, { damage: !!hits.length, scoring: !!awards.length })
    // Keep the dropped card in view, even if the attacked ice is offscreen.
    const rearranged = previousOrder.current !== rigOrder && v === p
    previousOrder.current = rigOrder
    if (v.run && !rearranged && (rewound || v === p || run.follow)) {
      const target = runTarget()
      // Lessons frame the run and next control in one pan, after scripted replies.
      if (target && !target.closest('[data-lesson]')) {
        if (!playback) followPlay(target)
        else if (playback.forward && !rewound) followReplay(target, review.speed)
      }
    }
    // Winchester can resolve one trace and offer the next in the same
    // frame. Show the result while the new bid is already interactive.
    const resolved = events.findLast(e => e.kind === 'trace')
    const bidding = v.traceBid?.uid !== p.traceBid?.uid || v.traceBid?.corp !== p.traceBid?.corp
    if (resolved || bidding || v.winner || run.start || v.turn !== p.turn) {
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
    if (installed?.uid && !decisionPrompt(v) && !v.run && !v.winner &&
        !document.querySelector('dialog[open], .table.guided, .arena [data-hint]')) {
      const slot = document.querySelector<HTMLElement>('.arena :is(.serverrow, .rig) ' + installedSelector(installed.uid))
      if (slot) {
        if (playback) followReplay(slot, review.speed)
        else followPlay(slot)
      }
    }
    function showPiles(still = false) {
      if (flips) receiptFlight.current = showArchives(table.current!, flips, cardArt)
      if (peek) receiptFlight.current = showDeckPeek(table.current!, peek, cardArt)
      if (!discards.length) return
      if (spread) receiptFlight.current = opponentDiscard(table.current!, far, theirs, positions.current, cardArt)
      const slips = spread ? discards.filter(d => d.side !== far) : discards
      if (!still && slips.length) pileFlights.add(animateDiscards(slips, p, positions.current, picker, cardArt))
    }
    if (finale || document.documentElement.classList.contains('still')) {
      aside.clear()
      if (archived.length) showTrash()
      showPiles(true)
      if (grip) showDamage()
      plays.clear()
      positions.current.clear()
      rows.clear()
      flight.current = undefined
      return
    }
    // Finish measuring the board before any new animation invalidates layout.
    const arena = table.current!.querySelector<HTMLElement>('.arena')!
    const elements = [...arena.querySelectorAll<HTMLElement>('[data-uid]')]
    const m = rows.origins(arena, elements)
    if (!rewound && p !== v) takeFanSlots(v, positions.current)
    hostedPositions(m, v, rewound ? undefined : positions.current)
    if (v.corp.other.length || v.runner.other.length) rememberActivePlays(table.current!, m)
    const handled = rows.update(elements, !rewound)
    if (rewound) {
      positions.current = m
      return
    }
    if (p !== v) {
      const before = p[far].hand.length, after = v[far].hand.length
      const drawn = draws.find(d => d.side === far)?.count ?? 0
      const returned = transfers.filter(e => e.side === far && e.destination === 'hand').length
      const key = [b.id, far, v.turn, v.eventCount ?? v.events?.at(-1)?.at, before, after].join('/')
      const plan = prepareSleeves(positions.current, far, before, after, drawn, returned, key)
      change.current = before !== after || plan.leaving.length ? plan : undefined
    }
    const track = pileFlights.add
    if (readyScores.length && step > previousStep) track(animateScoreReady(table.current!, readyScores))
    if (!v.winner && events.length) track(animatePrevention(table.current!, events))
    track(run.show(table.current!))
    const pending = flight.current
    if (v.winner) plays.clear()
    else {
      const play = events.findLast(e => e.kind === 'play')
      const fromHand = pending && play?.side === v.side && play.uid === pending.uid && play.zone === 'hand'
      const busy = !!(publicEvents || flips || peek || awards.length || hits.length || dealing || trash.length || transfers.length || discards.length || shuffles.length || reveals.length)
      plays.update(p, v, individual, positions.current, busy, cardArt, fromHand ? pending.drop : undefined,
        frame.matPool?.batches.length === 1 ? frame.matPool.batches[0] : undefined, snap.cardAnimations)
      if (play) flight.current = undefined
    }
    // Tag prevention can resolve in a later decision, after the score arc.
    if (lock && p !== v && !v.winner && !awards.length && !hits.length)
      track(spotlight(table.current!, cardArt, 'orbital_superiority', orbitalTag(), kineticTiming.tag, 'orbitalLock'))
    const arriving = new Map(installs.map(e => [e.uid, e]))
    const landings: (() => void)[] = []
    function installOrigin(uid: string, old?: DOMRect) {
      const install = arriving.get(uid)
      if (!install) return pickedHand?.uid === uid ? { box: pickedHand.box }
        : { box: positions.current.get(uid), slot: previousHandSlot(positions.current, uid) }
      const hand = install.handUid
      const held = hand && pending?.uid === hand ? pending : undefined
      const box = install.zone === 'hand' && install.side !== v.side ? handOrigin(positions.current, install.side, hand)
        : hand ? held?.box ?? positions.current.get(hand)
        : install.zone === 'hosted' ? old ?? positions.current.get(uid) : undefined
      if (held) flight.current = undefined
      const slot = install.zone === 'hand'
        ? (held?.drop && held.slot) ?? takeHandSlot(positions.current, install.side, hand) ?? held?.slot : undefined
      return { box, slot, install }
    }
    if (v !== p && showPile && step > previousStep)
      landings.push(...hostArrivals(hostChanges(p, v, events, step === previousStep + 1), cardArt, installOrigin, v))
    const movements: Animation[] = []
    if (p !== v && (v.heist || v.mission)) track(animateObjective(table.current!, p, v))
    if (!v.winner && p !== v) for (const side of ['corp', 'runner'] as const) {
      if (p[side].points !== v[side].points && (hits.length || !awards.some(a => a.side === side)))
        track(animatePointChange(table.current!, side, p[side], v[side]))
    }
    if (hits.length && !v.winner) showDamage()
    if (trash.length) showTrash()
    showPiles()
    for (const redraw of redraws) track(animateRedraw(redraw, p, positions.current, cardArt))
    for (const draw of draws) {
      // Stage the artwork in event order without delaying input.
      const first = events.find(e => (e.kind === 'sabotage' || e.kind === 'trash' || e.kind === 'draw') && e.side === draw.side)
      const delay = redraws.some(r => r.side === draw.side) ? 1020 :
        hits.length ? 635 : awards.length || redraws.length || first?.kind === 'sabotage' ? 455 :
        first?.kind === 'trash' || discards.some(d => d.side !== draw.side) ? 305 : 0
      track(animateDraw(draw, cardArt, delay))
    }
    // A returning piece of ice can trash its hosted cards in the same step.
    if (transfers.length || reveals.length)
      track(animateZoneMoves(transfers, reveals, p, v, positions.current, cardArt))
    const batch = aside.advance(table.current!, priorView, accessView, events, cardArt, pull.outgoing)
    track(batch?.stop)
    if (shuffles.length) track(animateShuffle(shuffles, transfers, p, v, positions.current, batch?.delay))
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
        old = positions.current.get(key)
      if (handArrivals.has(key)) continue
      const install = arriving.get(key)
      if (install && showPile && !el.closest('.hand')) {
        // The incoming Runner card can spend a decision off the mat
        // while its host or memory payment is chosen.
        const { box, slot } = installOrigin(key, old)
        // Even if this view knows private cards, only a new faceup
        // install on the Runner's rig can show that seat's design.
        const design = install.side === 'runner' && install.id && isAnimatedCard(install.id) &&
          v.rig.some(f => f.uid === key && f.id === install.id && !f.facedown)
          ? snap.cardAnimations?.runner?.[install.id] : undefined
        const stop = animateInstall(el, install, box, slot, design)
        if (stop) {
          landings.push(stop)
          continue
        }
      }
      if (handled.has(key)) continue
      const piece = el.closest('.cardWrap') ?? el
      const now = m.get(key)!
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
  }, [v, timeline, stackCopies, groupRig, rigOrder])

  useIceMotion(v, timeline)
  return { table, timeline, frame, rememberPlay, counters, origins, plays, aside, pull, accessView, impact: damage.impact,
    hands: { change, positions, atHand, watchHand, reduce, cardArt } }
}

// A fit can change between decisions. Opening the log, hand viewer or
// another dialog doesn't change the fan and shouldn't remeasure every card.
export function useHandMotion(motion: ReturnType<typeof useTableMotion>, board: BoardControls, fit?: OpponentFit) {
  const { table, timeline, hands: { change, positions, atHand, watchHand, reduce, cardArt } } = motion
  const { v, menu, reading, drag, stackCopies, groupRig, rigOrder } = board
  useOpponentMotion(table, timeline, v, change, fit, reduce)
  useLayoutEffect(() => {
    motion.pull.fit(cardArt, reduce, motion.aside.origin(motion.accessView))
  }, [v, timeline, fit, cardArt, reduce, rigOrder, stackCopies, groupRig])

  // Fitting the upper fan can shift the rig after the board was measured.
  // A remote install or replay has no local click to refresh its host.
  const footprint = useRef(fit?.footprint)
  useLayoutEffect(() => {
    if (!reduce && footprint.current !== fit?.footprint) hostedPositions(positions.current, v)
    footprint.current = fit?.footprint
  }, [fit?.footprint, positions, v, reduce])

  // Auto can mount, resize or collapse the fan between game revisions.
  // Snapshot it after layout, and drop origins as the player scrolls away.
  const resized = useRef<() => void>(undefined)
  useLayoutEffect(() => {
    const locate = () => resized.current?.()
    const stop = observeResize(locate, table.current!.querySelector('.arena')!)
    // Swapping corners moves the fan without changing either box's size.
    const preference = new MutationObserver(locate)
    preference.observe(document.documentElement, { attributeFilter: ['data-action-hand'] })
    return () => { stop(); preference.disconnect() }
  }, [table])
  useLayoutEffect(() => {
    const el = table.current!
    const mat = el.querySelector('.arena')!
    // The parent sets .still after this layout effect. Capture the current
    // fan immediately when motion resumes, before the next decision.
    const locate = () => {
      if (watchHand) atHand.current = mat.scrollTop + mat.clientHeight >= mat.scrollHeight - 2
      if (!reduce) rememberHands(el, v, positions.current)
    }
    if (reduce && !watchHand) return
    resized.current = locate
    const hand = el.querySelector<HTMLElement>('.hand')
    let stale = false
    let pending = 0
    const tilted = (event: TransitionEvent) => {
      // A tilt moves just this slot. Crossing the fan can finish both
      // transitions on several cards without changing either row's layout.
      if (event.propertyName !== 'transform' && event.propertyName !== 'scale') return
      const card = (event.target as Element).querySelector<HTMLElement>(':scope > .face[data-uid]')
      if (card) rememberHandCard(card, dockedHandBounds(hand) ?? mat.getBoundingClientRect(), positions.current)
    }
    // A sideways pan of the rig or server row cannot move either fan.
    const scrolled = (e: Event) => {
      if (e.target === mat || e.target === hand) locate()
    }
    if (!reduce) {
      rememberHands(el, v, positions.current)
      // Layout reads during a deal can catch a surviving card halfway
      // through its old tilt. A remote action has no click to refresh it.
      hand?.addEventListener('transitionend', tilted)
      if (fit) queueMicrotask(() => {
        if (stale) return
        const glides = el.querySelector('.opponentHand')?.getAnimations({ subtree: true })
          .filter(move => move.id === 'boardMotion')
        if (glides?.length) void Promise.allSettled(glides.map(move => move.finished)).then(() => {
          if (!stale) pending = requestAnimationFrame(locate)
        })
      })
    }
    mat.addEventListener('scroll', scrolled, true)
    window.addEventListener('resize', locate)
    return () => {
      stale = true
      resized.current = undefined
      cancelAnimationFrame(pending)
      hand?.removeEventListener('transitionend', tilted)
      mat.removeEventListener('scroll', scrolled, true)
      window.removeEventListener('resize', locate)
    }
  }, [table, timeline, v, fit, reduce, cardArt, menu, reading, drag, stackCopies, groupRig, rigOrder])
}
