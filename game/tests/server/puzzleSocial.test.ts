import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { findPuzzle } from '../../puzzles/index.ts'
import type { DraftSummary } from '../../puzzles/author.ts'
import { puzzleCommentPageSize, type PuzzleComments } from '../../puzzles/social.ts'
import { accountNodes } from './publicServer.ts'
import { localServer } from './testServer.ts'

const official = 'pocket-change'
const address = (d: DraftSummary) => ({ draft: d.id, revision: d.revision })

test('Only public editions have a discussion, even for someone who kept a playable copy', async t => {
  const { left, right, a, db } = await accountNodes(t)
  const guest = await left.browserGuest((await a('account')).guestCookie)
  const author = await left.peer('author')
  const player = await right.peer('player')
  const definition = findPuzzle(official)!
  const draft = await author.send('savePuzzleDraft', { puzzle: definition })
  const shared = await author.send('publishPuzzle', { ...address(draft), visibility: 'public' })
  const puzzle = shared.publication.id
  await player.send('solo', { puzzle })
  await player.send('postPuzzleComment', { puzzle, text: 'My first solve!' }, 'retry')
  await player.send('postPuzzleComment', { puzzle, text: 'My first solve!' }, 'retry')
  const stats = await guest.send('puzzleStats', { puzzles: [puzzle] })
  assert.equal(stats[puzzle].comments, 1)
  assert(!JSON.stringify(stats).includes('My first solve!'))
  const { comments } = await guest.send('puzzleComments', { puzzle })
  assert.equal(comments[0].name, 'player')
  assert.equal(comments[0].canDelete, false)
  assert.equal(comments[0].owner, undefined)
  await assert.rejects(guest.send('postPuzzleComment', { puzzle, text: 'hello' }), /Sign in/)
  const n = comments[0].n
  await author.send('deletePuzzleComment', { puzzle, n })
  await author.send('postPuzzleComment', { puzzle, text: 'Author tip' })
  const tip = (await player.send('puzzleComments', { puzzle })).comments[0]
  assert(tip.author && !tip.canDelete)
  await assert.rejects(player.send('deletePuzzleComment', { puzzle, n: tip.n, author: true }), /available/)
  const link = await author.send('publishPuzzle', { ...address(shared), visibility: 'link' })
  assert.equal((await player.send('communityPuzzle', { puzzle })).public, false)
  assert.deepEqual(await player.send('puzzleStats', { puzzles: [puzzle] }), {})
  for (const op of ['puzzleComments', 'postPuzzleComment'])
    await assert.rejects(player.send(op, { puzzle, text: 'Hidden', puzzleKey: link.publication.key }), /available/)
  const edit = await author.send('savePuzzleDraft', { ...address(link), puzzle: { ...definition, title: 'Revised' } })
  const newEdition = (await author.send('publishPuzzle', { ...address(edit), visibility: 'public' })).publication.id
  assert.notEqual(newEdition, puzzle)
  assert.equal((await db.query('SELECT n FROM puzzle_comments WHERE puzzle=$1', [puzzle])).rowCount, 0)
  assert.deepEqual(await guest.send('puzzleComments', { puzzle: newEdition }), { comments: [], more: false })
  assert.equal((await player.send('communityPuzzle', { puzzle })).public, false)
})

test('Comments paginate across new posts, and deletion checks current ownership or admin membership', async t => {
  const { peer, db } = await localServer(t)
  const writer = await peer('writer'), reader = await peer('reader')
  const puzzle = official
  await db.query(`INSERT INTO puzzle_comments(puzzle,owner,text,created_at)
    SELECT $1, owner, i::text, now() - interval '1 day' FROM accounts, generate_series(1,$2::int) i
    WHERE username='writer' ORDER BY i`, [puzzle, puzzleCommentPageSize + 1])
  const first: PuzzleComments = await reader.send('puzzleComments', { puzzle })
  assert(first.more && first.comments.length === puzzleCommentPageSize)
  await writer.send('postPuzzleComment', { puzzle, text: 'New comment' })
  const before = first.comments.at(-1)!.n
  const rest: PuzzleComments = await reader.send('puzzleComments', { puzzle, before })
  assert.deepEqual(rest.comments.map(c => c.text), ['1'])
  assert(!rest.more)
  await writer.send('deletePuzzleComment', { puzzle, n: before })
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='reader'")
  const n = rest.comments[0].n
  assert((await reader.send('puzzleComments', { puzzle, before })).comments[0].canDelete)
  await reader.send('deletePuzzleComment', { puzzle, n })
  await db.query('DELETE FROM admin_accounts')
  await assert.rejects(reader.send('deletePuzzleComment', { puzzle, n: first.comments[0].n }), /available/)
  for (let i = 0; i < 4; i++) await writer.send('postPuzzleComment', { puzzle, text: 'Comment ' + i })
  await assert.rejects(writer.send('postPuzzleComment', { puzzle: 'branch-office', text: 'Another' }), /wait/)
})

test('Deleting a draft checks the locked revision and retires its discussion exactly once across replicas', async t => {
  const { left, right, db } = await accountNodes(t)
  const author = await left.peer('author'), other = await right.peer('reader')
  const second = await right.signed('author', author.cookie)
  const created = await author.send('savePuzzleDraft', { puzzle: findPuzzle(official)! })
  const shared = await author.send('publishPuzzle', { ...address(created), visibility: 'public' })
  const puzzle = shared.publication.id
  await other.send('postPuzzleComment', { puzzle, text: 'A clue' })
  const op = 'deletePuzzleDraft'
  await assert.rejects(other.send(op, { draft: shared.id }), /no longer available/)
  await assert.rejects(author.send(op, address(created)), /This draft changed/)
  await assert.rejects(author.send(op, { draft: shared.id, revision: String(shared.revision) }), /This draft changed/)
  assert.equal((await other.send('puzzleComments', { puzzle })).comments.length, 1)
  const remove = () => author.send(op, address(shared), 'retire')
  assert.deepEqual(await Promise.all([remove(), second.send(op, address(shared), 'retire')]), [null, null])
  assert.equal(await remove(), null)
  await assert.rejects(author.send(op, address(created), 'retire'), /Request ID already used/)
  assert.equal((await db.query('SELECT FROM puzzle_comments WHERE puzzle=$1', [puzzle])).rowCount, 0)
  assert.deepEqual(await author.send('puzzleDrafts'), [])
  await assert.rejects(other.send('postPuzzleComment', { puzzle, text: 'Late clue' }), /no longer available/)
})

test('Replicas share comment receipts and check the original session before replay', { timeout: 20_000 }, async t => {
  const { left, right, db } = await accountNodes(t)
  const a = await left.peer('writer')
  const b = await right.signed('writer', a.cookie)
  const fields = { puzzle: official, text: '  One\n\tcomment  ' }
  const post = 'postPuzzleComment'
  assert.deepEqual(await Promise.all([a.send(post, fields, 'once'), b.send(post, fields, 'once')]), [null, null])
  assert.deepEqual((await db.query('SELECT text FROM puzzle_comments')).rows, [{ text: 'One\n\tcomment' }])
  await assert.rejects(a.send(post, { ...fields, text: '' }, 'once'), /Request ID already used/)
  await assert.rejects(b.send(post, { ...fields, connectionId: 'old' }, 'missing'), /confirm the previous request/)
  for (const text of ['  ', 'hidden\u202e', 'a\u0000b', '🂡'.repeat(251)])
    await assert.rejects(a.send(post, { ...fields, text }), /Enter a message/)
  assert.equal((await db.query('SELECT FROM receipts')).rowCount, 1)
  const closed = once(b.ws, 'close')
  await db.query("DELETE FROM sessions WHERE owner=(SELECT owner FROM accounts WHERE username='writer')")
  b.ws.send(JSON.stringify({ op: post, ...fields, id: 'once' }))
  assert.equal((await closed)[0], 4001)
})

test('Disconnect before commit rolls back both comment and receipt', { timeout: 20_000 }, async t => {
  const { peer, db } = await localServer(t)
  const writer = await peer('writer')
  await writer.send('roomDefaults')
  await db.query('BEGIN')
  try {
    // Let the INSERT into puzzle_comments finish but block the receipt.
    await db.query('LOCK TABLE receipts IN SHARE MODE')
    writer.ws.send(JSON.stringify({ op: 'postPuzzleComment', puzzle: official, text: 'Cancelled', id: 'pending' }))
    const until = Date.now() + 4000
    while (!(await db.query(`SELECT FROM pg_locks WHERE relation='receipts'::regclass
      AND mode='RowExclusiveLock' AND NOT granted`)).rowCount) {
      assert.ok(Date.now() < until, 'The server did not reach the receipt write')
      await delay(10)
    }
    const closed = once(writer.ws, 'close')
    writer.ws.close()
    await closed
  } finally {
    await db.query('ROLLBACK')
  }
  // Wait for the in-flight command to release its receipt lock.
  await db.query(`SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || owner, 0))
    FROM accounts WHERE username='writer'`)
  assert.equal((await db.query('SELECT FROM receipts')).rowCount, 0)
  assert.equal((await db.query('SELECT FROM puzzle_comments')).rowCount, 0)
})
