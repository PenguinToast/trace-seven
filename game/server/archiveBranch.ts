import type { Client } from 'pg'
import { queryArchive } from './boardStorage.ts'
import { readBoardPosition, type ArchivePosition, type Archived } from './positionCodec.ts'
import { archiveSlice } from './queues.ts'
import type { Step } from './recording.ts'
import { afterRevision } from './timeline.ts'
import { traceStep, traceSync } from './tracing.ts'
import { check } from './validation.ts'

type Link = Pick<Step, 'rev' | 'parent'>
type Row = Link & Pick<Step, 'frame'>
type Visit<T> = (step: T, saved: Archived, base: ArchivePosition) => void
export type Reconstruction = { steps: number; cold: boolean }
const broken = 'This recording is incomplete.'

// The caller already resolved this branch in the read transaction. Use
// indexed ranges on straight runs and explicit revisions across forks.
export async function branchFrames(db: Client, id: string, links: readonly Link[]) {
  if (!links.length) return []
  const first = links[0].rev
  const last = links.at(-1)!.rev
  const { rows } = last - first + 1 === links.length
    ? await queryArchive<Row>(db, 'SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev BETWEEN $2 AND $3 ORDER BY rev', [id, first, last])
    : await queryArchive<Row>(db, 'SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[]) ORDER BY rev', [id, links.map(d => d.rev)])
  check(rows.length === links.length, broken)
  for (const [i, row] of rows.entries()) {
    check(row.rev === links[i].rev && row.parent === links[i].parent, broken)
    check(row.frame.length, 'This position was removed when the match was rewound.')
  }
  return rows
}

async function fold<T extends Link>(db: Client, id: string, links: T[], visit: Visit<T>, base?: ArchivePosition) {
  const rows = await branchFrames(db, id, links)
  function apply(row: Row, i: number) {
    check(row.parent === (base?.rev ?? -1), broken)
    const { saved, position } = readBoardPosition(row.frame, row.rev, base)
    base = position
    visit(links[i], saved, base)
  }
  const pause = archiveSlice()
  if (!pause) traceSync('game.expand', () => rows.forEach(apply))
  else await traceStep('game.expand', async () => {
    for (const [i, row] of rows.entries()) {
      await pause()
      apply(row, i)
    }
  })
  return base!
}

// A cursor belongs to one branch. Even a short cold page needs preceding
// deltas, but only the requested window needs projection. Keep one base
// and stream each checked position to the caller without buffering views.
export function branchCursor(db: Client, id: string, base?: ArchivePosition) {
  return async <T extends Link>(path: T[], from: number, end: number, visit: Visit<T>, work?: Reconstruction) => {
    const start = afterRevision(path, base?.rev ?? -1)
    check(start <= from && from < end && end <= path.length, broken)
    const first = path[from].rev
    for (let i = start; i < end; i += 256) {
      const links = path.slice(i, Math.min(end, i + 256))
      base = await fold(db, id, links, (link, saved, position) => {
        if (link.rev >= first) visit(link, saved, position)
      }, base)
    }
    if (work) {
      work.steps += end - start
      work.cold ||= start === 0
    }
  }
}

export async function visitBranch<T extends Link>(db: Client, id: string, path: T[], visit: Visit<T>) {
  const read = branchCursor(db, id)
  for (let i = 0; i < path.length; i += 64)
    await read(path, i, Math.min(i + 64, path.length), visit)
}
