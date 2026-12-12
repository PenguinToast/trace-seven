import assert from 'node:assert/strict'
import test from 'node:test'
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
