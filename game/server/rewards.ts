import type { Client } from 'pg'
import { earnedAchievements, eligibleAnimations, qualifiesAtFinish } from '../achievements.ts'
import { isCardAnimations } from '../cardAnimations.ts'
import type { Match as Game } from '../engine.ts'
import { overdriveRewards } from '../heist/overdrive.ts'
import { seatAnimations, sides } from '../protocol.ts'
import type { Frame, PublicOutcome, View } from '../types.ts'
import type { Match } from './model.ts'
import { check } from './validation.ts'

export async function playerRewards(db: Client, owner: string) {
  const { rows } = await db.query<{ id: string }>('SELECT id FROM player_rewards WHERE owner=$1 ORDER BY id', [owner])
  return rows.map(row => row.id)
}

// An older client may still send a design selected before achievements.
// Default only the locked cards to the standard reveal for this new deal.
export async function selectCardAnimations(db: Client, owner: string, value: unknown) {
  check(value === undefined || isCardAnimations(value), 'Unknown card animation.')
  if (!value || !Object.keys(value).length) return
  return seatAnimations(eligibleAnimations(value, await playerRewards(db, owner)))
}

async function grant(db: Client, owner: string, ids: string[]) {
  const { rows } = await db.query<{ id: string }>(`INSERT INTO player_rewards (owner,id)
    SELECT $1, id FROM unnest($2::text[]) AS t(id) ORDER BY id ON CONFLICT DO NOTHING RETURNING id`, [owner, ids])
  return rows.map(row => row.id)
}

// Older in-flight games stored a first steal on the resolving copy.
// Consume that flag before the next move so replaying the copy cannot
// inherit it. Without a verified play ordinal, leave the goal unearned.
export function resumeDive(m: Match, game: Game) {
  for (const p of game.runner.other) {
    if (p.id !== 'deep_dive' || !p.marks.resolving) continue
    const key = 'diveSteals:' + p.uid
    if (game.flags[key] !== 1) continue
    delete game.flags[key]
    const playAt = p.playEntry?.runner
    if (playAt && !m.diveSteals?.some(s => s.playAt === playAt))
      (m.diveSteals ??= []).push({ playAt, rev: m.head })
  }
}

// Called inside the move transaction only. No evaluator runs on restore,
// playback or rewind. Publish awards with the committed board on every pod.
export async function recordRewards(db: Client, m: Match, before: View, after: Frame, outcomes: readonly PublicOutcome[]) {
  const goals = earnedAchievements(m, before, after, outcomes)
  if (goals) {
    const candidates = m.rewardCandidates ??= []
    for (const side of sides) for (const id of goals[side] ?? []) {
      if (!candidates.some(goal => goal.side === side && goal.id === id))
        candidates.push({ side, id, rev: m.revision })
    }
  }
  const side = m.winner
  if (!side || side === 'draw' || m.seats[side].owner === 'AI') return
  const earned = m.heist ? overdriveRewards(m)
    : m.rewardCandidates?.filter(goal => goal.side === side && qualifiesAtFinish(goal.id, after[side].winCondition))
      .map(goal => goal.id)
  const prior = m.rewards?.[side] ?? []
  const ids = earned?.filter(id => !prior.includes(id))
  if (!ids?.length) return
  const newlyEarned = await grant(db, m.seats[side].owner, ids)
  if (newlyEarned.length) {
    m.rewards ??= {}
    m.rewards[side] = [...prior, ...newlyEarned]
  }
}

// Import only retained results with server-owned Heist data. This also
// works after a recording expires, without opening a player's private deck.
export async function seedHeistRewards(db: Client) {
  let after = ''
  for (;;) {
    const { rows } = await db.query<{ id: string; r: string; heist: Match['heist'] }>(`
      SELECT id,r,g.heist FROM matches
        CROSS JOIN LATERAL json_to_record(data::json) AS g(heist json,winner text,"heistAbandoned" boolean)
      WHERE id>$1 AND c='AI' AND r<>'AI' AND g.winner='runner' AND g."heistAbandoned" IS NOT TRUE
        AND g.heist->>'security'='4' AND g.heist->>'job'='hq'
      ORDER BY id LIMIT 128`, [after])
    for (const { r, heist } of rows) {
      const ids = overdriveRewards({ heist, winner: 'runner' })
      if (ids.length) await grant(db, r, ids)
    }
    if (rows.length < 128) return
    after = rows.at(-1)!.id
  }
}
