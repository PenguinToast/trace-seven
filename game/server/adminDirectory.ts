import type { Client } from 'pg'
import { adminKinds, adminPageSize, adminSorts, type AdminGame, type AdminPage, type AdminReport, type AdminRequest, type AdminUser } from '../admin.ts'
import { guestExpired, matchQueryLimit, openExpired, recentActivityWindow, replayExpired } from '../protocol.ts'
import { digest } from './accounts/credentials.ts'
import { clusterChannel, presentOwners } from './clusterEvents.ts'
import { isSolo, type Match } from './model.ts'
import { check, identifier, plain, type Fields } from './validation.ts'

// Keep links valid across renames without sending an account's owner or
// the private reporter digest to the browser.
const userId = (owner: string) => digest('admin-user:' + owner)
// The same order chooses page keys and restores their order after the
// detail joins. Only these literals are interpolated into SQL.
const orderBy = {
  newest: 'p.at DESC, p.id DESC',
  oldest: 'p.at, p.id',
  activity: 'p.activity DESC, p.at DESC, p.id DESC',
  name: 'p.name, p.id',
} as const
type Order = typeof orderBy[keyof typeof orderBy]
type Filter = { page: number; query: string; asOf: number; now: number; order: Order; kind: string }
type Range = { page: number; total: number }

// Count and page the same narrow set of keys. The requested page can be
// stale after a report closes or a game ends. Clamp before loading details,
// so even a stale link to the last page returns rows in one round trip.
const pagination = (order: Order) => `
  , counts AS (
    SELECT count(*)::int AS available, count(*) FILTER (WHERE hit)::int AS total FROM candidates
  ), bounds AS (
    SELECT *, least($1::int, greatest(0, (total - 1) / ${adminPageSize})) AS page FROM counts
  ), chosen AS (
    SELECT * FROM candidates p WHERE hit ORDER BY ${order}
    LIMIT ${adminPageSize} OFFSET (SELECT page::bigint * ${adminPageSize} FROM bounds)
  )`

function range(rows: Range[]) {
  const { page, total } = rows[0] ?? { page: 0, total: 0 }
  return { page, total, more: (page + 1) * adminPageSize < total }
}

type Account = { owner: string; username: string; created: Date; admin: boolean; games: number }
function account(row: Account): AdminUser {
  return {
    id: userId(row.owner), name: row.username, created: row.created.getTime(),
    role: row.admin ? 'admin' : 'player', games: row.games,
  }
}

async function users(db: Client, { query, page, asOf, now, order, kind }: Filter) {
  // Only count games for accounts on this page. Use an exclusive upper
  // bound for PostgreSQL timestamps to include the entire cutoff millisecond.
  const { rows } = await db.query<Account & Range>(`
    WITH candidates AS MATERIALIZED (
      SELECT a.owner AS id, a.created AS at, lower(a.username) AS name, admins.owner IS NOT NULL AS admin,
        ($6='' OR (admins.owner IS NOT NULL)=($6='admin')) AND strpos(lower('@' || a.username),lower($2))>0 AS hit
      FROM accounts a LEFT JOIN admin_accounts admins ON admins.owner=a.owner WHERE a.created < $3
    ) ${pagination(order)}
    SELECT b.page, b.total, a.owner, a.username, a.created, p.admin,
      (SELECT count(*)::int FROM matches m CROSS JOIN LATERAL json_to_record(m.data::json)
        AS g(at bigint, "guestExpiresAt" bigint, "openExpiresAt" bigint, winner text) WHERE (m.c=a.owner OR m.r=a.owner)
        AND (g.winner IS NOT NULL OR g."openExpiresAt" IS NULL OR g."openExpiresAt">$5)
        AND g.at<=$4 AND (g."guestExpiresAt" IS NULL OR g."guestExpiresAt">$5)) AS games
    FROM chosen p JOIN accounts a ON a.owner=p.id
    CROSS JOIN bounds b ORDER BY ${order}`, [page, query, new Date(asOf + 1), asOf, now, kind])
  return { ...range(rows), users: rows.map(account) }
}

type ReportRow = {
  id: string; created_at: Date; resolved_at: Date | null; description: string; context: AdminReport['context']
  owner: string | null; username: string | null; data: string | null; recorded: boolean
}

async function reports(db: Client, { query, page, asOf, now, order, kind }: Filter, closed: boolean) {
  const { rows } = await db.query<ReportRow & Range>(`
    WITH candidates AS MATERIALIZED (
      SELECT b.id, b.created_at AS at, a.owner, a.username,
        ($5='' OR (b.context#>>'{position,match}' IS NOT NULL)=($5='match'))
        AND ($2='' OR strpos(lower(concat_ws(' ', b.id, b.description, '@' || a.username,
          b.context->>'page', b.context#>>'{position,match}')),lower($2))>0) AS hit
      FROM admin_reports b LEFT JOIN accounts a
        ON encode(sha256(convert_to('bug-report:' || a.owner,'UTF8')),'hex')=b.reporter
      WHERE (b.resolved_at IS NOT NULL)=$3 AND b.created_at < $4
        AND (NOT $3 OR b.resolved_at < $4)
    ) ${pagination(order)}
    SELECT bounds.page, bounds.total, b.id, b.created_at, b.resolved_at, b.description, b.context, p.owner, p.username, m.data,
      coalesce(octet_length(s.frame)>0,false) AS recorded
    FROM chosen p JOIN admin_reports b ON b.id=p.id
    LEFT JOIN matches m ON m.id=b.context#>>'{position,match}'
    LEFT JOIN steps s ON s.id=m.id AND s.rev=coalesce(
      b.context#>>'{position,revision}', b.context#>>'{position,step}')::int
    CROSS JOIN bounds ORDER BY ${order}`, [page, query, closed, new Date(asOf + 1), kind])
  const reports: AdminReport[] = rows.map(row => {
    const { context } = row
    if (context.position) {
      const m: Match | null = row.data ? JSON.parse(row.data) : null
      const expired = !m || guestExpired(m, now) || openExpired(m, now) || replayExpired(m, now)
      context.position.status = expired ? 'expired' : m.winner ? 'finished' : 'live'
      // A rewind before submission may have already discarded the line.
      context.position.recorded = !expired && row.recorded
    }
    return {
      id: row.id, description: row.description, created: row.created_at.getTime(), closed: row.resolved_at?.getTime(),
      user: row.owner ? userId(row.owner) : undefined, reporter: row.username ?? undefined, context,
    }
  })
  return { ...range(rows), reports }
}

type GameRow = Range & Account & { schema: string; data: string | null; corp: string | null; runner: string | null }

async function games(db: Client, { query, page, asOf, now, order, kind, outcome, recent, user }:
  Filter & Pick<AdminRequest, 'outcome' | 'recent' | 'user'>) {
  // Parse each candidate's metadata once in PostgreSQL. Browse retained
  // recordings globally, keeping expired results in individual histories.
  // Preserve the account header even when its filter has no matching rows.
  const { rows } = await db.query<GameRow>(`
    WITH player AS (
      SELECT a.owner, a.username, a.created, admins.owner IS NOT NULL AS admin
      FROM accounts a LEFT JOIN admin_accounts admins ON admins.owner=a.owner
      WHERE $2::text IS NOT NULL AND encode(sha256(convert_to('admin-user:' || a.owner, 'UTF8')), 'hex')=$2
    ), candidates AS MATERIALIZED (
      SELECT m.id, g.at, coalesce(g."lastActiveAt", g.at) AS activity,
        ($3::text IS NULL OR (g.winner IS NULL)=($3='live'))
        AND ($7='' OR $7=CASE
          WHEN g.room IS NULL AND (m.c='AI' OR m.r='AI') THEN 'solo'
          WHEN g.room IS NOT NULL AND g.listed IS NOT TRUE AND g."publicSeats" IS NOT TRUE THEN 'private'
          ELSE 'public' END)
        AND ($8::bigint IS NULL OR coalesce(g."lastActiveAt", g.at)>$8)
        AND ($4='' OR strpos(lower(concat_ws(' ', m.id, g.title,
          '@' || (g.seats#>>'{corp,name}'), '@' || (g.seats#>>'{runner,name}'))),lower($4))>0) AS hit
      FROM matches m CROSS JOIN LATERAL json_to_record(m.data::json) AS g(
        at bigint, "lastActiveAt" bigint, title text, seats json, winner text, room text, listed boolean, "publicSeats" boolean,
        "guestExpiresAt" bigint, "openExpiresAt" bigint, "replayExpiresAt" bigint, "replayExpired" boolean)
      WHERE ($2 IS NULL OR m.c=(SELECT owner FROM player) OR m.r=(SELECT owner FROM player))
        AND g.at<=$5 AND (g."guestExpiresAt" IS NULL OR g."guestExpiresAt">$6)
        AND (g.winner IS NOT NULL OR g."openExpiresAt" IS NULL OR g."openExpiresAt">$6)
        AND ($2 IS NOT NULL OR g.winner IS NULL OR
          (g."replayExpired" IS NOT TRUE AND (g."replayExpiresAt" IS NULL OR g."replayExpiresAt">$6)))
    ) ${pagination(order)}
    SELECT current_schema() AS schema, b.page, b.total, b.available AS games, player.*, m.data, c.owner AS corp, r.owner AS runner
    FROM bounds b LEFT JOIN player ON true LEFT JOIN chosen p ON true LEFT JOIN matches m ON m.id=p.id
    LEFT JOIN accounts c ON c.owner=m.c LEFT JOIN accounts r ON r.owner=m.r
    ORDER BY ${order}`, [page, user, outcome, query, asOf, now, kind, recent ? now - recentActivityWindow : null])
  check(!user || rows[0].owner, 'This account is unavailable.')
  const games: AdminGame[] = []
  // Presence belongs to signed-in players. Guest and AI seats have no
  // meaningful online count, and a single player can occupy both seats.
  const seats = new Map<AdminGame, string[]>()
  for (const row of rows) {
    if (!row.data) continue
    const m: Match = JSON.parse(row.data)
    const { id, title, at, revision, branch, winner, reason } = m
    const game: AdminGame = {
      id, title, at, lastActiveAt: m.lastActiveAt ?? at, revision, branch, winner, reason,
      corp: m.seats.corp.name, runner: m.seats.runner.name,
      corpId: row.corp ? userId(row.corp) : undefined, runnerId: row.runner ? userId(row.runner) : undefined,
      private: !!m.room && !m.listed && !m.publicSeats, solo: isSolo(m), expired: replayExpired(m, now),
    }
    games.push(game)
    const owners = [...new Set([row.corp, row.runner].filter(owner => owner !== null))]
    if (!winner && owners.length) seats.set(game, owners)
  }
  if (seats.size) {
    const online = await presentOwners(db, clusterChannel(rows[0].schema, 'game'), [...seats.values()].flat())
    for (const [game, owners] of seats) game.online = owners.filter(owner => online.has(owner)).length
  }
  return { ...range(rows), account: user ? account(rows[0]) : undefined, games }
}

// Commands check current membership inside the same transaction.
export async function adminDirectory(db: Client, fields: Fields): Promise<AdminPage> {
  const { section, query, page, closed, user, asOf, sort, kind = '', outcome, recent } = fields
  check(section === 'reports' || section === 'users' || section === 'replays' || section === 'live')
  const sorts = adminSorts[section]
  const selected = sort === undefined ? sorts[0] : sorts.find(([value]) => value === sort)
  check(selected)
  check(typeof kind === 'string' && adminKinds[section].some(([value]) => value === kind))
  check(outcome === undefined || (section === 'replays' && (outcome === 'live' || outcome === 'finished')))
  check(recent === undefined || (section === 'live' && typeof recent === 'boolean'))
  check(plain(query, matchQueryLimit))
  check(typeof page === 'number' && Number.isSafeInteger(page) && page >= 0 && page <= 2147483647)
  check(asOf === undefined || (typeof asOf === 'number' && Number.isSafeInteger(asOf) && asOf >= 0))
  check(closed === undefined || (section === 'reports' && typeof closed === 'boolean'))
  check(user === undefined || ((section === 'replays' || section === 'live') && typeof user === 'string' && /^[0-9a-f]{64}$/.test(user)))
  // The cutoff limits insert drift between pages. It never extends retention.
  const now = Date.now()
  const filter = { page, query: query.trim(), now, asOf: Math.min(now, asOf ?? now), order: orderBy[selected[0]], kind }
  const empty = { asOf: filter.asOf, users: [], games: [], reports: [] }
  if (section === 'reports') return { ...empty, ...await reports(db, filter, !!closed) }
  if (section === 'users') return { ...empty, ...await users(db, filter) }
  return { ...empty, ...await games(db, { ...filter, user, recent, outcome: section === 'live' ? 'live' : outcome }) }
}

export async function closeReport(db: Client, fields: Fields) {
  check(identifier(fields.report))
  const { rows } = await db.query<{ resolved_at: Date }>(`
    UPDATE admin_reports SET resolved_at=coalesce(resolved_at,now()) WHERE id=$1 RETURNING resolved_at`, [fields.report])
  check(rows.length, 'This report is unavailable.')
  return rows[0].resolved_at.getTime()
}
