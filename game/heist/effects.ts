import type { Flow, Game, Piece } from '../engine/api.ts'
import type { Match } from '../engine/match.ts'
import type { Heist } from './model.ts'
import { backupCards, control, expressCredits, perimeterCredits, salvageDiscount, systems, type Control, type System } from './systems.ts'

export type SystemView = Control & {
  used: System[]
  expressServer?: string
  endCredits?: Partial<Record<System, number>>
}

function payout(g: Game, key: System) {
  if (key === 'switchboard') return Number(!g.flags['breach:hq'])
  if (key === 'index') return Number(!g.flags['breach:rd'])
  if (key === 'salvage') return g.servers.filter(s => s.id.startsWith('remote') && s.root.length).length
}

export class Effects {
  private readonly active: Control
  constructor(h: Heist) { this.active = control(h) }
  get trashDiscount() { return this.active.runner.includes('salvage') ? systems.salvage.name : undefined }

  mod(key: string, target?: Piece) {
    const { runner, corp } = this.active
    if (key === 'strength') {
      if (runner.includes('voltage') && target?.card.subtypes.includes('icebreaker')) return 2
      if (target?.card.type === 'ice')
        return Number(corp.includes('voltage')) + (corp.includes('perimeter') && target.server?.startsWith('remote') ? 2 : 0)
    }
    if (key === 'trashCost' && this.trashDiscount) return -salvageDiscount
    if (key === 'advancement' && target?.server === 'remote1' && corp.includes('express')) return -1
    return 0
  }

  private trigger(g: Game, key: System, message: string) {
    if (!this.active.runner.includes(key) || g.flags['system:' + key]) return false
    g.flags['system:' + key] = 1
    g.log(systems[key].name + ' · ' + message)
    return true
  }
  remote(g: Match) {
    if (!g.run || !this.trigger(g, 'perimeter', `${perimeterCredits} credits for this run`)) return
    g.run.credits += perimeterCredits
    g.resources.record('runner', 'runCredits', perimeterCredits, systems.perimeter.name)
  }
  breach(g: Game, server: string) {
    if ((server === 'hq' || server === 'rd') &&
        this.trigger(g, server === 'hq' ? 'switchboard' : 'index', '1 extra access'))
      g.run!.extra++
    if (this.active.runner.includes('express') && Object.keys(g.flags).some(key =>
      key.startsWith('breach:') && key !== 'breach:' + server && g.flags[key]) &&
      this.trigger(g, 'express', `Runner gains ${expressCredits} credits`))
      g.gain('runner', expressCredits, systems.express.name)
  }
  *collected(g: Match, steal = false): Flow {
    if (steal && this.active.corp.includes('backup') && g.flags.steal === 1) {
      g.log('Backup · Corp does 1 net damage')
      yield* g.controlled('corp', function* () { yield* g.damage(1, 'net') }, systems.backup.name)
    }
    if (this.trigger(g, 'backup', `Runner draws ${backupCards} cards`)) yield* g.draw('runner', backupCards)
  }
  endTurn(g: Game) {
    for (const key of this.active.corp) {
      const credits = payout(g, key)
      if (credits) {
        g.gain('corp', credits, systems[key].name)
        g.log(systems[key].name + ' · Corp gains ' + credits + (credits === 1 ? ' credit' : ' credits'))
      }
    }
  }
  view(g: Match): SystemView {
    const used = this.active.runner.filter(k => g.flags['system:' + k])
    if (this.active.corp.includes('backup') && g.flags.steal) used.push('backup')
    // Express counts breaches, including empty Archives and redirected runs.
    const breach = this.active.runner.includes('express') && !used.includes('express') &&
      Object.keys(g.flags).find(key => key.startsWith('breach:') && g.flags[key])
    const view: SystemView = { ...this.active, used, ...(breach && { expressServer: breach.slice('breach:'.length) }) }
    if (g.active === 'runner' && !g.winner) for (const id of this.active.corp) {
      const credits = payout(g, id)
      if (credits !== undefined) (view.endCredits ??= {})[id] = credits
    }
    return view
  }
}
