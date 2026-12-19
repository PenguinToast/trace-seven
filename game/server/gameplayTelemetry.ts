import type { WinCondition } from '../outcomes.ts'
import type { MeterProvider } from '@opentelemetry/sdk-metrics'
import { cards } from '../catalog.ts'
import { centralIds } from '../engine/state.ts'
import { boardEvents } from '../engine/eventWindow.ts'
import { levels, sides } from '../protocol.ts'
import type { Side, View } from '../types.ts'
import type { Match } from './model.ts'
import { seedHistogram } from './histogram.ts'

const soloDifficulties = [...levels, 'adaptive']
const modes = {
  skirmish: soloDifficulties, campaign: soloDifficulties, lesson: levels,
  heist: levels, puzzle: ['hard'], multiplayer: ['none'],
}
const reasons = ['points', 'flatline', 'exhaustion', 'concession', 'mission', 'puzzle', 'alternate'] as const
const heistReasons = ['project_scored', 'job_complete', 'bonus_secured', 'lockdown'] as const
const readers = ['history', 'log', 'log_page'] as const
const reuse = ['cached', 'incremental', 'cold'] as const
const restores = ['cached', 'incremental', 'cold', 'fallback', 'invalid', 'error'] as const
export type ReconstructionReader = (typeof readers)[number]
export type RestoreOutcome = (typeof restores)[number]
const modeOf = (m: Match): keyof typeof modes =>
  m.room ? 'multiplayer' : m.puzzle ? 'puzzle' : m.lesson || m.runId === 'lessons' ? 'lesson'
    : m.heist ? 'heist' : m.chapter ? 'campaign' : 'skirmish'
const difficultyOf = (m: Match) => soloDifficulties[m.level ?? -1] ?? 'none'
const actorOf = (m: Match, side: Side) => m.seats[side].owner === 'AI' ? 'ai' : 'human'
function reasonOf(reason?: WinCondition): typeof reasons[number] | typeof heistReasons[number] {
  switch (reason) {
    case 'points':
    case 'flatline':
    case 'exhaustion':
    case 'concession': return reason
    case 'puzzleSolved':
    case 'wrongGoal':
    case 'turnEnded': return 'puzzle'
    case 'missionComplete':
    case 'missionBreach':
    case 'missionDeadline': return 'mission'
    case 'projectScored': return 'project_scored'
    case 'jobComplete': return 'job_complete'
    case 'bonusSecured': return 'bonus_secured'
    case 'lockdown': return 'lockdown'
    default: return 'alternate'
  }
}

export type GameplayTelemetry = ReturnType<typeof gameplayMetrics>
export function gameplayMetrics(meter: ReturnType<MeterProvider['getMeter']>) {
  const started = meter.createCounter('trace7_matches_started_total')
  const finished = meter.createCounter('trace7_matches_finished_total')
  const endings = meter.createCounter('trace7_match_endings_total')
  const matchups = meter.createCounter('trace7_matchups_total')
  const moves = meter.createCounter('trace7_moves_total')
  const runs = meter.createCounter('trace7_runs_total')
  const rewinds = meter.createCounter('trace7_rewinds_total')
  const errors = meter.createCounter('trace7_ai_errors_total')
  const attempts = meter.createCounter('trace7_ai_attempts_total')
  const restored = meter.createCounter('trace7_restores_total', {
    description: 'Live engine restore attempts, including exact cache hits and failed verification.',
  })
  const reads = meter.createCounter('trace7_reconstruction_requests_total', {
    description: 'Successful history and log reads by archive reuse.',
  })
  const steps = meter.createCounter('trace7_reconstruction_steps_total', {
    description: 'Archive rows expanded for successful reads, including ancestors.',
  })
  const seconds = meter.createCounter('trace7_reconstruction_seconds_total', {
    unit: 's', description: 'Wall time building history and logs, including database reads.',
  })
  for (const path of readers) for (const outcome of reuse) {
    reads.add(0, { path, outcome })
    steps.add(0, { path, outcome })
    seconds.add(0, { path, outcome })
  }
  const recovery = meter.createHistogram('trace7_restore_duration_seconds', {
    description: 'Successful live engine rebuilds including storage and any failed incremental attempt.', unit: 's',
    advice: { explicitBucketBoundaries: [0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 15] },
  })
  const commits = meter.createHistogram('trace7_postgres_commit_duration_seconds', {
    description: 'Game write COMMIT round trips, including attempts without an acknowledgement.', unit: 's',
    advice: { explicitBucketBoundaries: [0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1] },
  })
  seedHistogram(commits)
  const adaptive = meter.createCounter('trace7_adaptive_decisions_total')
  const duration = meter.createHistogram('trace7_match_duration_seconds', {
    description: 'Wall time from deal to first finish, including time away from the table.', unit: 's',
    advice: { explicitBucketBoundaries: [30, 60, 120, 300, 600, 900, 1800, 2700, 3600, 7200, 21600, 86400] },
  })
  const turns = meter.createHistogram('trace7_match_turns', {
    description: 'Corp turns begun at first finish.',
    advice: { explicitBucketBoundaries: [0, 1, 2, 3, 4, 5, 7, 10, 12, 15, 20, 30, 50] },
  })
  const think = meter.createHistogram('trace7_ai_think_seconds', {
    description: 'Time spent choosing a bot move, excluding pacing, scripted moves and storage.', unit: 's',
    advice: { explicitBucketBoundaries: [0.0001, 0.0005, 0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5] },
  })

  // Export a baseline for sparse events. Prometheus increase() cannot see
  // the first win on a series that first appears with a value of one.
  // Keep matchups separate from difficulty and ending to bound cardinality.
  const factions = { corp: new Set<string>(), runner: new Set<string>() }
  for (const outcome of restores) restored.add(0, { outcome })
  for (const path of ['incremental', 'cold', 'fallback']) seedHistogram(recovery, { path })
  for (const reason of heistReasons) endings.add(0, { mode: 'heist', reason })
  for (const c of Object.values(cards)) if (c.type === 'identity') factions[c.side].add(c.faction)
  for (const [mode, difficulties] of Object.entries(modes)) {
    seedHistogram(duration, { mode })
    seedHistogram(turns, { mode })
    started.add(0, { mode })
    rewinds.add(0, { mode })
    for (const reason of reasons) endings.add(0, { mode, reason })
    for (const actor of mode === 'multiplayer' ? ['human'] : ['human', 'ai']) {
      for (const side of sides) moves.add(0, { mode, actor, side })
      for (const server of [...centralIds, 'remote']) for (const outcome of ['success', 'jack', 'ice', 'stop'])
        runs.add(0, { mode, actor, server, outcome })
    }
    for (const difficulty of difficulties) for (const ai_side of mode === 'multiplayer' ? ['none'] : sides) {
      for (const winner of sides) for (const finish of ['played', 'conceded'])
        finished.add(0, { mode, difficulty, ai_side, winner, finish })
    }
    if (mode === 'skirmish' || mode === 'multiplayer') {
      for (const corp_faction of factions.corp) for (const runner_faction of factions.runner)
        for (const winner of sides) matchups.add(0, { mode, corp_faction, runner_faction, winner })
    }
  }
  for (const side of sides) {
    for (const difficulty of soloDifficulties) {
      errors.add(0, { difficulty, side })
      seedHistogram(think, { difficulty, side })
      attempts.add(0, { difficulty, side })
    }
    for (let tier = side === 'corp' ? -1 : 0; tier <= 2; tier += 0.5)
      adaptive.add(0, { side, tier: String(tier) })
  }

  function firstResult(m: Match, view: View) {
    const { winner } = view
    if (!winner || m.reopened) return
    const mode = modeOf(m)
    const ai_side = sides.find(s => actorOf(m, s) === 'ai') ?? 'none'
    const difficulty = difficultyOf(m)
    const reason = reasonOf(view.winCondition)
    const finish = reason === 'concession' ? 'conceded' : 'played'
    finished.add(1, { mode, difficulty, ai_side, winner, finish })
    endings.add(1, { mode, reason })
    duration.record(Math.max(0, Date.now() - m.at) / 1000, { mode })
    turns.record(view.turn, { mode })
    if (finish === 'played' && (mode === 'skirmish' || mode === 'multiplayer')) {
      const corp_faction = cards[m.seats.corp.deck?.identity ?? '']?.faction
      const runner_faction = cards[m.seats.runner.deck?.identity ?? '']?.faction
      if (corp_faction && runner_faction) matchups.add(1, { mode, corp_faction, runner_faction, winner })
    }
  }
  return {
    commit(ms: number) { commits.record(ms / 1000) },
    started(m: Match, view: View) {
      started.add(1, { mode: modeOf(m) })
      firstResult(m, view)
    },
    moved(m: Match, before: View, after: View, choice: boolean) {
      const mode = modeOf(m)
      if (choice) moves.add(1, { mode, actor: actorOf(m, after.side), side: after.side })
      for (const event of boardEvents(before, after)) {
        if ((event.kind !== 'run' && event.kind !== 'successfulRun') || !event.outcome) continue
        const { server, kind } = event.outcome
        runs.add(1, { mode, actor: actorOf(m, 'runner'), server: centralIds.includes(server) ? server : 'remote', outcome: kind })
      }
      firstResult(m, after)
    },
    rewound(m: Match) { rewinds.add(1, { mode: modeOf(m) }) },
    reconstruction(path: ReconstructionReader, outcome: typeof reuse[number], expanded: number, ms: number) {
      const labels = { path, outcome }
      reads.add(1, labels)
      steps.add(expanded, labels)
      seconds.add(ms / 1000, labels)
    },
    restored(outcome: RestoreOutcome, ms: number) {
      restored.add(1, { outcome })
      if (outcome === 'incremental' || outcome === 'cold' || outcome === 'fallback')
        recovery.record(ms / 1000, { path: outcome })
    },
    thought(m: Match, side: Side, ms: number) {
      attempts.add(1, { difficulty: difficultyOf(m), side })
      think.record(ms / 1000, { difficulty: difficultyOf(m), side })
      if (m.adaptive) adaptive.add(1, { side, tier: String(m.adaptive.tier) })
    },
    aiError(m: Match, side: Side) { errors.add(1, { difficulty: difficultyOf(m), side }) },
  }
}
