import * as L from './logMessages.ts'
import { installsFaceup } from './pieces.ts'
import type { MissionId, MissionSetup, MissionView, Side } from '../types.ts'
import type { Game, Piece, Site } from './api.ts'
import { goal, receiptRoute } from '../story/setup.ts'
import { nativeOutcomes } from './native.ts'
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

// Protocol with outcomes/mission.rs. Pass the same thresholds as the
// chapter setup and the progress display. Site names stay in the worker.
const missions: Record<MissionId, [id: number, target: number, deadline?: number]> = {
  theft: [1, 0], receipt: [2, receiptRoute.length], terms: [3, goal.terms],
  license: [4, goal.license], line: [5, 1], vault: [6, goal.defense], clinic: [7, goal.defense],
  photo: [8, goal.photo], fraud: [9, goal.fraud], envelopes: [10, goal.envelopes],
  ballots: [11, goal.ballots], renew: [12, goal.renew, goal.renewTurns], seal: [13, goal.seal, goal.sealTurns],
}
const events = { score: 1, collect: 2, breach: 3, tag: 4, check: 5 }
const missionWords = nativeOutcomes && new Float64Array(25)
type MissionEvent = { g?: Game; server?: string; amount?: number; endTurn?: Side }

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

  private update(event: keyof typeof events, { g, server, amount = 0, endTurn }: MissionEvent) {
    const [id, target, deadline] = missions[this.id]
    const w = missionWords!
    w[0] = id
    w[1] = events[event]
    w[2] = !server ? 0 : server === 'hq' ? 1 : server === 'rd' ? 2 : server === 'archives' ? 3 : 4
    w[3] = amount
    w[4] = g?.turn ?? 0
    w[5] = g?.serial ?? 0
    w[6] = g?.active === 'runner' ? 2 : 1
    w[7] = endTurn === 'runner' ? 2 : endTurn ? 1 : 0
    w[8] = g?.runner.points ?? 0
    w[9] = g?.runner.tags ?? 0
    w[10] = g?.corp.points ?? 0
    w[11] = this.visits.size
    w[12] = this.pending
    w[13] = target
    w[14] = deadline ?? 0
    w[15] = goal.breaches
    w[16] = centralIds.length
    w[17] = +(server === receiptRoute[this.breaches])
    w[18] = this.breaches
    w[19] = this.round
    w[20] = this.hqTurn
    w[21] = this.turns
    w[22] = this.tags
    w[23] = this.scores
    w[24] = this.archiveSize ?? -1
    if (nativeOutcomes!(2, w, w.length)) throw Error('Invalid story event')
    if (w[1] && server) this.visits.add(server)
    this.breaches = w[18]
    this.round = w[19]
    this.hqTurn = w[20]
    this.turns = w[21]
    this.tags = w[22]
    this.scores = w[23]
    this.archiveSize = w[24] < 0 ? undefined : w[24]
    if (!g) return
    switch (w[0]) {
      case 1: return g.finish('corp', 'missionComplete')
      case 2: return g.finish('runner', 'missionComplete')
      case 3: return this.breachLoss(g)
      case 4: return g.finish('corp', 'missionDeadline')
      case 5: return g.finish('runner', 'missionDeadline')
    }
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
    if (nativeOutcomes) return this.update('tag', { amount: n })
    this.tags += n
  }
  scored(source: Site | undefined) {
    if (nativeOutcomes) return this.update('score', { server: source?.id, amount: source?.ice.length })
    if (this.id === 'fraud') this.scores++
    if (!source || central(source.id)) return
    if (this.id === 'line' && source.ice.length) this.scores++
    if (this.id === 'ballots') this.visits.add(source.id)
  }
  collected(server: string | undefined) {
    if (nativeOutcomes) return this.update('collect', { server })
    if (this.id === 'envelopes' && server && !central(server)) this.visits.add(server)
  }
  breached(g: Game, server: string, archiveSize: number) {
    if (nativeOutcomes) return this.update('breach', { g, server, amount: archiveSize })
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
    if (nativeOutcomes) return this.update('check', { g, endTurn })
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
