import type { Client } from 'pg'
import { guestExpired, matchErrors, openExpired } from '../protocol.ts'
import { parseStoredMatch, seat, type RoomProfile, type Match, type Room } from './model.ts'
import { refreshSeatNames } from './seatNames.ts'
import { traceMatch, traceStep } from './tracing.ts'
import { check, roomUnavailable } from './validation.ts'

// Both connections load the same validated rows. Only the gameplay writer
// acquires row locks. Session and perspective checks share the read snapshot.
export function matchQueries(db: Client, writing = () => false) {
  type Tables = { matches: Match; rooms: Room }
  async function get<T extends keyof Tables>(table: T, key: string, profiles?: Map<string, RoomProfile>, viewer?: string): Promise<Tables[T]> {
    check(typeof key === 'string')
    const { rows } = await traceStep('db.get', () =>
      db.query('SELECT data FROM ' + table + ' WHERE id=$1' + (writing() ? ' FOR UPDATE' : ''), [key]))
    check(rows[0], table === 'rooms' ? roomUnavailable : 'Table unavailable', 'table_unavailable')
    if (table === 'matches') {
      const match = parseStoredMatch(rows[0].data)
      traceMatch(match, key)
      check(!openExpired(match), viewer && seat(match, viewer) ? matchErrors.expired : 'Table unavailable', 'expired')
      check(!guestExpired(match), 'Table unavailable', 'expired')
      return match as Tables[T]
    }
    const room: Room = JSON.parse(rows[0].data)
    await refreshSeatNames(db, [room], profiles)
    return room as Tables[T]
  }
  function read<T>(apply: () => Promise<T>) {
    return traceStep('db.transaction', () => readTransaction(apply))
  }
  async function readTransaction<T>(apply: () => Promise<T>): Promise<T> {
    // A replay or log can need several queries while another node advances
    // the board. Read the match and all of its frames at one database snapshot.
    await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
    try {
      const result = await apply()
      await traceStep('db.commit', () => db.query('COMMIT'))
      return result
    } catch (error) {
      await traceStep('db.rollback', () => db.query('ROLLBACK'))
      throw error
    }
  }
  return { get, read }
}
