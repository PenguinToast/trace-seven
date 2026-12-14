import type { Client } from 'pg'
import type { Side, View } from '../types.ts'
import { checkpoint } from './adaptive.ts'
import { storedMatch, type Match } from './model.ts'
import { traceStep } from './tracing.ts'

type Position = {
  parent: number
  side?: Side
  frame: Uint8Array
  decision?: Pick<View, 'turn' | 'phase'>
}

// Valid only for the immediate post-commit publication. Another transaction
// changes xmin. A second write in the same transaction changes ctid.
export type MatchRow = { id: string; xmin: string; ctid: string }

const upsert = `INSERT INTO matches(id,c,r,data) VALUES ($1,$2,$3,$4)
  ON CONFLICT (id) DO UPDATE SET data=excluded.data`
const step = `recorded AS (
  INSERT INTO steps(id,rev,parent,side,frame) VALUES ($1,$5,$6,$7,$8)
)`
// Only the actual parent can supply a checkpoint. Resolve at most one
// reference, including when the previous numeric revision was rewound.
const decision = `indexed AS (
  INSERT INTO decisions(id,rev,turn,phase,memory,memory_rev)
  SELECT $1,$5,$9,$10, CASE WHEN source.memory=$11 THEN NULL ELSE $11 END,
    CASE WHEN source.memory=$11 THEN source.rev END
  FROM (VALUES ($6::int)) AS head(rev)
  LEFT JOIN decisions parent ON parent.id=$1 AND parent.rev=head.rev AND $11::text IS NOT NULL
  LEFT JOIN decisions source ON source.id=parent.id AND source.rev=coalesce(parent.memory_rev,parent.rev)
)`

// The three writes touch different tables. All consume the same revision,
// never each other's uncommitted output. An opening has no decision.
export async function saveMatch(db: Client, m: Match, position?: Position) {
  const data = JSON.stringify(storedMatch(m))
  const values: unknown[] = [m.id, m.seats.corp.owner, m.seats.runner.owner, data]
  let sql = upsert
  if (position) {
    values.push(m.head, position.parent, position.side ?? null, position.frame)
    const move = position.decision
    if (move) values.push(move.turn, move.phase, checkpoint(m))
    sql = move ? `WITH ${step}, ${decision} ${upsert}` : `WITH ${step} ${upsert}`
    sql += ' RETURNING id, xmin::text, ctid::text'
  }
  const { rows } = await traceStep('db.save', () => db.query<MatchRow>(sql, values))
  if (position) return { row: rows[0], data }
}
