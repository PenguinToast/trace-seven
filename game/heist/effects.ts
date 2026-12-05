import { central } from '../engine/state.ts'
import type { Side } from '../types.ts'
import type { Flow, Game, ModifierObserver, Piece } from '../engine/api.ts'
import { systemId } from './physical.ts'
import { systemSpent } from './systemLimits.ts'
import type { Match } from '../engine/match.ts'
import type { Heist } from './model.ts'
import { raidCorpGoal, raceRaid } from './timing.ts'
import { gridShift, gridStrength } from './routes.ts'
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
  private corpActive?: (p: Piece) => boolean
  bind(pieces: Map<string, Piece>, corpActive: (p: Piece) => boolean) {
    this.pieces = pieces
    this.corpActive = corpActive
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
        return p && this.corpActive!(p)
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
    if (key === 'rezCost' && target?.card.type === 'ice' && corp.includes('capacitor')) return -1
    if (key === 'strength') {
      if (runner.includes('voltage') && target?.card.subtypes.includes('icebreaker')) return 2
      if (target?.card.type === 'ice') {
        const has = (type: string) => Number(target.card.subtypes.includes(type))
        const shift = this.grid ? gridStrength * (has(this.grid.boosted) - has(this.grid.cut)) : 0
        return shift + Number(corp.includes('voltage')) + (corp.includes('perimeter') && target.server && !central(target.server) ? 2 : 0)
      }
    }
    if (key === 'trashCost' && this.trashDiscount) return -salvageDiscount
    if (key === 'advancement' && target?.server === 'remote1' && corp.includes('express')) return -1
    return 0
  }

  // A first or second occurrence still passes while a system is offline.
  // A once-per-turn bonus only spends its use when it actually fires.
  private claim(g: Game, side: Side, key: System, timing: Timing) {
    if (!this.acquired[side].includes(key) || systemSpent(g, side, key)) return false
    const active = this.active[side].includes(key)
    if (active || timing === 'ordinal') g.flags['system:' + key] = 1
    return active
  }
  private trigger(g: Game, key: System, timing: Timing, message: string) {
    if (!this.claim(g, 'runner', key, timing)) return false
    g.log(systems[key].name + ' · ' + message)
    return true
  }
  runStart(g: Match) {
    const r = g.run!
    if (g.flags.runs === 2 && this.claim(g, 'corp', 'afterimage', 'ordinal')) {
      g.gain('corp', 3, systems.afterimage.name)
      g.log('Afterimage · Corp gains 3 credits')
    }
    // Check the pool before any on-run rewards. Hosted and run-only credits
    // (including Overclock and bad publicity) never switch Capacitor off.
    if (g.runner.credits <= capacitorLimit && this.trigger(g, 'capacitor', 'ordinal', capacitorCredits + ' credits for this run')) {
      r.credits += capacitorCredits
      g.resources.record('runner', 'runCredits', capacitorCredits, systems.capacitor.name)
    }
    if (r.source?.card.type === 'event' && r.source.card.subtypes.includes('run') &&
        this.trigger(g, 'slipstream', 'ordinal', `Runner gains ${slipstreamCredits} credits`))
      g.gain('runner', slipstreamCredits, systems.slipstream.name)
    if (central(r.server)) return
    const credits = perimeterCredits(r.position)
    if (!credits || !this.trigger(g, 'perimeter', 'ordinal', credits + (credits === 1 ? ' credit' : ' credits') + ' for this run')) return
    r.credits += credits
    g.resources.record('runner', 'runCredits', credits, systems.perimeter.name)
  }
  *runnerInstall(g: Match, p: Piece): Flow {
    if (p.card.type === 'program' &&
        this.trigger(g, 'workbench', 'ordinal', `Runner gains ${workbenchCredits} credits and draws 1 card`)) {
      g.gain('runner', workbenchCredits, systems.workbench.name)
      yield* g.draw('runner', 1)
    } else if (this.claim(g, 'corp', 'workbench', 'ordinal')) {
      g.gain('corp', workbenchCredits, systems.workbench.name)
      g.log(`Workbench · Corp gains ${workbenchCredits} credits`)
    }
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
    if (this.claim(g, 'corp', 'probe', 'ordinal')) {
      g.gain('corp', probeRefund, systems.probe.name)
      g.log(`Ghost Probe · Corp gains ${probeRefund} credits`)
    }
  }
  *runEnd(g: Match): Flow {
    if (!this.probing(g) ||
        !this.patched(g) || !this.trigger(g, 'probe', 'once', `Runner gains ${probeCredits} credits and draws 1 card`)) return
    g.gain('runner', probeCredits, systems.probe.name)
    yield* g.draw('runner', 1)
  }
  // Estimate before the breach ordinal increments, without consuming a system.
  extraAccess(g: Game, server: string) {
    const runner = this.active.runner
    const ready = (key: System) => runner.includes(key) && !systemSpent(g, 'runner', key)
    return Number(ready(server === 'hq' ? 'switchboard' : 'index')) +
      (g.flags['breach:' + server] === 1 && ready('afterimage') ? afterimageAccess : 0)
  }
  breach(g: Game, server: string) {
    if (server === 'archives' && this.trigger(g, 'crosslink', 'ordinal', 'Runner gains 1 click and 1 credit')) {
      g.changeClicks('runner', 1, this.pieces?.get(systemId('crosslink', 'hardware')))
      g.gain('runner', 1, systems.crosslink.name)
    }
    if (server === 'hq' || server === 'rd') {
      if (g.flags['breach:' + server] === 2 &&
          this.trigger(g, 'afterimage', 'once', `Runner gains 2 credits and accesses ${afterimageAccess} extra cards`)) {
        g.gain('runner', 2, systems.afterimage.name)
        g.run!.extra += afterimageAccess
      }
      const key = server === 'hq' ? 'switchboard' : 'index'
      if (this.trigger(g, key, 'ordinal', `Runner gains ${centralCredits} credits and accesses 1 extra card`)) {
        g.gain('runner', centralCredits, systems[key].name)
        g.run!.extra++
      }
    }
    if (this.active.runner.includes('express') && Object.keys(g.flags).some(key =>
      key.startsWith('breach:') && key !== 'breach:' + server && g.flags[key]) &&
      this.trigger(g, 'express', 'once', `Runner gains ${expressCredits} credits`))
      g.gain('runner', expressCredits, systems.express.name)
  }
  *collected(g: Match, steal = false): Flow {
    if (steal && this.active.corp.includes('backup') && g.flags.steal === 1) {
      g.log('Backup · Corp does 1 net damage')
      yield* g.controlled('corp', function* () { yield* g.damage(1, 'net') }, systems.backup.name)
    }
    if (this.trigger(g, 'backup', 'ordinal', `Runner draws ${backupCards} cards`)) yield* g.draw('runner', backupCards)
  }
  endTurn(g: Game) {
    if (g.runner.hand.length >= havenCards && this.trigger(g, 'haven', 'once', `Runner gains ${havenCredits} credits`))
      g.gain('runner', havenCredits, systems.haven.name)
    for (const key of this.active.corp) {
      const credits = payout(g, key)
      if (credits) {
        g.gain('corp', credits, systems[key].name)
        g.log(systems[key].name + ' · Corp gains ' + credits + (credits === 1 ? ' credit' : ' credits'))
      }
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
