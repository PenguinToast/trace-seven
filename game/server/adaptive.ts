import type { Client } from 'pg'
import { standardFinish, type WinCondition } from '../outcomes.ts'
import { nextSkill, observePlayer, startAdaptive, startOpponentTurn, type Skill } from '../ai/adaptive.ts'
import { adaptiveLevel, rival } from '../protocol.ts'
import type { MovePlan, Side, View } from '../types.ts'
import { privateBoard, type Match } from './model.ts'

// Reuse two numbers from the last normal finish on this side. No account
// profile or live opponent state is needed. Rewound results stop qualifying.
export async function initializeAdaptive(m: Match, db: Client) {
  if (m.level !== adaptiveLevel) return
  const side = m.seats.corp.owner === 'AI' ? 'runner' : 'corp'
  const { rows } = await db.query<Skill & { winner: Side }>(
    `SELECT (data::json->'adaptive'->>'estimate')::float8 AS estimate,
       (data::json->'adaptive'->>'adjustment')::float8 AS adjustment, data::json->>'winner' AS winner
     FROM matches WHERE ${side === 'corp' ? 'c' : 'r'}=$1 AND data::json->>'adaptiveFinished' IS NOT NULL
       AND (data::json->>'guestExpiresAt' IS NULL OR (data::json->>'guestExpiresAt')::bigint > $2)
     ORDER BY (data::json->>'adaptiveFinished')::bigint DESC, id LIMIT 1`,
    [m.seats[side].owner, Date.now()],
  )
  const last = rows[0]
  if (last) m.initialSkill = nextSkill(last, last.winner === side, side)
  m.adaptive = startAdaptive(m.initialSkill, side)
}

export function trackAdaptive(m: Match, before: View, key: string, plan: MovePlan, active: Side, condition?: WinCondition) {
  if (!m.adaptive) return
  const s = before.side
  if (m.seats[s].owner !== 'AI') {
    const view = { ...privateBoard(before, s), decklist: m.seats[s].deck?.cards }
    observePlayer(m.adaptive, view, key, !plan.trashInstalled?.length && !plan.breakPlan && !plan.fundingPlan && !plan.discards && !plan.pickKeys && !plan.orderKeys)
  }
  if (before.active !== active && m.seats[active].owner === 'AI')
    startOpponentTurn(m.adaptive, rival(active))
  if (!m.branch && !m.chapter && standardFinish(condition))
    m.adaptiveFinished = Date.now()
}

export function checkpoint(m: Match) {
  if (m.room) return null
  return JSON.stringify(m.adaptive ? { bot: m.memory, adaptive: m.adaptive } : m.memory)
}

export function restoreCheckpoint(m: Match, data?: string) {
  const saved = data ? JSON.parse(data) : {}
  if (m.adaptive) {
    delete m.adaptiveFinished
    m.adaptive = saved.adaptive ?? startAdaptive(m.initialSkill, m.seats.corp.owner === 'AI' ? 'runner' : 'corp')
    m.memory = saved.bot ?? {}
  } else m.memory = saved
}
