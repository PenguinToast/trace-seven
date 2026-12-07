import { createHash, randomBytes } from 'node:crypto'
import type { Client } from 'pg'
import { recordedPreference } from './historicalMove.ts'
import { bugTextLimit, canViewReplay, guestExpired, playbackVersion, replayExpired, reportPages, type BugReport } from '../protocol.ts'
import { releaseNumber, version } from '../version.ts'
import { branchPath } from './history.ts'
import { brief, seat, type Match } from './model.ts'
import { check, identifier, isRecord, plain, type Fields } from './validation.ts'

function index(n: unknown): n is number {
  return typeof n === 'number' && Number.isSafeInteger(n) && n >= 0
}

type Position = { rev: number; parent: number; retained: boolean; control: string | null }

// The recovery input stores preference changes as controls. Consult only
// these small records, never a translated caption or a decompressed board.
function playbackPosition(path: Position[], move: number) {
  for (const position of path) {
    // A pruned prefix no longer reveals which revisions were controls.
    if (!position.retained) return
    if (position.control) {
      try {
        if (recordedPreference(JSON.parse(position.control))) continue
      } catch { /* Retired inputs remain ordinary playback steps. */ }
    }
    if (move-- === 0) return position
  }
}

async function boardReference(db: Client, owner: string, page: BugReport['page'], position: unknown) {
  if (position === undefined) return
  check((page === 'table' || page === 'replay') && isRecord(position))
  const { match, branch, step, perspective, move, formatVersion } = position
  check(identifier(match) && index(branch) && index(step))
  check(perspective === 'corp' || perspective === 'runner' || perspective === 'omni')
  check(move === undefined || (page === 'replay' && index(move)))
  check(formatVersion === undefined || (formatVersion === playbackVersion && move !== undefined))
  const unavailable = 'This position is unavailable. Remove the match reference and try again.'
  // Serialize pinning the recording with rewinds and the expiry sweep.
  const { rows } = await db.query('SELECT data FROM matches WHERE id=$1 AND (c=$2 OR r=$2) FOR UPDATE', [match, owner])
  check(rows.length, unavailable)
  const m: Match = JSON.parse(rows[0].data)
  const side = seat(m, owner)
  check(side && !guestExpired(m) && !replayExpired(m) && branch <= m.branch && step <= m.revision, unavailable)
  check(perspective === side || (page === 'replay' && canViewReplay(brief(m, side), perspective)), unavailable)

  // The player may have opened the form before a rewind. Follow the
  // captured head, including an abandoned branch, without loading frames.
  const steps = await db.query<Position>(
    `SELECT rev,parent,octet_length(frame)>0 AS retained,
      CASE WHEN $3 AND key LIKE '%"control"%' THEN key END AS control
      FROM steps WHERE id=$1 AND rev<=$2 ORDER BY rev DESC`,
    [match, step, formatVersion === playbackVersion],
  )
  const path = branchPath(steps.rows, step)
  const target = move === undefined ? path.at(-1) : formatVersion === playbackVersion ? playbackPosition(path, move) : path[move]
  check(target, unavailable)
  const revision = target.rev
  // A later rewind normally drops the abandoned frames. Keep this
  // recording in place until ordinary match expiry, without copying it
  // or retaining AI checkpoints. A discarded position still has a label.
  if (target.retained) {
    const head = path.at(-1)!.retained ? step : revision
    await db.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=ANY($2::int[]) AND reported IS NOT TRUE',
      [match, path.filter(d => d.rev <= head).map(d => d.rev)])
  }
  return { match, branch, step, move, formatVersion, perspective, side, revision }
}

// Runs inside the command's receipt transaction. Only allowlisted context
// is written. No game state or report content is returned to other sockets.
export async function submitBugReport(db: Client, owner: string, fields: Fields) {
  const { width, height, build } = fields
  const page = reportPages.find(p => p === fields.page)
  check(page && index(width) && width > 0 && width <= 32768 && index(height) && height > 0 && height <= 32768)
  check(build === undefined || (typeof build === 'string' && /^[0-9a-f]{64}$/.test(build)))
  check(typeof fields.description === 'string')
  const description = fields.description.trim().replace(/\r\n?/g, '\n')
  check(description.length && description.length <= bugTextLimit, 'Enter a description of 1 to ' + bugTextLimit + ' characters.')
  check(plain(description, bugTextLimit, true), 'The description contains unsupported characters. Try typing it again.')

  // Serialize just this player's reports across pods. Use a distinct
  // identifier so the inbox contains no account or guest credentials.
  const reporter = createHash('sha256').update('bug-report:' + owner).digest('hex')
  await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':bug-report'),hashtext($1))", [reporter])
  const { rows } = await db.query(
    "SELECT count(reporter)::int AS total FROM bug_reports WHERE reporter=$1 AND created_at > now() - interval '24 hours'",
    [reporter],
  )
  check(rows[0].total < 10, 'You can send up to 10 reports in 24 hours. Please try again later.')
  const position = await boardReference(db, owner, page, fields.position)
  const context = { page, build, width, height, version, release: releaseNumber, position }
  const id = 'TS-' + randomBytes(8).toString('hex').toUpperCase()
  await db.query('INSERT INTO bug_reports(id,reporter,description,context) VALUES($1,$2,$3,$4)',
    [id, reporter, description, context])
  return id
}
