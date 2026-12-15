import type { Client } from 'pg'
import { matchSearchText } from '../matchSearch.ts'
import { campaignId, currentGames, guestExpired, matchPageSize, openExpired, replayExpired, rival, type Brief, type MatchHistoryPage } from '../protocol.ts'
import { normalize } from '../searchText.ts'
import { lobbyGames } from './lobbyGames.ts'
import { brief, isSolo, savedScorecards, seat, type Match } from './model.ts'

type Stamp = { id: string; xmin: string }
export type CardGame = { game: Brief; solo: boolean; opponentKey: string; totals?: Brief['totals'] }
type Entry = CardGame & { xmin: string; text?: string }

// A privacy change needn't touch any match rows. Keep historical names and
// resolve today's public links by account on copies of just the returned seats.
export function opponentLinks(db: Client) {
  const seats = new Map<string, NonNullable<Brief['opponent']>[]>()
  function copy({ game, opponentKey }: CardGame) {
    if (!game.opponent?.account) return game
    const opponent = { ...game.opponent }
    const group = seats.get(opponentKey)
    if (group) group.push(opponent)
    else seats.set(opponentKey, [opponent])
    return { ...game, opponent }
  }
  async function resolve() {
    if (!seats.size) return
    const { rows } = await db.query<{ owner: string; link_key: string }>(
      "SELECT owner, link_key FROM player_cards WHERE owner=ANY($1::text[]) AND privacy->>'audience'='public'",
      [[...seats.keys()]],
    )
    for (const row of rows) for (const seat of seats.get(row.owner)!) seat.profileKey = row.link_key
  }
  return { copy, resolve }
}

// Use the read transaction's list of owned rows every time. xmin changes
// on updates by any replica, including sharing votes, seat claims and
// cleanup that don't advance the board revision. Cache only seat briefs.
export function matchArchive(db: Client) {
  const cache = new Map<string, Entry>()
  async function index(owner: string, soloOnly: boolean, lobby = false) {
    const { rows } = await db.query<Stamp>('SELECT id, xmin::text FROM matches WHERE c=$1 OR r=$1', [owner])
    const entries: Entry[] = []
    const missing: string[] = []
    const now = Date.now()
    // Even an unchanged cache entry can cross its deadline. A solved
    // puzzle still supplies credit after its resumed attempt expires.
    const hidden = (game: Brief) => guestExpired(game, now) ||
      (openExpired(game, now) && !(game.puzzle && game.solved) && !(lobby && game.heist))
    for (const { id, xmin } of rows) {
      const key = owner + '/' + id
      const hit = cache.get(key)
      if (hit?.xmin === xmin && hidden(hit.game)) continue
      if (!hit || hit.xmin !== xmin || replayExpired(hit.game, now) !== !!hit.game.replayExpired) {
        missing.push(id)
        continue
      }
      cache.delete(key)
      cache.set(key, hit)
      if (!soloOnly || hit.solo) entries.push(hit)
    }
    // Large matches can include chat, both decks and AI state. Load
    // changed rows in batches and never read recording frames here.
    for (let i = 0; i < missing.length; i += 128) {
      const batch = await db.query<Stamp & { data: string }>(
        'SELECT id, xmin::text, data FROM matches WHERE id=ANY($1::text[]) AND (c=$2 OR r=$2)',
        [missing.slice(i, i + 128), owner],
      )
      for (const { id, xmin, data } of batch.rows) {
        const m: Match = JSON.parse(data)
        const side = seat(m, owner)
        if (!side) continue
        const game = brief(m, side)
        // Until expiry the result receives totals with its seat snapshot.
        // Keep ordinary lobby broadcasts and history pages small.
        const totals = savedScorecards(m)?.[side]
        if (game.replayExpired) game.totals = totals
        const opponent = m.seats[rival(side)].owner
        const entry: Entry = { xmin, game, solo: isSolo(m), totals,
          opponentKey: opponent === 'AI' ? 'AI:' + (m.level ?? 0) : opponent }
        const key = owner + '/' + id
        cache.delete(key)
        cache.set(key, entry)
        if (cache.size > 8192) cache.delete(cache.keys().next().value!)
        if ((!soloOnly || entry.solo) && !hidden(game)) entries.push(entry)
      }
    }
    // Tie-break simultaneous starts so page boundaries are deterministic.
    return entries.sort(({ game: a }, { game: b }) => b.at - a.at || (a.id < b.id ? 1 : a.id > b.id ? -1 : 0))
  }

  async function page(owner: string, query: string, status: number, requested: number, soloOnly: boolean,
    cutoff?: number): Promise<MatchHistoryPage> {
    // New starts on another device shouldn't push the end of a page
    // onto the next one. Permissions, expiry and results stay current.
    const now = Date.now()
    const asOf = Math.min(cutoff ?? now, now)
    const terms = normalize(query).split(' ').filter(Boolean)
    const counts: MatchHistoryPage['counts'] = [0, 0, 0]
    const hits: Entry[] = []
    for (const entry of await index(owner, soloOnly)) {
      const { game } = entry
      if (game.puzzle || game.at > asOf) continue
      if (terms.length) {
        const text = entry.text ??= matchSearchText(game)
        if (!terms.every(term => text.includes(term))) continue
      }
      const group = game.winner ? 2 : 1
      counts[0]++
      counts[group]++
      if (status === 0 || status === group) hits.push(entry)
    }
    const page = Math.min(requested, Math.max(0, Math.ceil(hits.length / matchPageSize) - 1))
    const links = opponentLinks(db)
    const games = hits.slice(page * matchPageSize, (page + 1) * matchPageSize).map(links.copy)
    await links.resolve()
    return { counts, page, asOf, games }
  }

  return {
    page,
    playerGames: (owner: string): Promise<CardGame[]> => index(owner, false),
    lobbyGames: async (owner: string, soloOnly = false) =>
      lobbyGames(currentGames((await index(owner, soloOnly, true)).map(entry => entry.game))),
    chapterAttempt: async (owner: string, runId: string, chapter: number) => (await index(owner, true))
      .find(({ game }) => game.campaign === campaignId && game.runId === runId && game.chapter === chapter)?.game,
  }
}
