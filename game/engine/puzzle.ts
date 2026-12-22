import { catalogKey, opaque } from './messages.ts'
import { noteInstall, noteOccurrence } from './turnHistory.ts'
import { recordAbilityUses } from './abilityIdentity.ts'
import { positionCopies } from '../puzzles/locations.ts'
import * as L from './logMessages.ts'
import { attachInstalled, installsFaceup, noteStorage } from './pieces.ts'
import { hostedCards, idOf, isCommunityPuzzle, openingClicks, openingSide, openingSerial, puzzleTurn, startsFaceup, type Puzzle, type Slot } from '../puzzles/types.ts'
import type { Side } from '../types.ts'
import { registry, type Game, type Piece } from './api.ts'

// By default, starting cards were in play on the solver's previous turn.
export const puzzleInstallSerial = (side: Side) => openingSerial({ side }) - 2

// Reconstruct a position at an action window. Nothing here is being
// installed or scored now, so setup must not fire those triggers.
export function placePuzzle(g: Game, p: Puzzle) {
  const pool = { corp: g.corp.deck.splice(0), runner: g.runner.deck.splice(0) }
  const take = (side: Side, id: string) => {
    const cards = pool[side]
    const i = cards.findIndex((f) => f.id === id)
    if (i < 0) throw Error('Missing puzzle card: ' + id)
    return cards.splice(i, 1)[0]
  }
  // Keep the first solver turn at the same serial for either opening.
  // The Runner turn before a Corp solver belongs to the preceding round.
  g.active = openingSide(p)
  g.serial = openingSerial(p)
  g.turn = Math.ceil(g.serial / 2)
  const fresh: Piece[] = []
  for (const side of ['corp', 'runner'] as const) {
    const seat = p[side]
    const pl = g[side]
    if (typeof seat.identity !== 'string') Object.assign(pl.identity.marks, seat.identity.marks)
    pl.credits = seat.credits
    pl.tags = seat.tags ?? 0
    pl.clicks = openingClicks(p, side)
    for (const zone of ['hand', 'deck', 'discard', 'scored', 'other'] as const)
      for (const slot of seat[zone] ?? []) {
        const f = take(zone === 'scored' ? 'corp' : side, idOf(slot))
        if (typeof slot !== 'string' && 'marks' in slot) Object.assign(f.marks, slot.marks)
        f.zone = zone
        f.faceup = zone === 'discard' ? startsFaceup(slot) : zone === 'scored' || zone === 'other'
        pl[zone].push(f)
      }
  }
  function install(side: Side, slot: Slot, server?: string): Piece {
    const { id, rezzed, counters, installed, marks } = typeof slot === 'string' ? { id: slot } : slot
    const f = take(side, id)
    f.zone = 'installed'
    f.installed = installed ?? puzzleInstallSerial(p.side)
    if (installed === g.serial) fresh.push(f)
    Object.assign(f.marks, marks)
    if (side === 'corp' && (rezzed ?? f.card.type === 'ice')) f.rezzed = true
    else f.faceup = installsFaceup(f)
    f.server = server
    Object.assign(f.counters, counters)
    if (side === 'runner') g.rig.push(f)
    for (const child of hostedCards(slot)) {
      const rule = registry[id].hosts
      // Cards that attach themselves (such as trojans) are installed.
      if (!rule || rule.installed) {
        attachInstalled(install(rule?.side ?? 'runner', child), f)
      } else {
        const held = take(rule.side, idOf(child))
        held.zone = 'hosted'
        held.host = f
        held.faceup = rule.face !== 'down' && startsFaceup(child)
        noteStorage(g, held)
        g[held.owner].other.push(held)
      }
    }
    return f
  }
  for (const slot of p.rig ?? []) install('runner', slot)
  let remote = 0
  for (const server of p.servers ?? []) {
    let site = g.servers.find((s) => s.id === server.id)
    if (!site) {
      const n = Number(/^remote([1-9]\d*)$/.exec(server.id)?.[1])
      if (!Number.isSafeInteger(n)) throw Error('Invalid puzzle server: ' + server.id)
      remote = Math.max(remote, n)
      site = { id: server.id, label: 'Server ' + n, ice: [], root: [] }
      g.servers.push(site)
    }
    for (const zone of ['ice', 'root'] as const)
      for (const slot of server[zone] ?? []) site[zone].push(install('corp', slot, site.id))
  }
  if (pool.corp.length || pool.runner.length) throw Error('Unexpected cards in puzzle inventory')
  // The board already contains these installations. Count them for
  // first-occurrence rules without paying costs or firing reactions.
  for (const card of fresh) {
    noteInstall(g, card)
    noteOccurrence(g, 'install', card)
  }
  for (const [k, n] of Object.entries(p.flags ?? {})) g.flags[k] = Math.max(g.flags[k] ?? n, n)
  if (p.abilitiesUsed?.length) {
    const copies = positionCopies<Piece>({
      corp: g.corp, runner: g.runner, servers: g.servers, rig: g.rig.filter(card => !card.host),
    }, card => g.hosted(card))
    recordAbilityUses(g.flags, p.abilitiesUsed.map(use => {
      const card = copies.get(use.copy)
      if (!card) throw Error('Missing puzzle ability source: ' + use.copy)
      return { ...use, copy: card.uid }
    }))
  }
  // The log assumes the solver opens unless a turn marker says otherwise.
  if (g.active !== p.side) g.log(L.turn(g.turn, g.active))
  // Treat player titles as text, even when they resemble a translation key.
  const title = isCommunityPuzzle(p.id) || p.title.startsWith('@') || p.title.includes('{')
    ? L.msg('{0}', opaque(p.title)) : L.msg(catalogKey(p.title))
  g.log(L.event(L.msg('Puzzle'), title))
  return remote
}

export class Objective {
  readonly id: string
  readonly side: Side
  readonly target: Puzzle['target']
  readonly turns?: number
  private count = 0

  constructor(p: Pick<Puzzle, 'id' | 'side' | 'target' | 'turns'>) {
    this.id = p.id
    this.side = p.side
    this.target = p.target
    this.turns = p.turns
  }

  expires(active: Side, turn: number) {
    return active === this.side && puzzleTurn({ active, turn }, this.side) >= (this.turns ?? 1)
  }

  get progress() {
    const goal = 'count' in this.target ? this.target.count ?? 1 : 1
    return goal > 1 ? Math.min(this.count, goal) : undefined
  }

  collected(side: Side, id: string, from?: string) {
    const t = this.target
    if (t.kind !== 'score' && t.kind !== 'steal') return false
    if (side !== this.side || t.kind !== (side === 'corp' ? 'score' : 'steal')) return false
    if ((t.card && t.card !== id) || (t.server && from !== t.server)) return false
    return ++this.count >= (t.count ?? 1)
  }

  trashed(batch: ReadonlyMap<Piece, Side | 'game'>) {
    const { side, target } = this
    if (target.kind !== 'trash') return false
    for (const [card, actor] of batch) {
      if (actor !== side || card.owner === side || !card.marks.fromInstalled) continue
      if (!target.card || target.card === card.id) this.count++
    }
    return this.count >= (target.count ?? 1)
  }

  accepts(condition: import('../outcomes.ts').WinCondition) {
    return condition === 'puzzleSolved' || condition === this.target.kind
  }
}
