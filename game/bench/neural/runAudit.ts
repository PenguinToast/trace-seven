/** Development-only run ledger. Never attached to a decision or encoder. */
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Memory } from '../../ai.ts'
import { observeCards, rememberCards } from '../../ai/revealed.ts'
import type { Action, CardAccess, Face, RunStart, View } from '../../types.ts'

function rig(pieces: Face[]): Face[] {
  return pieces.flatMap(p => [p, ...rig(p.hosted ?? [])])
}

// Snapshot the initiating Runner action, before clicks, event costs and run
// bonuses. A subsequent server selection still refers to this commitment.
function snapshot(v: View, move: Action, step: number, action: number, rdKnownTop: string | undefined, rdRetained: boolean) {
  const programs = rig(v.rig).filter(f => f.id && cards[f.id].type === 'program')
  return {
    step, action, turn: v.turn, move: move.kind, source: move.id, direct: move.kind === 'run' ? move.server : undefined,
    rdKnownTop, rdRetained, rdSucceeded: !!v.centralRuns?.includes('rd'),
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
type Read = { access: CardAccess; root?: boolean }

function begin(start: RunStart, step: number, turn: number, observed?: Snapshot) {
  const source = start.sourceId
  const kind = source ? cards[source].type === 'event' ? 'event' : 'ability'
    : observed?.direct === start.server ? 'basic' : 'other'
  const { servers, ...commitment } = observed ?? { servers: [] }
  const target = servers.find(s => s.server === start.server)
  return {
    step, turn, server: start.server, kind, source, before: target ? { ...commitment, ...target } : undefined,
    success: false, outcome: 'ended', finalServer: start.server, accesses: 0, steals: 0,
    reads: [] as Read[],
    stolenPoints: 0, pointGain: 0, flatline: false,
    after: undefined as { clicks: number; credits: number; grip: number; tags: number } | undefined,
  }
}

// "from: rd" covers root upgrades and some standalone accesses too. Only
// indexed breaches establish a deck order. Top means the first *deck* read
// in that breach, even if a root was accessed first. Further reads still
// count as such when a trash or steal has moved the next card to the top.
function summarizeRD(reads: Read[], knownTop?: string, retained = false) {
  let top = 0, further = 0, root = 0, uncertain = 0, ordinal = 0
  let position: 'top' | 'further' | 'uncertain' = 'uncertain'
  let firstPrint: string | undefined
  for (const { access: a, root: installed } of reads) {
    if (a.index === 1) position = 'top'
    else if (a.index !== ordinal + 1) position = 'uncertain'
    ordinal = a.index
    if (installed) {
      root++
    } else if (!a.total || position === 'uncertain' || installed === undefined && cards[a.id].type === 'upgrade') {
      uncertain++
      position = 'uncertain'
    } else if (position === 'top') {
      top++
      firstPrint ??= a.id
      position = 'further'
    } else further++
  }
  // These are print matches only. A shuffle or a duplicate copy can give
  // the same title. Do not inspect the deck or compare hidden handles.
  const knownTopRead = !!knownTop && knownTop === firstPrint
  return { top, further, root, uncertain, firstPrint, knownTopRead, retainedTopRead: retained && knownTopRead }
}

export class AuditedMatch extends Match {
  // This observer never shares objects with either pilot's memory.
  private auditKnowledge: Memory = {}
  private auditRetained?: string
  private auditView?: View
  private auditCommit?: Snapshot
  private auditCurrent?: ReturnType<typeof begin>
  private auditRows: ReturnType<typeof begin>[] = []
  private auditStep = 0
  private auditLog = 0
  private auditOffset = 0
  private auditAccesses = 0
  private auditActions = 0
  private auditTurns = new Set<number>()

  observeRunner(v: View) {
    if (v.side !== 'runner' || v.decision !== 'runner') throw Error('Runner projection required')
    this.auditView = v
    const prior = this.auditKnowledge.revealed
    if (prior && v.logCount !== undefined && prior.at < v.logCount - v.log.length)
      this.auditRetained = undefined
    observeCards(v, this.auditKnowledge)
    if (this.auditKnowledge.revealed?.top[0] !== this.auditRetained) this.auditRetained = undefined
    const read = this.auditCurrent?.reads.at(-1)
    if (read && v.phase === 'access' && v.accessing?.from === 'rd' &&
        read.access.index === v.accessing.index && read.access.id === v.focus?.id) {
      read.root = v.servers.some(s => s.id === 'rd' && s.root.some(f => f.uid === v.focus!.uid))
    }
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
    let selectedRoot: boolean | undefined
    if (side === 'runner') {
      if (!v) throw Error('Missing audit projection')
      const a = v.actions.find(t => t.key === key)
      if (!a) throw Error('Expected a legal Runner decision')
      if (a.pickPurpose === 'access' && a.kind === 'choice') {
        if (!a.card) selectedRoot = false
        else if (v.servers.some(s => s.id === 'rd' && s.root.some(f => f.uid === a.card))) selectedRoot = true
      }
      if (v.active === 'runner') this.auditTurns.add(v.turn)
      if (v.phase === 'action' && !v.run) {
        if (v.runner.clicks > 0) this.auditActions++
        this.auditCommit = snapshot(v, a, step, this.auditActions,
          this.auditKnowledge.revealed?.top[0] || undefined, !!this.auditRetained)
      }
      const seen = this.auditKnowledge.revealed
      // Positive evidence only. A reveal need not be an access and an
      // automatic resolution need not leave the card in R&D.
      if (a.access === 'leave' && v.phase === 'access' && v.accessing?.from === 'rd' &&
          v.accessing.total && this.auditCurrent?.reads.at(-1)?.root === false &&
          seen?.access?.retained === 1 && seen.top[0] === v.accessing.id)
        this.auditRetained = v.accessing.id
      rememberCards(v, a, this.auditKnowledge)
    }
    this.auditAccesses = 0
    const result = super.apply(...args)
    // Read only completed, Runner-visible events. No extra Match.project
    // calls, policy evaluations, random draws or entries in either memory.
    const { events, logCount } = this.transcript.project('runner')
    for (const event of events ?? []) {
      // Some changes, including a shuffle without a caption, have only a
      // seat-local offset at the previous log ordinal.
      if (event.at < this.auditLog || (event.at === this.auditLog && (event.offset ?? 0) <= this.auditOffset)) continue
      if ((event.kind === 'shuffle' || event.kind === 'draw' || event.kind === 'mulligan') && event.side === 'corp')
        this.auditRetained = undefined
      if (event.kind === 'run' && event.start) {
        const commit = this.auditCommit?.turn === turn ? this.auditCommit : undefined
        this.auditCurrent = begin(event.start, step, turn, commit)
        this.auditRows.push(this.auditCurrent)
        this.auditCommit = undefined
      }
      const run = this.auditCurrent
      if (!run) continue
      if (event.kind === 'run' && event.access) {
        // An access can resolve before there is another Runner prompt.
        if (event.access.from === 'rd') run.reads.push({ access: event.access, root: selectedRoot })
        selectedRoot = undefined
      }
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
    const last = events?.at(-1)
    this.auditOffset = last?.at === logCount ? last.offset ?? 0 : 0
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
    const runs = this.auditRows.map(row => {
      const { reads, ...run } = row
      return { ...run, outcome: row === this.auditCurrent ? 'capped' : run.outcome,
        rd: summarizeRD(reads, run.before?.rdKnownTop, run.before?.rdRetained) }
    })
    return { runnerTurns: this.auditTurns.size, actions: this.auditActions, runs }
  }
}
