import * as L from './logMessages.ts'
import { installsFaceup } from './pieces.ts'
import type { MissionId, MissionSetup, MissionView, Side } from '../types.ts'
import type { Game, Piece, Site } from './api.ts'
import { goal, receiptRoute } from '../story/setup.ts'
import { central, centralIds } from './state.ts'

// Scenario placement happens after the shuffle, before the deal. A custom
// deck may lack a requested card. Never inject cards or duplicate copies.
export function prepare(g: Game, side: Side, setup: MissionSetup): number {
  const pl = g[side]
  const take = (id: string) => {
    const i = pl.deck.findIndex((p) => p.id === id)
    return i < 0 ? undefined : pl.deck.splice(i, 1)[0]
  }
  let highest = 0
  if (side === 'corp') {
    for (const spec of setup.servers ?? []) {
      let site = g.servers.find((s) => s.id === spec.id)
      if (!site) {
        const n = Number(/^remote([1-9]\d*)$/.exec(spec.id)?.[1])
        if (!Number.isSafeInteger(n)) throw Error('Unknown scenario server: ' + spec.id)
        site = { id: spec.id, label: 'Server ' + n, ice: [], root: [] }
        g.servers.push(site)
        highest = Math.max(highest, n)
      }
      for (const slot of ['ice', 'root'] as const) {
        for (const id of spec[slot] ?? []) {
          const p = take(id)
          if (!p) continue
          p.server = site.id
          p.zone = 'installed'
          p.installed = 0
          if (slot === 'ice' && setup.corp?.readyIce === site.id &&
              (setup.corp.readyIceIndex === undefined || setup.corp.readyIceIndex === site.ice.length))
            p.rezzed = true
          else p.faceup = installsFaceup(p)
          site[slot].push(p)
        }
      }
    }
  } else {
    for (const id of setup.rig ?? []) {
      const p = take(id)
      if (!p) continue
      p.zone = 'installed'
      p.installed = 0
      p.faceup = true
      if (setup.rigPower?.[id]) p.counters.power = setup.rigPower[id]
      g.rig.push(p)
    }
  }
  const preset = setup[side]
  pl.credits = preset?.credits ?? pl.credits
  for (const id of preset?.discard ?? []) {
    const p = take(id)
    if (p) g.move(p, 'discard')
  }
  const deal = (preset?.hand ?? []).map(take).filter((p): p is Piece => !!p)
  pl.deck.unshift(...deal)
  return highest
}

// Conditions count actual game events, not the currently visible contents
// of score areas, action labels or message logs. Only public totals and
// server IDs leave this module. Ordinary games allocate no mission state.
export class Mission {
  readonly id: MissionId
  private visits = new Set<string>()
  private breaches = 0
  private round = -1
  private hqTurn = -1
  private turns = 0
  private tags = 0
  private scores = 0
  private archiveSize?: number
  private pending = 0

  constructor(id: MissionId) {
    this.id = id
  }

  private breachLoss(g: Game): never {
    const site = g.servers.find(s => s.id === this.protectedSite())!
    g.finish('runner', 'missionBreach', L.text('{server} breached {n} times', { server: L.server(site), n: goal.breaches }))
  }

  // Scoring and tags may generate reactions (including further breaches).
  // Defer scenario results until the outermost instruction has resolved.
  begin() {
    this.pending++
  }
  resolve(g: Game) {
    this.pending--
    this.check(g)
  }
  tagged(n: number) {
    this.tags += n
  }
  scored(source: Site | undefined) {
    if (this.id === 'fraud') this.scores++
    if (!source || central(source.id)) return
    if (this.id === 'line' && source.ice.length) this.scores++
    if (this.id === 'ballots') this.visits.add(source.id)
  }
  collected(server: string | undefined) {
    if (this.id === 'envelopes' && server && !central(server)) this.visits.add(server)
  }
  breached(g: Game, server: string, archiveSize: number) {
    switch (this.id) {
      case 'receipt':
        if (server === receiptRoute[this.breaches]) this.breaches++
        break
      case 'terms':
        if (server === 'rd' && this.round !== g.turn) {
          this.round = g.turn
          this.breaches++
        }
        break
      case 'license':
        if (server === 'hq' && g.active === 'runner') this.hqTurn = g.serial
        break
      case 'vault':
      case 'clinic':
      case 'seal':
        if (server === this.protectedSite()) this.breaches++
        break
      case 'photo':
        if (server === 'archives' && archiveSize >= goal.photo) this.archiveSize = archiveSize
        break
      case 'renew':
        if (central(server)) this.visits.add(server)
        break
    }
  }
  private protectedSite() {
    return this.id === 'vault' ? 'hq' : this.id === 'clinic' ? 'rd' : 'archives'
  }
  check(g: Game, endTurn?: Side) {
    if (this.pending) return
    const won = (s: Side) => g.finish(s, 'missionComplete')
    switch (this.id) {
      case 'theft':
        if (g.runner.points > 0) won('runner')
        break
      case 'receipt':
        if (this.breaches >= receiptRoute.length) won('runner')
        break
      case 'terms':
        if (this.breaches >= goal.terms) won('runner')
        break
      case 'license':
        if (
          endTurn === 'runner' &&
          this.hqTurn === g.serial &&
          g.runner.points >= goal.license &&
          !g.runner.tags
        )
          won('runner')
        break
      case 'line':
        if (this.scores) won('corp')
        break
      case 'vault':
      case 'clinic':
      case 'seal':
        if (this.breaches >= goal.breaches) this.breachLoss(g)
        if (this.id === 'seal') {
          if (g.corp.points >= goal.seal) won('corp')
          if (endTurn === 'corp' && g.turn >= goal.sealTurns)
            g.finish('runner', 'missionDeadline')
        } else if (endTurn === 'runner' && ++this.turns >= goal.defense) won('corp')
        break
      case 'photo':
        if (this.archiveSize !== undefined) won('runner')
        break
      case 'fraud':
        if (this.tags >= goal.fraud && this.scores) won('corp')
        break
      case 'envelopes':
        if (this.visits.size >= goal.envelopes) won('runner')
        break
      case 'ballots':
        if (this.visits.size >= goal.ballots) won('corp')
        break
      case 'renew':
        if (this.visits.size === centralIds.length && g.runner.points >= goal.renew) won('runner')
        if (endTurn === 'runner' && g.turn >= goal.renewTurns)
          g.finish('corp', 'missionDeadline')
        break
    }
  }
  view(g: Game): MissionView {
    const id = this.id
    const state = (progress: number[], targets: string[] = []): MissionView => ({ id, progress, targets })
    const remotes = () =>
      g.servers
        .filter((s) => !central(s.id) && !this.visits.has(s.id) && (id !== 'envelopes' || s.root.length))
        .map((s) => s.id)
    switch (id) {
      case 'theft':
        return state([g.runner.points])
      case 'receipt':
        return state([this.breaches], receiptRoute.slice(this.breaches, this.breaches + 1))
      case 'terms':
        return state([this.breaches, +(this.round === g.turn)], this.round === g.turn ? [] : ['rd'])
      case 'license':
        return state(
          [g.runner.points, +(this.hqTurn === g.serial), g.runner.tags],
          this.hqTurn === g.serial ? [] : ['hq'],
        )
      case 'line':
        return state([this.scores], remotes())
      case 'vault':
      case 'clinic':
        return state([this.turns, this.breaches], [this.protectedSite()])
      case 'photo':
        return state([this.archiveSize ?? g.corp.discard.length], ['archives'])
      case 'fraud':
        return state([this.tags, this.scores])
      case 'envelopes':
      case 'ballots':
        return state([this.visits.size], remotes())
      case 'renew':
        return state(
          [...centralIds.map((s) => +this.visits.has(s)), g.runner.points],
          centralIds.filter((s) => !this.visits.has(s)),
        )
      case 'seal':
        return state([g.corp.points, this.breaches], ['archives'])
    }
  }
}
