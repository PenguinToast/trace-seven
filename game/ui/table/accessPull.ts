import type { BoardEvent, View } from '../../types.ts'
import type { Artwork } from '../cards/artwork.ts'
import type { HandSlot } from './handOrigins.ts'
import { accessLoss, accessRoot, consecutive, runnerAccess, staysAtSource, type Pull } from './accessHistory.ts'
import { fanSpace, handSlots, paintFan, returnCards, sourceSlot, type Borrowed } from './accessFan.ts'
import { coversEvents, eventCursor } from '../../engine/eventWindow.ts'
import { asideAccess } from './asideAccess.ts'
import { onMotionEnd, startTogether, trackFlight } from './motionLifecycle.ts'
import { midX, midY, previousFace } from './motionElements.ts'

export type AccessDeparture = { event: BoardEvent; slot: HandSlot }

// A press on a concealed answer reveals it; it must never pay for the
// card under the pointer. Keep unrelated board controls and dialogs live.
function conceal(table: HTMLElement, settle: () => void) {
  table.dataset.accessTurn = ''
  const guard = new AbortController(), options = { capture: true, signal: guard.signal }
  function skip(e: Event) {
    const target = e.target
    if (!(target instanceof Element) || target.closest('dialog,input,textarea,select,[contenteditable]')) return
    if (e instanceof KeyboardEvent) {
      if (e.ctrlKey || e.metaKey || e.altKey || e.repeat) return
      if (e.key === 'Tab' || e.key === 'Escape') { settle(); return }
      if (e.key !== 'Enter' && e.key !== ' ' && !/^[0-9]$/.test(e.key)) return
    } else if (!target.closest('.task[data-accessing], [data-access-slot]')) return
    e.preventDefault()
    e.stopImmediatePropagation()
    settle()
  }
  window.addEventListener('keydown', skip, options)
  window.addEventListener('click', skip, options)
  return () => { guard.abort(); delete table.dataset.accessTurn }
}

export class AccessPull {
  private cards: Borrowed[] = []
  private table?: HTMLElement
  private display?: ReturnType<typeof paintFan>
  private markers: HTMLElement[] = []
  private stop?: () => void
  private flight?: { view: View; refit: boolean }
  private reveal?: () => void
  private returns?: () => void
  private pending = 0
  private previous?: View
  private active?: View
  private fresh = false
  private art?: Artwork
  private framing?: AbortController
  outgoing?: HandSlot
  private pace = 1

  paceFor(view: View) { return this.active?.focus?.uid === view.focus?.uid && this.active ? this.pace : undefined }

  private clearPaint() {
    cancelAnimationFrame(this.pending)
    this.pending = 0
    this.flight = undefined
    this.stop?.()
    this.stop = undefined
    this.reveal?.()
    this.reveal = undefined
    this.display?.batch.layer.remove()
    this.display = undefined
    this.markers.splice(0).forEach(slot => delete slot.dataset.accessSlot)
    if (this.table) {
      delete this.table.dataset.accessCompact
      delete this.table.dataset.accessFan
      this.table.style.removeProperty('--access-earlier')
    }
    this.framing?.abort()
  }

  reset() {
    this.clearPaint()
    this.returns?.()
    this.returns = undefined
    this.cards = []
    this.outgoing = this.active = this.previous = this.art = this.table = undefined
    this.fresh = false
  }

  advance(table: HTMLElement, before: View, v: View, events: BoardEvent[], art: Artwork, reduce: boolean) {
    this.outgoing = undefined
    if (this.cards.length && before.eventCount !== undefined && !coversEvents(v, eventCursor(before))) {
      this.reset()
      before = v
    }
    const current = runnerAccess(v), last = this.cards.at(-1)
    if (!current && !last) return
    this.table = table
    if (current && last && current.ref === last.card.ref && current.id === last.card.id) {
      last.card = current
      this.active = v
      return
    }
    const gone = last && accessLoss(last.card, before, events, v)
    const hold = gone?.kind === 'steal' && last?.tuck ? this.display?.batch.layer : undefined
    this.outgoing = reduce ? undefined : this.display?.sample()
    const departure = gone && this.outgoing && { event: gone, slot: this.outgoing }
    if (last?.at && this.outgoing) {
      const { box, width, angle } = this.outgoing
      last.at = { x: midX(box), y: midY(box), width, angle }
    }
    this.clearPaint()
    this.returns?.()
    this.returns = undefined
    this.previous = before
    this.active = current ? v : undefined
    this.art = undefined
    const next = last && current && consecutive(last.card, current, v, events)
    if (gone && last) {
      this.cards.pop()
      // hqOrder removes the taken slot before fitting the next access.
      if (last.slot !== undefined) for (const c of this.cards)
        if (c.slot !== undefined && c.slot > last.slot) c.slot--
    }
    this.cards = this.cards.filter(c => staysAtSource(c.card, before, v, events, gone && last?.card))
    if (current) {
      if (!next) this.cards = []
      this.cards.push({ card: current })
      this.pace = (asideAccess(v)?.index ?? current.index) > 1 ? .70 : 1
      this.fresh = before !== v && !reduce
    } else if (!v.accessing && !v.priorAccess) {
      if (this.cards.length && !reduce && !v.winner && !events.some(e => e.kind === 'run' && e.start))
        this.returns = returnCards(table, this.cards, art, events.some(e => e.kind === 'steal'), hold)
      this.cards = []
    }
    return departure
  }

  // The HQ fit can change in a second layout pass. Coalesce those reads
  // before takeoff. A resize or language change only redraws the resting fan.
  fit(art: Artwork, reduce: boolean, choice?: { known: boolean; box?: DOMRect }) {
    const table = this.table, view = this.active
    if (!table || !view || !this.cards.length) return
    // An opponent hand ResizeObserver can report a second fit just
    // after takeoff. Finish this pull before rechecking the resting fan.
    if (!reduce && this.flight?.view === view && this.art === art) {
      this.flight.refit = true
      return
    }
    const current = this.cards.at(-1)!.card
    const old = accessRoot(this.previous?.servers.find(s => s.id === current.from), current.focus.uid)
    const known = !!(choice?.known || current.focus.rezzed || old?.id || old?.seenId)
    const motion = this.fresh && !reduce
    this.clearPaint()
    this.art = art
    this.mark(table, view, current)
    const show = (animate: boolean) => {
      this.pending = 0
      this.fresh = false
      const space = fanSpace(table, this.cards.length), { stage, layout } = space
      const compact = layout.mode === 'compact'
      if (compact) {
        table.dataset.accessCompact = ''
        for (const c of this.cards) c.at = c.tuck = undefined
        if (this.cards.length > 2 && this.cards.at(-2)?.card.index === view.priorAccess?.index) {
          const image = previousFace('corp', this.cards.at(-3)!.card.focus, art)
          if (image instanceof HTMLImageElement) table.style.setProperty('--access-earlier', 'url("' + image.src + '")')
        }
      } else table.dataset.accessFan = layout.mode
      if (!animate) { this.reveal?.(); this.reveal = undefined }
      if (compact && !animate) return
      const display = this.display = paintFan(table, this.cards, space, art,
        { motion: animate, known, choice: choice?.box, pace: this.pace })
      if (!animate) return
      const { batch, edge } = display
      if (this.reveal && edge) {
        const release = this.reveal
        onMotionEnd(edge, () => {
          if (this.reveal === release) { release(); this.reveal = undefined }
        })
      }
      startTogether(batch.moves)
      this.flight = { view, refit: false }
      this.stop = trackFlight(batch.moves, () => {
        const refit = this.flight?.refit
        this.flight = undefined
        this.reveal?.()
        this.reveal = undefined
        if (compact) { batch.layer.remove(); this.display = undefined }
        if (refit) reframe()
      }, [stage], { input: 'keep' })
    }
    const reframe = () => {
      this.flight = undefined
      if (this.art) { this.fresh = false; this.fit(this.art, reduce, choice) }
    }
    this.framing = new AbortController()
    window.addEventListener('resize', reframe, { signal: this.framing.signal })
    if (!motion) show(false)
    else {
      if (!known) this.reveal = conceal(table, reframe)
      this.pending = requestAnimationFrame(() => show(!document.documentElement.classList.contains('still')))
    }
  }

  private mark(table: HTMLElement, view: View, current: Pull) {
    const hand = this.cards.some(c => c.card.zone === 'hand') ? handSlots(table) : []
    const active = sourceSlot(table, current)
    for (const c of this.cards) {
      let slot = c.card === current ? active : c.card.zone === 'installed' ? sourceSlot(table, c.card) : undefined
      if (c.card.zone === 'hand') {
        if (c.card !== current) {
          // A new reveal can rename every earlier handle. Require the
          // projection to still disclose this printing at its fitted slot.
          slot = hand.find(e => Number(e.dataset.hqPull) === c.card.index)
          if (slot === active || !view.corp.hand.some(f => f.uid === slot?.dataset.opponentUid && f.id === c.card.id)) slot = undefined
        }
        const i = slot ? hand.indexOf(slot) : -1
        c.slot = i >= 0 ? i : undefined
      }
      // A shared tab anchors the flight but cannot stand in for a single printing.
      if (slot && !slot.classList.contains('hostTab')) {
        slot.dataset.accessSlot = String(c.card.index)
        this.markers.push(slot)
      }
    }
  }
}
