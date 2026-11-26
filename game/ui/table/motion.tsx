import { duration } from '../animationSpeed.ts'
import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import type { View, Action } from '../../types.ts'
import { sides, type Snapshot } from '../../protocol.ts'
import { parseLog } from './logText.ts'
import { newEvents } from '../../logEvents.ts'
import { cards } from '../../catalog.ts'
import { title } from '../shared.tsx'
import { cue } from '../audio.ts'
import { capitalize, faceArt } from './presentation.ts'
import { damageEvents } from './damageEvents.ts'
import { useDamageCue } from './DamageFeedback.tsx'
import { reveal } from './focus.ts'
import { animateDepartures } from './changeMotion.ts'

// A click and its resulting frame arrive separately. Preserve the originating
// card rectangle across both steps so installs can fly from their actual seat.
export function useTableMotion(snap: Snapshot, review: boolean) {
  const { view: v, brief: b } = snap
  const our = v[v.side]
  const flight = useRef<{ uid: string; id: string; box: DOMRect } | undefined>(undefined)
  const prev = useRef<View>(v),
    positions = useRef(new Map<string, DOMRect>())
  const timeline = b.id + '/' + b.branch + '/' + v.side + '/' + review
  const branch = useRef(timeline)
  const damage = useDamageCue()
  const finished = useRef(!!b.winner)
  const [flash, setFlash] = useState<{ id?: string; caption: string; key: number; from?: DOMRect }>()
  function rememberPlay(a?: Action) {
    if (a?.kind === 'play' && a.card && a.id && positions.current.has(a.card)) {
      flight.current = { uid: a.card, id: a.id, box: positions.current.get(a.card)! }
    } else if (v.phase === 'action') flight.current = undefined
  }

  useLayoutEffect(() => {
    const p = prev.current
    const rewound = branch.current !== timeline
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
      const hits = review || finished.current ? [] : damageEvents(p, v)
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
            : sides.some((s) => p[s].points !== v[s].points)
            ? 'score'
            : !p.run && v.run
            ? 'run'
            : v.focus?.id !== p.focus?.id && v.focus?.id
            ? 'reveal'
            : 'play',
        )
      if (!review && !hits.length && !v.winner && !document.documentElement.classList.contains('still')) {
        const scored = sides.find((s) => v[s].points > p[s].points)
        if (scored) {
          const score = newEvents(p, v).findLast(line => /^(corp scores|runner steals) /i.test(line) &&
            line.toLowerCase().startsWith(scored))
          setFlash({
            key: b.revision,
            id: score ? parseLog(score).parts.find(part => part.id)?.id : undefined,
            caption: capitalize(scored) + ' · +' + (v[scored].points - p[scored].points) + ' AP',
          })
        } else if (v.run?.phase === 'encounter-ice' && p.run?.phase !== 'encounter-ice') {
          const ice = v.servers.flatMap((s) => s.ice).find((q) => q.uid === v.run?.ice)
          if (ice?.id) setFlash({ key: b.revision, id: ice.id, caption: 'Encounter · ' + title(ice) })
        } else {
          const play = newEvents(p, v).findLast(line => /^(corp|runner) plays /i.test(line))
          const played = play && parseLog(play).parts.find(part => part.id)
          const pending = flight.current
          if (
            pending && played && played.id === pending.id &&
            !our.hand.some((f) => f.uid === pending.uid) &&
            ['event', 'operation'].includes(cards[pending.id].type)
          ) {
            setFlash({ key: b.revision, id: pending.id, caption: cards[pending.id].title, from: pending.box })
            flight.current = undefined
          } else if (played && played.id) setFlash({ key: b.revision, id: played.id, caption: played.text })
          else if (!v.run && p.run) setFlash({ key: b.revision, caption: 'Run ends' })
          else if (v.active !== p.active)
            setFlash({ key: b.revision, caption: capitalize(v.active) + ' turn' })
        }
      }
      prev.current = v
      finished.current = !!b.winner
    }
    if (v.run && (rewound || v === p || v.run.ice !== p.run?.ice || v.run.server !== p.run?.server)) {
      const target =
        document.querySelector<HTMLElement>('.icebank .encounter') ??
        document.querySelector<HTMLElement>('.site.invasion .roots')
      if (target) reveal(target)
    }
    if (document.documentElement.classList.contains('still')) {
      positions.current.clear()
      flight.current = undefined
      return
    }
    // Finish measuring the board before any new animation invalidates layout.
    const elements = [...document.querySelectorAll<HTMLElement>('.arena [data-uid]')]
    const m = new Map(elements.map((el) => [el.dataset.uid!, el.getBoundingClientRect()] as const))
    if (rewound || review) {
      positions.current = m
      return
    }
    const pending = flight.current
    const installed =
      pending && !our.hand.some((f) => f.uid === pending.uid)
        ? [...v.rig, ...v.servers.flatMap((s) => [...s.ice, ...s.root])].find(
            (f) => f.id === pending.id && (!positions.current.has(f.uid) || f.uid === pending.uid),
          )
        : undefined
    const movements: Animation[] = []
    if (v !== p && !v.winner) {
      const surfaces = [...v.rig, ...v.servers.flatMap(s => [...s.root, ...s.ice])]
      const remaining = new Set(surfaces.map(f => f.uid))
      const departed = [...p.rig, ...p.servers.flatMap(s => [...s.root, ...s.ice])]
        .filter(f => !remaining.has(f.uid) && !m.has(f.uid))
      if (departed.length) animateDepartures(departed, positions.current, movements)
    }
    for (const el of elements) {
      const key = el.dataset.uid!,
        now = m.get(key)!,
        old = positions.current.get(key)
      const piece = el.closest('.cardWrap') ?? el
      if (pending && installed?.uid === key) {
        flight.current = undefined
        const tile = document.createElement('img')
        tile.src = faceArt(installed)!
        tile.className = 'flyingCard'
        tile.setAttribute('aria-hidden', 'true')
        const ice = el.closest('.icebank')
        const width = ice ? now.height : now.width
        tile.style.width = width + 'px'
        document.querySelector('.table')!.append(tile)
        const at = (r: DOMRect) =>
          'translate(' +
          (r.left + r.width / 2) +
          'px, ' +
          (r.top + r.height / 2) +
          'px) translate(-50%, -50%) '
        const fly = tile.animate(
          [
            { transform: at(pending.box) + 'scale(' + pending.box.width / width + ') rotate(-4deg)' },
            { transform: at(now) + 'rotate(' + (ice ? 90 : 0) + 'deg)' },
          ],
          { duration: duration(380), easing: 'cubic-bezier(.23,.67,.25,1)' },
        )
        fly.onfinish = fly.oncancel = () => tile.remove()
        movements.push(fly, piece.animate([{ opacity: 0 }, { offset: 0.72, opacity: 0 }, { opacity: 1 }], duration(380)))
        continue
      }
      if (old && Math.hypot(old.x - now.x, old.y - now.y) > 65)
        movements.push(piece.animate(
          [
            { translate: old.x - now.x + 'px ' + (old.y - now.y) + 'px', scale: 1.1 },
            { translate: '0 0' },
          ],
          { duration: duration(410), easing: 'cubic-bezier(.16,.7,.21,1)' },
        ))
      if (!old)
        movements.push(piece.animate(
          [
            { opacity: 0, translate: el.closest('.hand') ? '60px 45px' : '0 -24px' },
            { opacity: 1, translate: '0' },
          ],
          { duration: duration(325), easing: 'ease-out' },
        ))
    }
    positions.current = m
    // A new decision can arrive mid-flight. Remove old offsets before
    // measuring again or each rapid hit can push surviving cards farther away.
    return () => movements.forEach(move => move.cancel())
  }, [v, timeline])

  return { rememberPlay, flash, impact: damage.impact, clearFlash: () => setFlash(undefined) }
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
