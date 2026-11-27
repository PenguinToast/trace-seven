import { duration } from '../animationSpeed.ts'
import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import type { View, Action } from '../../types.ts'
import { sides, type Snapshot } from '../../protocol.ts'
import { boardEvents } from '../../logEvents.ts'
import { cards } from '../../catalog.ts'
import { isAward } from './agendaFeedback.ts'
import { animateAgenda } from './agendaArc.ts'
import { CounterMotion } from './counterCircuit.ts'
import { animateDraw, markDrawn } from './drawMotion.ts'
import { drawBatch } from './drawFeedback.ts'
import { animateTrash } from './trashFlight.ts'
import { animateInstall } from './installMotion.ts'
import { useIceMotion } from './iceMotion.ts'
import { animateRunStart } from './runUplink.ts'
import { animateRunOutcome } from './runOutcome.ts'
import { runCaption } from './boardChanges.ts'
import { cue } from '../audio.ts'
import { capitalize } from './presentation.ts'
import { useDamageCue } from './DamageFeedback.tsx'
import { reveal, runTarget } from './focus.ts'
import { animateDepartures } from './changeMotion.ts'
import { CardRows } from './cardRows.ts'
import { flightTile } from './motionElements.ts'
import { holdGlides } from './glide.ts'

// A click and its resulting frame arrive separately. Preserve the originating
// card rectangle across both steps so installs can fly from their actual seat.
export function useTableMotion(snap: Snapshot, review: boolean) {
  const { view: v, brief: b } = snap
  const our = v[v.side]
  const flight = useRef<{ uid: string; id: string; box: DOMRect } | undefined>(undefined)
  const prev = useRef<View>(v),
    positions = useRef(new Map<string, DOMRect>())
  const [rows] = useState(() => new CardRows())
  const timeline = b.id + '/' + b.branch + '/' + v.side + '/' + review
  const branch = useRef(timeline)
  const damage = useDamageCue()
  const [counters] = useState(() => new CounterMotion())
  const stopArc = useRef<(() => void) | undefined>(undefined)
  const stopPileFlight = useRef<(() => void) | undefined>(undefined)
  const stopUplink = useRef<(() => void) | undefined>(undefined)
  const stopOutcome = useRef<(() => void) | undefined>(undefined)
  useLayoutEffect(() => () => stopArc.current?.(), [timeline])
  useLayoutEffect(() => () => stopPileFlight.current?.(), [timeline])
  useLayoutEffect(() => () => stopUplink.current?.(), [timeline])
  useLayoutEffect(() => () => stopOutcome.current?.(), [timeline])
  useLayoutEffect(holdGlides, [])
  useLayoutEffect(() => {
    document.addEventListener('scroll', rows.scrolled, true)
    return () => {
      document.removeEventListener('scroll', rows.scrolled, true)
      rows.clear()
    }
  }, [rows, timeline])
  const finished = useRef(!!b.winner)
  const [flash, setFlash] = useState<{ id?: string; caption: string; key: number; from?: DOMRect }>()
  function rememberPlay(a?: Action, trashInstalled?: string[]) {
    // The player may have scrolled to the card since the last frame.
    for (const uid of [a?.card, ...(trashInstalled ?? a?.replaces ?? [])]) {
      if (!uid || !positions.current.has(uid)) continue
      const el = document.querySelector('.arena [data-uid="' + CSS.escape(uid) + '"]')
      if (el) positions.current.set(uid, flightTile(el).getBoundingClientRect())
    }
    if (a?.kind === 'play' && a.card && a.id && positions.current.has(a.card)) {
      flight.current = { uid: a.card, id: a.id, box: positions.current.get(a.card)! }
    } else if (v.phase === 'action') flight.current = undefined
  }

  useLayoutEffect(() => {
    const p = prev.current
    const rewound = branch.current !== timeline
    const events = review || rewound || finished.current ? [] : boardEvents(p, v)
    const runEvent = events.findLast(e =>
      e.kind === 'run' ? e.start || e.outcome : e.kind === 'successfulRun' && e.outcome)
    const start = runEvent?.kind === 'run' ? runEvent.start : undefined
    const outcome = runEvent && 'outcome' in runEvent ? runEvent.outcome : undefined
    const awards = events.filter(isAward)
    const hits = events.filter(e => e.kind === 'damage')
    const showPile = !v.winner && !awards.length && !hits.length
    const draw = showPile ? drawBatch(events, v) : undefined
    const trash = showPile && !draw ? events.filter(e => e.kind === 'trash').filter(e => e.zone && !e.removed) : []
    if (rewound || events.length || v.winner || v.turn !== p.turn) {
      stopPileFlight.current?.()
      stopPileFlight.current = undefined
      markDrawn(draw)
    }
    if (review || rewound) damage.reset()
    if (rewound) {
      // Restoring an agenda or returning to an encounter is not a new
      // score or run. Leave the rewind notice and restored cards in view.
      branch.current = timeline
      flight.current = undefined
      setFlash(undefined)
      prev.current = v
      finished.current = !!b.winner
    } else if (p !== v) {
      if (awards.length || hits.length || v.winner || events.some(e => e.kind === 'play')) stopArc.current?.()
      // The latest award flies. All awards stay in Recent changes. Let
      // the rail allocate space for newly scored cards before measuring.
      if (awards.length && !hits.length) {
        setFlash(undefined)
        const origins = positions.current
        const award = awards.at(-1)!
        const advance = award.kind === 'score' ? counters.recentAdvance(award.uid) : undefined
        const id = requestAnimationFrame(() => {
          stopArc.current = animateAgenda(award, p, origins, advance)
        })
        stopArc.current = () => cancelAnimationFrame(id)
      }
      if (hits.length) {
        damage.show(b.revision, hits, p, v, positions.current)
        // The last card lost to damage wasn't a play. Don't flash it.
        setFlash(undefined)
        flight.current = undefined
      } else if (v.winner && !p.winner) damage.reset()
      if (!review && !finished.current)
        cue(
          hits.length
            ? 'damage'
            : v.winner
            ? 'win'
            : awards.length || sides.some((s) => p[s].points !== v[s].points)
            ? 'score'
            : start
            ? 'run'
            : v.focus?.id !== p.focus?.id && v.focus?.id
            ? 'reveal'
            : 'play',
        )
      if (!review && !awards.length && !hits.length && !v.winner && !document.documentElement.classList.contains('still')) {
        if (draw || trash.length) {
          // Recent changes names the play. Keep the central flash out
          // of the way while cards enter a hand or discard pile.
          setFlash(undefined)
          if (events.some(e => e.kind === 'play')) flight.current = undefined
        } else if (v.run?.phase === 'encounter-ice' && p.run?.phase !== 'encounter-ice') {
          setFlash(undefined) // Keep the actual ice and subroutines in view.
        } else {
          const play = events.findLast(e => e.kind === 'play')
          const played = play?.kind === 'play' ? play.id : undefined
          const pending = flight.current
          if (
            pending && played === pending.id &&
            !our.hand.some((f) => f.uid === pending.uid) &&
            ['event', 'operation'].includes(cards[pending.id].type)
          ) {
            setFlash({ key: b.revision, id: pending.id, caption: cards[pending.id].title, from: pending.box })
            flight.current = undefined
          } else if (played) setFlash({ key: b.revision, id: played, caption: cards[played].title })
          else if (runEvent || (v.run && !p.run)) setFlash(undefined)
          else if (v.active !== p.active) {
            // The divider names the turn. Don't cover a newly identified central.
            setFlash(v.servers.some(s => s.marked) ? undefined : { key: b.revision, caption: capitalize(v.active) + ' turn' })
          }
        }
      }
      prev.current = v
      finished.current = !!b.winner
    }
    const moved = v.run?.server !== p.run?.server ||
      v.run?.traversal?.iceAhead !== p.run?.traversal?.iceAhead ||
      v.run?.traversal?.reached !== p.run?.traversal?.reached
    if (v.run && (rewound || v === p || v.run.ice !== p.run?.ice || moved || start)) {
      const target = runTarget()
      if (target) reveal(target)
    }
    if (runEvent || moved || v.run?.phase === 'run-end' || v.winner) {
      stopUplink.current?.()
      stopUplink.current = undefined
    }
    if (runEvent || v.winner || hits.length || awards.length || v.turn !== p.turn ||
        (v.run && moved) || events.some(e => e.kind === 'play' || e.kind === 'install')) {
      stopOutcome.current?.()
      stopOutcome.current = undefined
    }
    const installs = events.filter(e => e.kind === 'install')
    const own = installs.findLast(e => e.side === v.side)
    if (own?.uid && !v.prompt && !v.run && !v.winner &&
        !document.querySelector('dialog[open], .table.guided, .arena [data-hint]')) {
      const slot = document.querySelector<HTMLElement>('.arena :is(.serverrow, .rig) [data-uid="' + CSS.escape(own.uid) + '"]')
      if (slot) reveal(slot)
    }
    if (document.documentElement.classList.contains('still')) {
      positions.current.clear()
      rows.clear()
      flight.current = undefined
      return
    }
    // Finish measuring the board before any new animation invalidates layout.
    const elements = [...document.querySelectorAll<HTMLElement>('.arena [data-uid]')]
    const m = new Map(elements.map((el) => [el.dataset.uid!, flightTile(el).getBoundingClientRect()] as const))
    const handled = rows.update(elements, !rewound && !review)
    if (rewound || review) {
      positions.current = m
      return
    }
    if (start && v.run?.traversal && start.server === v.run.server && v.run.phase !== 'run-end' && !v.winner)
      stopUplink.current = animateRunStart(start)
    if (outcome && !v.winner && !hits.length && !awards.length)
      stopOutcome.current = animateRunOutcome(outcome, runCaption(outcome, p, v))
    const pending = flight.current
    const arriving = new Map(installs.map(e => [e.uid, e]))
    const landings: (() => void)[] = []
    const movements: Animation[] = []
    if (draw) stopPileFlight.current = animateDraw(draw)
    else if (trash.length) stopPileFlight.current = animateTrash(trash, p, v, positions.current)
    if (v !== p && !v.winner) {
      const surfaces = [...v.rig, ...v.servers.flatMap(s => [...s.root, ...s.ice])]
      const remaining = new Set(surfaces.map(f => f.uid))
      for (const award of awards) if (award.uid) remaining.add(award.uid)
      for (const event of trash) if (event.uid) remaining.add(event.uid)
      const departed = [...p.rig, ...p.servers.flatMap(s => [...s.root, ...s.ice])]
        .filter(f => !remaining.has(f.uid) && !m.has(f.uid))
      if (departed.length) animateDepartures(departed, positions.current, movements)
    }
    for (const el of elements) {
      const key = el.dataset.uid!,
        now = m.get(key)!,
        old = positions.current.get(key)
      if (draw?.cards.has(key)) continue
      const piece = el.closest('.cardWrap') ?? el
      const install = arriving.get(key)
      if (install && showPile && !el.closest('.hand')) {
        // The incoming Runner card can spend a decision off the mat
        // while its host or memory payment is chosen.
        const held = install.handUid && pending?.uid === install.handUid ? pending : undefined
        const hand = install.handUid ? held?.box ?? positions.current.get(install.handUid) : undefined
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
  }, [v, timeline])

  useIceMotion(v, timeline, review)
  return { timeline, rememberPlay, counters, flash, impact: damage.impact, clearFlash: () => setFlash(undefined) }
}

export function TableFlash({ motion }: { motion: ReturnType<typeof useTableMotion> }) {
  const { flash, clearFlash } = motion
  const tile = useRef<HTMLDivElement>(null)
  // Reduce motion can cancel the CSS animation without firing animationend.
  // Drop the cue so enabling motion later cannot replay an old card.
  useLayoutEffect(() => {
    const el = tile.current
    el?.addEventListener('animationcancel', clearFlash)
    return () => el?.removeEventListener('animationcancel', clearFlash)
  }, [flash])
  if (!flash) return null
  return (
    <div
      className="flash"
      data-play-id={flash.id}
      ref={tile}
      key={flash.key}
      aria-hidden="true"
      style={
        flash.from
          ? ({
              '--startX': flash.from.x + flash.from.width / 2 - innerWidth * 0.49 + 'px',
              '--startY': flash.from.y + flash.from.height / 2 - innerHeight * 0.46 + 'px',
            } as CSSProperties)
          : undefined
      }
      onAnimationEnd={clearFlash}
    >
      {flash.id && <img src={cards[flash.id].art} alt="" />}
      <strong>{flash.caption}</strong>
    </div>
  )
}

// An install or counter placement can resolve while its source is
// still on screen. Keep the name without covering the affected card.
export function fitFlash() {
  const flash = document.querySelector<HTMLElement>('.table .flash:not([data-compact])')
  if (!flash) return
  if (flash.dataset.playId && document.querySelector('.table .runTracer')) {
    flash.dataset.compact = ''
    return
  }
  for (const layer of document.querySelectorAll('.table :is(.counterCircuit, .face[data-preparing], .installBuild)')) {
    const r = layer.getBoundingClientRect()
    if (Math.abs(flash.offsetLeft - r.left - r.width / 2) < (flash.offsetWidth + r.width) / 2 &&
        Math.abs(flash.offsetTop - r.top - r.height / 2) < (flash.offsetHeight + r.height) / 2) {
      flash.dataset.compact = ''
      return
    }
  }
}
