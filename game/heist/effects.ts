import type { Interruption } from '../engine/interruption.ts'
import { mechanic } from '../engine/effects.ts'
import * as L from '../engine/logMessages.ts'
import { ruleOrigin } from '../engine/logOrigin.ts'
import { central } from '../engine/state.ts'
import { cardName, joinMessages, msg } from '../engine/messages.ts'
import type { Side } from '../types.ts'
import type { Flow, Game, ModifierObserver, Piece } from '../engine/api.ts'
import { cards } from '../catalog.ts'
import { systemId } from './physical.ts'
import { systemSpent } from './systemLimits.ts'
import type { Match } from '../engine/match.ts'
import type { Heist } from './model.ts'
import { raidCorpGoal, raceRaid } from './timing.ts'
import { gridShift, gridStrength } from './routes.ts'
import { iceName } from './plans.ts'
import {
  afterimageAccess, backupCards, capacitorCredits, capacitorLimit, centralCredits, control, expressCredits,
  havenCards, havenCredits, perimeterCredits, probeCredits, probeRefund, salvageDiscount,
  slipstreamCredits, slipstreamPayout, systems, workbenchCredits, type Control, type System,
} from './systems.ts'

type Timing = 'ordinal' | 'once'

export type SystemView = Control & {
  used: System[]
  probe?: { id: string; installed: boolean; live: boolean }
  expressServer?: string
  repeatTargets?: string[]
  endCredits?: Partial<Record<System, number>>
}

function payout(g: Game, key: System) {
  if (key === 'switchboard') return Number(!g.flags['breach:hq'])
  if (key === 'index') return Number(!g.flags['breach:rd'])
  if (key === 'crosslink') return g.flags['breach:archives'] ? 0 : 2
  if (key === 'haven') return g.runner.hand.length < 3 ? havenCredits : 0
  if (key === 'slipstream') return g.flags.success ? 0 : slipstreamPayout
  if (key === 'salvage') return g.servers.filter(s => !central(s.id) && s.root.length).length
}

export class Effects {
  private readonly acquired: Control
  private pieces?: Map<string, Piece>
  private board?: Pick<Match, 'activeCorpInstall'>
  bind(pieces: Map<string, Piece>, board: Pick<Match, 'activeCorpInstall'>) {
    this.pieces = pieces
    this.board = board
  }
  // The scenario starts these cards in play. Their text follows the
  // physical piece, so a trash, bounce, derez or reinstall works normally.
  private get active(): Control {
    const pieces = this.pieces
    if (!pieces) return this.acquired
    return {
      runner: this.acquired.runner.filter(id => {
        const p = pieces.get(systemId(id, 'hardware'))
        return p?.zone === 'installed' && p.faceup
      }),
      corp: this.acquired.corp.filter(id => {
        const p = pieces.get(systemId(id, 'upgrade'))
        return p && this.board!.activeCorpInstall(p)
      }),
    }
  }
  private readonly host?: string
  private readonly shorterRace: boolean
  private readonly grid?: ReturnType<typeof gridShift>
  constructor(h: Heist, host?: string) {
    this.acquired = control(h)
    this.shorterRace = raceRaid(h)
    if (h.job === 'hq') this.grid = gridShift(h)
    if (this.active.runner.includes('probe')) this.host = host
  }
  get trashDiscount() { return this.active.runner.includes('salvage') ? systems.salvage.name : undefined }

  mod(key: string, target?: Piece, contribute?: ModifierObserver) {
    const { runner, corp } = this.active
    if (key === 'goal' && this.shorterRace && target?.owner === 'corp') return raidCorpGoal - 7
    if (key === 'handSize' && target?.owner === 'runner' && runner.includes('haven')) {
      const source = this.pieces?.get(systemId('haven', 'hardware'))
      if (source) contribute?.(source, 2)
      return 2
    }
    if (key === 'rezCost' && target?.card.type === 'ice' && corp.includes('capacitor'))
      return this.bonus(target, 'capacitor', 'upgrade', -1, contribute)
    if (key === 'strength' && target) {
      if (runner.includes('voltage') && target.card.subtypes.includes('icebreaker'))
        return this.bonus(target, 'voltage', 'hardware', 2, contribute)
      if (target.card.type !== 'ice') return 0
      let total = 0
      // The grid shift lasts for the whole finale, independently of any
      // upgrade. Both effects apply if an ice has both printed subtypes.
      if (this.grid) for (const type of [this.grid.boosted, this.grid.cut]) {
        if (!target.card.subtypes.includes(type)) continue
        const amount = type === this.grid.boosted ? gridStrength : -gridStrength
        contribute?.(target, amount, joinMessages([msg('Finale'), msg(iceName(type))]))
        total += amount
      }
      if (corp.includes('voltage')) total += this.bonus(target, 'voltage', 'upgrade', 1, contribute)
      if (corp.includes('perimeter') && target.server && !central(target.server))
        total += this.bonus(target, 'perimeter', 'upgrade', 2, contribute)
      return total
    }
    if (key === 'trashCost' && this.trashDiscount) return -salvageDiscount
    if (key === 'advancement' && target?.server === 'remote1' && corp.includes('express'))
      return this.bonus(target, 'express', 'upgrade', -1, contribute)
    return 0
  }

  private bonus(target: Piece, system: System, form: 'hardware' | 'upgrade', amount: number, contribute?: ModifierObserver) {
    if (contribute) {
      const id = systemId(system, form)
      const source = this.pieces?.get(id)
      if (source) contribute(source, amount)
      else contribute(target, amount, cardName(cards[id])) // Earlier raids have no physical system card.
    }
    return amount
  }

  // A first or second occurrence still passes while a system is offline.
  // A once-per-turn bonus only spends its use when it actually fires.
  private claim(g: Game, side: Side, key: System, timing: Timing) {
    if (!this.acquired[side].includes(key) || systemSpent(g, side, key)) return false
    const active = this.active[side].includes(key)
    if (active || timing === 'ordinal') g.flags['system:' + key] = 1
    return active
  }
  private announce(g: Match, side: Side, key: System, message: L.Message) {
    const id = systemId(key, side === 'runner' ? 'hardware' : 'upgrade')
    const piece = this.pieces?.get(id)
    const cause = piece ? g.resources.originOf(piece) : ruleOrigin('heist-' + key)
    return g.effect('system', L.source(cards[id], message), cause)
  }
  private rewardCorp(g: Match, key: System, credits: number) {
    const at = this.announce(g, 'corp', key, L.gain('corp', credits))
    g.gain('corp', credits, systems[key].name, { at, activation: 'system' })
  }
  private trigger(g: Match, key: System, timing: Timing, message: L.Message) {
    if (!this.claim(g, 'runner', key, timing)) return false
    return this.announce(g, 'runner', key, message)
  }
  private reward(g: Match, key: System, timing: Timing, credits: number, message = L.gain('runner', credits)) {
    const entry = this.trigger(g, key, timing, message)
    if (!entry) return false
    g.gain('runner', credits, systems[key].name, { at: entry, activation: 'system' })
    return entry
  }
  runStart(g: Match) {
    const r = g.run!
    if (g.flags.runs === 2 && this.claim(g, 'corp', 'afterimage', 'ordinal'))
      this.rewardCorp(g, 'afterimage', 3)
    // Check the pool before any on-run rewards. Hosted and run-only credits
    // (including Overclock and bad publicity) never switch Reserve Cell off.
    const capacitor = g.runner.credits <= capacitorLimit &&
      this.trigger(g, 'capacitor', 'ordinal', L.text('{credits} for this run', { credits: L.credits(capacitorCredits) }))
    if (capacitor) {
      r.credits += capacitorCredits
      g.resources.record(capacitor, 'runner', 'runCredits', capacitorCredits, systems.capacitor.name)
    }
    if (r.source?.card.type === 'event' && r.source.card.subtypes.includes('run'))
      this.reward(g, 'slipstream', 'ordinal', slipstreamCredits)
    if (central(r.server)) return
    const credits = perimeterCredits(r.position)
    const perimeter = credits && this.trigger(g, 'perimeter', 'ordinal', L.text('{credits} for this run', { credits: L.credits(credits) }))
    if (!perimeter) return
    r.credits += credits
    g.resources.record(perimeter, 'runner', 'runCredits', credits, systems.perimeter.name)
  }
  *runnerInstall(g: Match, p: Piece): Flow {
    const entry = p.card.type === 'program' && this.reward(g, 'workbench', 'ordinal', workbenchCredits,
      L.text('Runner gains {credits} and draws {n} card', { credits: L.credits(workbenchCredits), n: 1 }))
    if (entry) return yield* g.draw('runner', 1, entry)
    if (this.claim(g, 'corp', 'workbench', 'ordinal')) this.rewardCorp(g, 'workbench', workbenchCredits)
  }
  private patched(g: Match) {
    return g.rig.some(p => p.id === this.host && p.faceup)
  }
  private probing(g: Match) {
    const r = g.run
    return !!r?.flags.probe && !r.successful && !r.flags.noSuccess && !r.flags.vanished && !g.flags['system:probe']
  }
  iceRezzed(g: Match) {
    if (!g.run || g.run.flags.offRun || g.run.phase === 'run-end' || g.flags['system:probe']) return
    if (this.host && this.active.runner.includes('probe')) g.run.flags.probe = 1
    if (this.claim(g, 'corp', 'probe', 'ordinal')) this.rewardCorp(g, 'probe', probeRefund)
  }
  *runEnd(g: Match): Flow {
    if (!this.probing(g) || !this.patched(g)) return
    const entry = this.reward(g, 'probe', 'once', probeCredits,
      L.text('Runner gains {credits} and draws {n} card', { credits: L.credits(probeCredits), n: 1 }))
    if (entry) return yield* g.draw('runner', 1, entry)
  }
  // Estimate before the breach ordinal increments, without consuming a system.
  extraAccess(g: Game, server: string) {
    const runner = this.active.runner
    const ready = (key: System) => runner.includes(key) && !systemSpent(g, 'runner', key)
    return Number(ready(server === 'hq' ? 'switchboard' : 'index')) +
      (g.flags['breach:' + server] === 1 && ready('afterimage') ? afterimageAccess : 0)
  }
  breach(g: Match, server: string) {
    if (server === 'archives' && this.reward(g, 'crosslink', 'ordinal', 1, L.text('Runner gains {clicks} and {credits}', { clicks: L.clicks(1), credits: L.credits(1) }))) {
      g.changeClicks('runner', 1, this.pieces?.get(systemId('crosslink', 'hardware')))
    }
    if (server === 'hq' || server === 'rd') {
      if (g.flags['breach:' + server] === 2 &&
          this.reward(g, 'afterimage', 'once', 2, L.text('Runner gains {credits} and accesses {n} extra cards', { credits: L.credits(2), n: afterimageAccess }))) {
        g.run!.extra += afterimageAccess
      }
      const key = server === 'hq' ? 'switchboard' : 'index'
      if (this.reward(g, key, 'ordinal', centralCredits, L.text('Runner gains {credits} and accesses {n} extra card', { credits: L.credits(centralCredits), n: 1 }))) {
        g.run!.extra++
      }
    }
    if (this.active.runner.includes('express') && Object.keys(g.flags).some(key =>
      key.startsWith('breach:') && key !== 'breach:' + server && g.flags[key]))
      this.reward(g, 'express', 'once', expressCredits)
  }
  collecting(child: Interruption) {
    return child.mechanic === 'backup' || child.draw
  }
  *collected(g: Match, steal = false): Flow {
    if (steal && this.active.corp.includes('backup') && g.flags.steal === 1) {
      const entry = this.announce(g, 'corp', 'backup', L.text('Corp does {damage}', { damage: L.damage(1, 'net') }))
      const damage = g.controlled('corp', () => g.damage(1, 'net', { entry }), 'backup')
      return yield* Effects.backup.resolve({ g, effects: this }, damage)
    }
    return yield* this.collectBackup(g)
  }
  private static readonly backup = mechanic('backup', function* ({ g, effects }: { g: Match; effects: Effects }): Flow {
    return yield* effects.collectBackup(g)
  }, child => child.damage && child.parent.control?.side === 'corp' && child.parent.control.source === 'backup')
  private *collectBackup(g: Match): Flow {
    const entry = this.trigger(g, 'backup', 'ordinal', L.text('Runner draws {n} cards', { n: backupCards }))
    if (entry) return yield* g.draw('runner', backupCards, entry)
  }
  endTurn(g: Match) {
    if (g.runner.hand.length >= havenCards)
      this.reward(g, 'haven', 'once', havenCredits)
    for (const key of this.active.corp) {
      const credits = payout(g, key)
      if (credits) this.rewardCorp(g, key, credits)
    }
  }
  view(g: Match): SystemView {
    const active = this.active
    const used = [...active.runner.filter(k => systemSpent(g, 'runner', k)), ...active.corp.filter(k => systemSpent(g, 'corp', k))]
    // Express counts breaches, including empty Archives and redirected runs.
    const breach = active.runner.includes('express') && !used.includes('express') &&
      Object.keys(g.flags).find(key => key.startsWith('breach:') && g.flags[key])
    const view: SystemView = { ...active, used, ...(breach && { expressServer: breach.slice('breach:'.length) }) }
    if (view.runner.includes('afterimage') && !used.includes('afterimage'))
      view.repeatTargets = ['hq', 'rd'].filter(id => g.flags['breach:' + id] === 1)
    if (this.host && active.runner.includes('probe')) {
      const installed = this.patched(g)
      view.probe = { id: this.host, installed, live: installed && this.probing(g) }
    }
    if (g.active === 'runner' && !g.winner) for (const id of active.corp) {
      const credits = payout(g, id)
      if (credits !== undefined) (view.endCredits ??= {})[id] = credits
    }
    return view
  }
}
