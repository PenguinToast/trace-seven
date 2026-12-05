import type { Client } from 'pg'
import { adminPageSize, type AdminGame, type AdminPage, type AdminReport, type AdminUser } from '../admin.ts'
import { guestExpired, matchQueryLimit, replayExpired } from '../protocol.ts'
import { digest } from './accounts/credentials.ts'
import { isSolo, type Match } from './model.ts'
import { check, identifier, plain, type Fields } from './validation.ts'

// Keep links valid across renames without sending an account's owner or
// the private reporter digest to the browser.
const userId = (owner: string) => digest('admin-user:' + owner)
const limit = adminPageSize + 1

type Account = { owner: string; username: string; created: Date; admin: boolean; games: number }
function account(row: Account): AdminUser {
  return {
    id: userId(row.owner), name: row.username, created: row.created.getTime(),
    role: row.admin ? 'admin' : 'player', games: row.games,
  }
}

async function accounts(db: Client, query: string, offset: number, now: number, user?: string) {
  // Only count games for accounts on this page. A claimed guest game has
  // its expiry removed, but an already-expired game cannot be claimed.
  const { rows } = await db.query<Account>(`
    SELECT a.owner, a.username, a.created, admins.owner IS NOT NULL AS admin,
      (SELECT count(*)::int FROM matches WHERE (c=a.owner OR r=a.owner)
        AND coalesce((data::json->>'guestExpiresAt')::bigint > $1, true)) AS games
    FROM accounts a LEFT JOIN admin_accounts admins ON admins.owner=a.owner
    WHERE ($2::text IS NULL OR encode(sha256(convert_to('admin-user:' || a.owner, 'UTF8')), 'hex')=$2)
      AND strpos(lower('@' || a.username),lower($3))>0
    ORDER BY a.created DESC, a.owner DESC LIMIT ${limit} OFFSET $4`, [now, user, query, offset])
  return rows
}

type ReportRow = {
  id: string; created_at: Date; resolved_at: Date | null; description: string; context: AdminReport['context']
  owner: string | null; username: string | null; data: string | null; recorded: boolean
}

async function reports(db: Client, query: string, offset: number, now: number, closed: boolean): Promise<AdminReport[]> {
  const { rows } = await db.query<ReportRow>(`
    SELECT b.id, b.created_at, b.resolved_at, b.description, b.context, a.owner, a.username, m.data,
      coalesce(octet_length(s.frame)>0,false) AS recorded
    FROM admin_reports b LEFT JOIN accounts a
      ON encode(sha256(convert_to('bug-report:' || a.owner,'UTF8')),'hex')=b.reporter
    LEFT JOIN matches m ON m.id=b.context#>>'{position,match}'
    LEFT JOIN steps s ON s.id=m.id AND s.rev=coalesce(
      b.context#>>'{position,revision}', b.context#>>'{position,step}')::int
    WHERE (b.resolved_at IS NOT NULL)=$1
      AND ($2='' OR strpos(lower(concat_ws(' ', b.id, b.description, '@' || a.username,
        b.context->>'page', b.context#>>'{position,match}')),lower($2))>0)
    ORDER BY b.created_at DESC, b.id DESC LIMIT ${limit} OFFSET $3`, [closed, query, offset])
  return rows.map(row => {
    const { context } = row
    if (context.position) {
      const m: Match | null = row.data ? JSON.parse(row.data) : null
      const expired = !m || guestExpired(m, now) || replayExpired(m, now)
      context.position.status = expired ? 'expired' : m.winner ? 'finished' : 'live'
      // A rewind before submission may have already discarded the line.
      context.position.recorded = !expired && row.recorded
    }
    return {
      id: row.id, description: row.description, created: row.created_at.getTime(), closed: row.resolved_at?.getTime(),
      user: row.owner ? userId(row.owner) : undefined, reporter: row.username ?? undefined, context,
    }
  })
}

async function games(db: Client, query: string, offset: number, now: number, live: boolean, owner?: string): Promise<AdminGame[]> {
  // Parse each candidate's metadata once in PostgreSQL. Browse retained
  // recordings globally, keeping expired results in individual histories.
  const { rows } = await db.query<{ data: string; corp: string | null; runner: string | null }>(`
    SELECT m.data, c.owner AS corp, r.owner AS runner
    FROM matches m CROSS JOIN LATERAL json_to_record(m.data::json) AS g(
      at bigint, title text, seats json, winner text, "guestExpiresAt" bigint, "replayExpiresAt" bigint, "replayExpired" boolean)
    LEFT JOIN accounts c ON c.owner=m.c LEFT JOIN accounts r ON r.owner=m.r
    WHERE ($1::text IS NULL OR m.c=$1 OR m.r=$1)
      AND (g."guestExpiresAt" IS NULL OR g."guestExpiresAt">$2)
      AND (NOT $3 OR g.winner IS NULL)
      AND ($1 IS NOT NULL OR g.winner IS NULL OR
        (g."replayExpired" IS NOT TRUE AND (g."replayExpiresAt" IS NULL OR g."replayExpiresAt">$2)))
      AND ($4='' OR strpos(lower(concat_ws(' ', m.id, g.title,
        '@' || (g.seats#>>'{corp,name}'), '@' || (g.seats#>>'{runner,name}'))),lower($4))>0)
    ORDER BY g.at DESC, m.id DESC LIMIT ${limit} OFFSET $5`, [owner, now, live, query, offset])
  return rows.map(row => {
    const m: Match = JSON.parse(row.data)
    const { id, title, at, revision, branch, winner, reason } = m
    return {
      id, title, at, revision, branch, winner, reason,
      corp: m.seats.corp.name, runner: m.seats.runner.name,
      corpId: row.corp ? userId(row.corp) : undefined, runnerId: row.runner ? userId(row.runner) : undefined,
      private: !!m.room && !m.listed, solo: isSolo(m), expired: replayExpired(m, now),
    }
  })
}

// Commands check current membership inside the same transaction.
export async function adminDirectory(db: Client, fields: Fields): Promise<AdminPage> {
  const { section, query, page, closed, user } = fields
  check(plain(query, matchQueryLimit))
  check(typeof page === 'number' && Number.isSafeInteger(page) && page >= 0 && page <= 2147483647)
  check(closed === undefined || (section === 'reports' && typeof closed === 'boolean'))
  check(user === undefined || ((section === 'replays' || section === 'live') && typeof user === 'string' && /^[0-9a-f]{64}$/.test(user)))
  const now = Date.now(), offset = page * adminPageSize, term = query.trim()
  const result: AdminPage = { page, more: false, users: [], games: [], reports: [] }
  if (section === 'reports') result.reports = await reports(db, term, offset, now, !!closed)
  else if (section === 'users') result.users = (await accounts(db, term, offset, now)).map(account)
  else {
    check(section === 'replays' || section === 'live')
    const player = user ? (await accounts(db, '', 0, now, user))[0] : undefined
    check(!user || player, 'This account is unavailable.')
    if (player) result.account = account(player)
    result.games = await games(db, term, offset, now, section === 'live', player?.owner)
  }
  for (const items of [result.reports, result.games, result.users]) {
    if (items.length > adminPageSize) {
      result.more = true
      items.pop()
    }
  }
  return result
}

export async function closeReport(db: Client, fields: Fields) {
  check(identifier(fields.report))
  const { rows } = await db.query<{ resolved_at: Date }>(`
    UPDATE admin_reports SET resolved_at=coalesce(resolved_at,now()) WHERE id=$1 RETURNING resolved_at`, [fields.report])
  check(rows.length, 'This report is unavailable.')
  return rows[0].resolved_at.getTime()
}
