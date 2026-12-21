import type { Client } from 'pg'
import { playbackCompactor, readStored, type ArchiveBase } from './boardStorage.ts'
import type { Match } from './model.ts'
import type { Step } from './recording.ts'
import { check } from './validation.ts'

type Link = Pick<Step, 'rev' | 'parent'>
type Node = Link & { children: Node[]; size: number; remaining: number; base?: ArchiveBase }
const broken = 'This recording is incomplete.'

// Include every retained branch, even a pinned report beyond the current
// head. Visit smaller subtrees first so only logarithmically many expanded
// fork positions can be waiting for another child. A straight line needs one.
function recordingTree(links: Link[]) {
  const nodes = new Map<number, Node>()
  for (const link of links) nodes.set(link.rev, { ...link, children: [], size: 1, remaining: 0 })
  const root = nodes.get(0)
  check(root?.parent === -1, broken)
  // The SQL reader orders children before parents.
  for (const node of nodes.values()) {
    if (node === root) continue
    const parent = nodes.get(node.parent)
    check(parent && parent.rev < node.rev, broken)
    parent.children.push(node)
    parent.remaining++
    parent.size += node.size
  }
  const order: number[] = [], pending = [root]
  while (pending.length) {
    const node = pending.pop()!
    order.push(node.rev)
    for (const child of node.children.sort((a, b) => b.size - a.size)) pending.push(child)
  }
  return { nodes, order }
}

// Verify and compress before locking the result. Keep only compressed
// output and the bases required for the next batch or a pinned fork.
export async function preparePlayback(db: Client, m: Match) {
  check(m.winner && !m.replayExpired, broken)
  const links = await db.query<Link>(
    'SELECT rev,parent FROM steps WHERE id=$1 AND octet_length(frame)>0 ORDER BY rev DESC', [m.id])
  const { nodes, order } = recordingTree(links.rows)
  check(nodes.has(m.head), broken)
  const compact = playbackCompactor()
  const batches: { revisions: number[]; frames: Buffer[] }[] = []
  for (let i = 0; i < order.length; i += 64) {
    const revisions = order.slice(i, i + 64)
    const { rows } = await db.query<Step>(`
      SELECT s.rev,s.parent,s.side,s.frame FROM unnest($2::int[]) WITH ORDINALITY AS batch(rev,n)
      JOIN steps s ON s.id=$1 AND s.rev=batch.rev ORDER BY batch.n`, [m.id, revisions])
    check(rows.length === revisions.length, broken)
    const frames = rows.map(({ rev, parent, side, frame }) => {
      const node = nodes.get(rev)!, prior = nodes.get(parent)
      const saved = readStored(frame)
      check(node.parent === parent && (rev === 0 ? saved.playback.kind === 'opening'
        : saved.playback.kind !== 'opening' && saved.playback.actor === side), broken)
      const { base, bytes } = compact(saved, rev, prior?.base)
      if (rev === m.head) check(!base.state.engine && base.boards.corp.winner === m.winner &&
        base.boards.runner.winner === m.winner, broken)
      if (node.remaining) node.base = base
      if (prior && !--prior.remaining) delete prior.base
      return bytes
    })
    batches.push({ revisions, frames })
  }
  return batches
}

export async function writePlayback(db: Client, id: string, batches: Awaited<ReturnType<typeof preparePlayback>>) {
  for (const { revisions, frames } of batches) {
    const result = await db.query(`
      UPDATE steps s SET frame=b.frame FROM unnest($2::int[], $3::bytea[]) AS b(rev,frame)
      WHERE s.id=$1 AND s.rev=b.rev`, [id, revisions, frames])
    check(result.rowCount === revisions.length, broken)
  }
}
