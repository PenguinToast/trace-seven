import type { Client } from 'pg'
import { profileArt } from '../appearance.ts'
import { emptyCollection, maxSecurity, upgradeCollection, validCollection } from '../heist/model.ts'
import { availableRunners, runnerIds } from '../heist/roster.ts'
import { winCondition } from '../outcomes.ts'
import {
  personalCounts, privateProfile, type Creation, type ModeRecord, type OwnPlayerCard, type PlayerCard, type PlayerMetric,
  type PlayerPrivacy, type PlayerRecord, type PlayerResult, type PlayTotals, type SoloMilestones,
} from '../playerCard.ts'
import { isSkirmish, type Brief } from '../protocol.ts'
import { dailyThree, puzzleProgress, utcDay } from '../puzzles/progress.ts'
import { course, courseProgress } from '../story/course.ts'
import { opponentLinks, type matchArchive, type CardGame } from './matchArchive.ts'
import { validPrivacy } from './playerPrivacy.ts'
import { getPuzzleStats } from './puzzleStats.ts'
import { check, isRecord, type Fields } from './validation.ts'

// Older games may have just the two basic clicks. Preserve per-counter
// coverage and only pool successful runs with a corresponding denominator.
function addTotals(target: PlayTotals, side: Brief['side'], totals: Brief['totals']) {
  if (!totals) return
  let counted = false
  function add(k: PlayerMetric, n: number | undefined) {
    if (n === undefined) return
    counted = true
    target.values[k] = (target.values[k] ?? 0) + n
    target.coverage[k] = (target.coverage[k] ?? 0) + 1
  }
  for (const k of personalCounts) add(k, totals[side][k])
  if (totals.runs !== undefined && totals.successfulRuns !== undefined) {
    add('runs', totals.runs)
    add('successfulRuns', totals.successfulRuns)
  }
  if (side === 'runner') add('broken', totals.broken)
  else add('fired', totals.fired)
  if (counted) target.games++
}

function result(g: Brief): PlayerResult {
  // A legacy reason is free text. Only a recognized condition can leave
  // the owner's card, never the original caption or any match identifiers.
  return { side: g.side, won: g.winner === g.side, finish: winCondition(g.winCondition ?? g.reason) }
}

type OwnerBrief = (g: CardGame) => Brief

function record(games: CardGame[], privacy: PlayerPrivacy, ownerBrief?: OwnerBrief): PlayerRecord {
  const values: PlayerRecord = { games: games.length, wins: 0, finishes: {} }
  if (ownerBrief || privacy.totals) values.totals = { games: 0, values: {}, coverage: {} }
  const recent = ownerBrief ? games.slice(0, 3) : []
  const opponents = new Map<string, { games: number; wins: number; draws?: number }>(recent.map(g => [g.opponentKey, { games: 0, wins: 0 }]))
  for (const { game, opponentKey, totals } of games) {
    const { won, finish = 'other' } = result(game)
    if (game.winner === 'draw') values.draws = (values.draws ?? 0) + 1
    if (won) {
      values.wins++
      values.finishes[finish] = (values.finishes[finish] ?? 0) + 1
    }
    if (values.totals) addTotals(values.totals, game.side, totals)
    const vs = opponents.get(opponentKey)
    if (vs) {
      vs.games++
      if (won) vs.wins++
      if (game.winner === 'draw') vs.draws = (vs.draws ?? 0) + 1
    }
  }
  if (ownerBrief) values.gamesRecent = recent.map(g => ({ brief: { ...ownerBrief(g), totals: g.totals }, vs: opponents.get(g.opponentKey)! }))
  return values
}

function modeRecord(games: CardGame[], privacy: PlayerPrivacy, ownerBrief?: OwnerBrief): ModeRecord {
  const summarize = (list: CardGame[]) => record(list, privacy, ownerBrief)
  const mode: ModeRecord = {
    both: summarize(games),
    runner: summarize(games.filter(g => g.game.side === 'runner')),
    corp: summarize(games.filter(g => g.game.side === 'corp')),
  }
  if (ownerBrief || privacy.identities) {
    const groups = new Map<string, CardGame[]>()
    for (const g of games) {
      const identity = g.game.identities?.[g.game.side]
      if (!identity) continue
      const group = groups.get(identity)
      if (group) group.push(g)
      else groups.set(identity, [g])
    }
    mode.identities = [...groups].map(([id, list]) => ({ id, side: list[0].game.side, ...summarize(list) }))
      .sort((a, b) => b.games - a.games || a.id.localeCompare(b.id))
  }
  // Visitors can't page through history by switching sides or identities.
  if (!ownerBrief && privacy.recent) mode.recent = games.slice(0, 3).map(g => result(g.game))
  return mode
}

async function soloMilestones(db: Client, games: Brief[], profile: Fields, mine: boolean): Promise<SoloMilestones> {
  const { rows } = await db.query<Pick<Creation, 'id' | 'side' | 'difficulty'>>(`
    SELECT id, definition->>'side' AS side, (definition->>'difficulty')::int AS difficulty
    FROM puzzle_catalog ORDER BY ordinal`)
  const day = utcDay()
  const { today, done } = puzzleProgress(games, day)
  const h = validCollection(profile.heist) ? upgradeCollection(profile.heist) : emptyCollection
  const story = profile.campaign
  return {
    lessons: courseProgress(games).size, course: course.length,
    solved: rows.filter(p => done.has(p.id)).length, official: rows.length,
    ...(mine && { daily: dailyThree(rows, day).filter(p => p && today.has(p.id)).length }),
    chapter: isRecord(story) && typeof story.number === 'number' &&
      (story.number > 1 || story.line !== 0 || story.phase !== 'opening') ? story.number : undefined,
    security: maxSecurity(h), runners: availableRunners(h).length, roster: runnerIds.length,
  }
}

async function creations(db: Client, owner: string): Promise<Creation[]> {
  // A draft can have unpublished edits. Read only the live edition,
  // excluding every private link even when the viewer owns the draft.
  const { rows } = await db.query<Omit<Creation, 'stats'>>(`
    SELECT edition AS id, published->>'title' AS title, published->>'art' AS art,
           published->>'side' AS side, (published->>'difficulty')::int AS difficulty
    FROM puzzle_drafts WHERE owner=$1 AND edition IS NOT NULL AND link_key IS NULL
    ORDER BY published_at DESC, edition`, [owner])
  const stats = await getPuzzleStats(db, rows.map(p => p.id))
  return rows.map(p => ({ ...p, stats: stats[p.id] }))
}

type Account = { owner: string; username: string; profile: string; privacy: unknown; revision: number | null; link_key: string | null }
type CardRead = 'playerCard' | 'visitPlayerCard' | 'previewPlayerCard'

// The archive worker reads consent, current branch results and published
// puzzles in one snapshot. Only the match index is cached across requests.
export async function playerCard(db: Client, archive: ReturnType<typeof matchArchive>, op: CardRead,
  owner: string, p: Fields): Promise<OwnPlayerCard | PlayerCard | null> {
  const visit = op === 'visitPlayerCard', mine = op === 'playerCard'
  if (visit && (typeof p.key !== 'string' || !/^[\w-]{32}$/.test(p.key))) return null
  const query = visit ? "c.link_key=$1 AND c.privacy->>'audience' IN ('link','public')" : 'a.owner=$1'
  const { rows: [account] } = await db.query<Account>(`
    SELECT a.owner, username, profile, privacy, revision, link_key
    FROM accounts a LEFT JOIN player_cards c USING (owner) WHERE ` + query, [visit ? p.key : owner])
  if (visit && !account) return null
  check(account, 'Sign in to use this feature.')
  let privacy = validPrivacy(account.privacy) ? account.privacy : privateProfile
  if (op === 'previewPlayerCard') {
    check(validPrivacy(p.privacy))
    privacy = p.privacy
  }
  if (!mine && privacy.audience === 'private') return null
  const profile: Fields = JSON.parse(account.profile)
  const card: PlayerCard = { name: account.username, art: profileArt(profile) }
  if (mine || privacy.multi || privacy.skirmish || privacy.solo) {
    const all = await archive.playerGames(account.owner)
    const links = mine ? opponentLinks(db) : undefined
    if (mine || privacy.multi) card.multi = modeRecord(all.filter(({ game }) => game.winner && game.room), privacy, links?.copy)
    if (mine || privacy.skirmish) card.skirmish = modeRecord(all.filter(({ game, solo }) => game.winner && solo && isSkirmish(game)), privacy, links?.copy)
    if (links) await links.resolve()
    if (mine || privacy.solo) card.solo = await soloMilestones(db, all.map(g => g.game), profile, mine)
  }
  if (mine || privacy.created) card.created = await creations(db, account.owner)
  return mine ? { ...card, privacy, revision: account.revision ?? 0, key: account.link_key ?? undefined } : card
}
