/** Development-only run ledger. Never attached to a decision or encoder. */
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Face, RunStart, View } from '../../types.ts'

function rig(pieces: Face[]): Face[] {
  return pieces.flatMap(p => [p, ...rig(p.hosted ?? [])])
}

// Snapshot the initiating Runner action, before clicks, event costs and run
// bonuses. A subsequent server selection still refers to this commitment.
function snapshot(v: View, key: string, step: number, action: number) {
  const move = v.actions.find(a => a.key === key)
  if (!move || v.side !== 'runner') throw Error('Expected a legal Runner decision')
  const programs = rig(v.rig).filter(f => f.id && cards[f.id].type === 'program')
  return {
    step, action, turn: v.turn, move: move.kind, source: move.id, direct: move.kind === 'run' ? move.server : undefined,
    clicks: v.runner.clicks, credits: v.runner.credits, corpCredits: v.corp.credits,
    grip: v.runner.hand.length, tags: v.runner.tags ?? 0,
    programs: programs.map(f => ({ id: f.id!, strength: f.strength, virus: f.counters?.virus, power: f.counters?.power })),
    servers: v.servers.map(s => ({
      server: s.id, ice: s.ice.length, roots: s.root.length,
      advancement: Math.max(0, ...s.root.map(f => f.counters?.advancement ?? 0)),
      rezzed: s.ice.filter(f => f.rezzed && f.id).map(f => ({ id: f.id!, strength: f.strength })),
    })),
  }
}

type Snapshot = ReturnType<typeof snapshot>

function begin(start: RunStart, step: number, turn: number, observed?: Snapshot) {
  const source = start.sourceId
  const kind = source ? cards[source].type === 'event' ? 'event' : 'ability'
    : observed?.direct === start.server ? 'basic' : 'other'
  const { servers, ...commitment } = observed ?? { servers: [] }
  const target = servers.find(s => s.server === start.server)
  return {
    step, turn, server: start.server, kind, source, before: target ? { ...commitment, ...target } : undefined,
    success: false, outcome: 'ended', finalServer: start.server, accesses: 0, steals: 0,
    stolenPoints: 0, pointGain: 0, flatline: false,
    after: undefined as { clicks: number; credits: number; grip: number; tags: number } | undefined,
  }
}

export class AuditedMatch extends Match {
  private auditView?: View
  private auditCommit?: Snapshot
  private auditCurrent?: ReturnType<typeof begin>
  private auditRows: ReturnType<typeof begin>[] = []
  private auditStep = 0
  private auditLog = 0
  private auditAccesses = 0
  private auditActions = 0
  private auditTurns = new Set<number>()

  observeRunner(v: View) {
    if (v.side !== 'runner' || v.decision !== 'runner') throw Error('Runner projection required')
    this.auditView = v
  }

  // Includes automatically batched Archives accesses, which have no
  // individual decision. No card identities or hidden positions are read.
  override noteAccess(...args: Parameters<Match['noteAccess']>) {
    super.noteAccess(...args)
    this.auditAccesses++
  }

  override apply(...args: Parameters<Match['apply']>) {
    const [side, key] = args
    const v = this.auditView
    this.auditView = undefined
    const step = this.auditStep++
    const turn = this.turn
    const points = this.runner.points
    if (side === 'runner') {
      if (!v) throw Error('Missing audit projection')
      if (v.active === 'runner') this.auditTurns.add(v.turn)
      if (v.phase === 'action' && !v.run) {
        if (v.runner.clicks > 0) this.auditActions++
        this.auditCommit = snapshot(v, key, step, this.auditActions)
      }
    }
    this.auditAccesses = 0
    const result = super.apply(...args)
    // Read only completed, Runner-visible events. No extra Match.project
    // calls, policy evaluations, random draws or entries in either memory.
    const { events, logCount } = this.transcript.project('runner')
    for (const event of events ?? []) {
      if (event.at <= this.auditLog) continue
      if (event.kind === 'run' && event.start) {
        const commit = this.auditCommit?.turn === turn ? this.auditCommit : undefined
        this.auditCurrent = begin(event.start, step, turn, commit)
        this.auditRows.push(this.auditCurrent)
        this.auditCommit = undefined
      }
      const run = this.auditCurrent
      if (!run) continue
      if (event.kind === 'successfulRun') {
        run.success = true
        run.outcome = 'success'
        if (event.outcome) run.finalServer = event.outcome.server
      }
      if (event.kind === 'run' && event.outcome) {
        run.outcome = event.outcome.kind
        run.finalServer = event.outcome.server
      }
      if (event.kind === 'steal' && event.side === 'runner') {
        run.steals++
        run.stolenPoints += event.points ?? 0
      }
    }
    this.auditLog = logCount
    if (this.auditCurrent) {
      this.auditCurrent.accesses += this.auditAccesses
      this.auditCurrent.pointGain += this.runner.points - points
      this.auditCurrent.flatline = this.winCondition === 'flatline'
      if (!this.run || this.winner) {
        const { clicks, credits, hand, tags } = this.runner
        this.auditCurrent.after = { clicks, credits, grip: hand.length, tags }
        this.auditCurrent = undefined
      }
    }
    return result
  }

  runSummary() {
    const runs = this.auditRows.map(r => r === this.auditCurrent ? { ...r, outcome: 'capped' } : r)
    return { runnerTurns: this.auditTurns.size, actions: this.auditActions, runs }
  }
}
