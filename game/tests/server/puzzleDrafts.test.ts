import { assertFreshOffer } from './savedPosition.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { communityPageSize, isCommunityPuzzle, type CommunityPuzzle, type DraftSummary } from '../../puzzles/author.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { currentCardPool } from '../../engine/poolVersion.ts'
import { matchStore } from '../../server/matchStore.ts'
import { compactFinished, sweepReplays } from '../../server/replayRetention.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, session } from './testServer.ts'

const position = findPuzzle('pocket-change')!
const address = (d: DraftSummary) => ({ draft: d.id, revision: d.revision })

test('Importing a shared puzzle’s JSON preserves its seed, plans and facedown cards in an independent private draft', async t => {
  const { peer } = await localServer(t)
  const author = await peer('author')
  const puzzle = structuredClone(findPuzzle('branch-office')!)
  puzzle.corp.discard = [...(puzzle.corp.discard ?? []), 'hedge_fund', { id: 'hedge_fund', faceup: false }]
  const original = await author.send('savePuzzleDraft', { puzzle })
  const shared = await author.send('publishPuzzle', { ...address(original), visibility: 'public' })
  const exported = (await author.send('puzzleDraft', address(shared))).puzzle
  const copy = await author.send('savePuzzleDraft', { puzzle: exported })
  assert.notEqual(copy.id, shared.id)
  assert.equal(copy.publication, undefined)
  assert.deepEqual((await author.send('puzzleDraft', address(copy))).puzzle, puzzle)
  await author.send('savePuzzleDraft', { ...address(copy), puzzle: { ...exported, title: 'Revised' } })
  assert.deepEqual((await author.send('puzzleDraft', address(shared))).puzzle, puzzle)
  const listing = await author.send('communityPuzzle', { puzzle: shared.publication.id })
  assert.equal(listing.plans, 2)
  for (const field of ['moves', 'replies', 'preferWhen', 'decisions', 'alternatives']) assert.ok(!(field in listing))
  assert.deepEqual(await author.send('communityPuzzles'), [listing])
})

test('An old empty draft starts on the current pool and later edits cannot silently drop the pin', async t => {
  const { peer } = await localServer(t)
  const author = await peer('author')
  const recorded = findPuzzle('cover-charge')!
  const empty = { ...recorded, moves: [] }
  const old = await author.send('savePuzzleDraft', { puzzle: empty })
  const first = await author.send('puzzleDraft', address(old))
  assert.equal(first.puzzle.solutionPool, currentCardPool)
  const recordedNow = { ...first.puzzle, moves: recorded.moves }
  const saved = await author.send('savePuzzleDraft', { ...address(first), puzzle: recordedNow })
  const edited = await author.send('savePuzzleDraft', { ...address(saved), puzzle: { ...recorded, title: 'Revised' } })
  assert.equal((await author.send('puzzleDraft', address(edited))).puzzle.solutionPool, currentCardPool)

  const fork = await author.send('savePuzzleDraft', { puzzle: { ...empty, alternatives: [{ moves: recorded.moves }] } })
  assert.equal((await author.send('puzzleDraft', address(fork))).puzzle.solutionPool, undefined)
})

test('Opening and saving a migrated recording preserves its edition, private link and snapshot', async t => {
  const { peer, db } = await localServer(t)
  const author = await peer('author')
  const { solutionVersion, ...puzzle } = findPuzzle('cover-charge')!
  const old = await author.send('savePuzzleDraft', { puzzle })
  const shared = await author.send('publishPuzzle', { ...address(old), visibility: 'link' })
  const reopened = await author.send('puzzleDraft', address(shared))
  assert.deepEqual(reopened.puzzle, { ...puzzle, solutionVersion })
  const resaved = await author.send('savePuzzleDraft', { ...address(reopened), puzzle: reopened.puzzle })
  assert.deepEqual(resaved.publication, shared.publication)
  const updated = await author.send('savePuzzleDraft', { ...address(resaved), puzzle: { ...reopened.puzzle, title: 'Revised' } })
  assert.equal(updated.publication.current, false)
  const { rows } = await db.query('SELECT definition, published FROM puzzle_drafts WHERE id=$1', [old.id])
  assert.deepEqual(rows[0].published, puzzle)
  assert.equal(rows[0].definition.solutionVersion, solutionVersion)
})

test('Drafts stay private and edits do not affect the shared puzzle until a verified edition replaces it', async t => {
  const { peer, db } = await localServer(t)
  const author = await peer('author')
  const other = await peer('other')
  const original = await author.send('puzzles')
  const p = { ...position, title: 'The original', hints: ['', ''], insight: '' }
  const created = await author.send('savePuzzleDraft', { puzzle: p, owner: 'other' }, 'save')
  assert.deepEqual(await author.send('savePuzzleDraft', { puzzle: p, owner: 'other' }, 'save'), created)
  assert.deepEqual(await other.send('puzzleDrafts'), [])
  assert.deepEqual((await author.send('puzzleDraft', address(created))).puzzle, p)
  for (const op of ['puzzleDraft', 'deletePuzzleDraft', 'publishPuzzle', 'savePuzzleDraft'])
    await assert.rejects(other.send(op, { ...address(created), puzzle: p, visibility: 'public' }), /available/)
  await assert.rejects(other.send('solo', { puzzle: created.id }), /Unknown puzzle/)

  const grant = { ...address(created), visibility: 'link' }
  const shared = await author.send('publishPuzzle', grant, 'grant')
  const { id: puzzle, key: puzzleKey } = shared.publication
  assert.ok(isCommunityPuzzle(puzzle))
  assert.match(puzzleKey, /^[\w-]{43}$/)
  assert.deepEqual(await author.send('publishPuzzle', grant, 'grant'), shared)
  const stored = await db.query("SELECT result FROM receipts WHERE id='grant'")
  assert.ok(!stored.rows[0].result.includes(puzzleKey))
  assert.deepEqual(await other.send('communityPuzzles'), [])
  for (const op of ['solo', 'communityPuzzle']) {
    await assert.rejects(other.send(op, { puzzle }), /available/)
    await assert.rejects(other.send(op, { puzzle, puzzleKey: 'wrong' }), /available/)
  }
  const listing = await other.send('communityPuzzle', { puzzle, puzzleKey })
  assert.equal(listing.author, 'author')
  assert.deepEqual(listing.hints, p.hints)
  assert.equal(listing.insight, '')
  for (const field of ['moves', 'runner', 'corp', 'key', 'publication', 'owner']) assert.ok(!(field in listing))
  await assert.rejects(author.send('savePuzzleDraft', { ...address(created), puzzle: p }), /changed/)
  await assert.rejects(author.send('savePuzzleDraft', { ...address(shared), puzzle: { ...p, id: 'another-seed' } }), /Invalid puzzle/)

  const publicDraft = await author.send('publishPuzzle', { ...address(shared), visibility: 'public' })
  assert.equal(publicDraft.publication.id, puzzle)
  assert.equal(publicDraft.publication.key, undefined)
  assert.equal(listing.public, false)
  assert.deepEqual(await other.send('communityPuzzles'), [{ ...listing, public: true }])
  const rotated = await author.send('publishPuzzle', { ...address(publicDraft), visibility: 'link' })
  assert.notEqual(rotated.publication.key, puzzleKey)
  await assert.rejects(other.send('communityPuzzle', { puzzle, puzzleKey }), /available/)
  await assert.rejects(author.send('publishPuzzle', grant, 'grant'), /changed/)
  const edited = await author.send('savePuzzleDraft', {
    ...address(rotated), puzzle: { ...p, title: 'Edited', hints: [position.hints[0]] },
  })
  assert.equal(edited.publication.current, false)
  assert.equal((await author.send('communityPuzzle', { puzzle })).title, p.title)
  const updated = await author.send('publishPuzzle', { ...address(edited), visibility: 'public' })
  assert.notEqual(updated.publication.id, puzzle)
  assert.equal(updated.publication.current, true)
  const entries: CommunityPuzzle[] = await other.send('communityPuzzles')
  assert.deepEqual(entries.map(l => l.title), ['Edited'])
  assert.deepEqual(entries[0].hints, [position.hints[0], ''])
  await assert.rejects(other.send('solo', { puzzle, puzzleKey: rotated.publication.key }), /available/)
  const unfinished = await author.send('savePuzzleDraft', { ...address(updated), puzzle: { ...p, moves: p.moves.slice(0, -1) } })
  await assert.rejects(author.send('publishPuzzle', { ...address(unfinished), visibility: 'public', verified: true }), /winning solution/)
  await author.send('publishPuzzle', { ...address(unfinished), visibility: 'private' })
  assert.deepEqual(await other.send('communityPuzzles'), [])
  assert.deepEqual(await other.send('puzzles'), original)
})

test('A guest keeps their own edition across replicas and revocation without disclosing the grant or the solution', async t => {
  const { left, right, a, db } = await accountNodes(t)
  const cookie = (await a('account')).guestCookie
  const guest = await left.browserGuest(cookie)
  const resumed = await right.browserGuest(cookie)
  const stranger = await right.peer('stranger')
  const author = await right.peer('author')
  for (const op of ['puzzleDrafts', 'puzzleDraft', 'savePuzzleDraft', 'deletePuzzleDraft', 'publishPuzzle', 'puzzleAuthorPlay'])
    await assert.rejects(guest.send(op, { puzzle: position, mode: 'edit' }), /Sign in/)
  const title = '@work {card}'
  const created = await author.send('savePuzzleDraft', { puzzle: { ...position, title } })
  const shared = await author.send('publishPuzzle', { ...address(created), visibility: 'link' })
  const { id: puzzle, key: puzzleKey } = shared.publication
  await assert.rejects(guest.send('solo', { puzzle }), /available/)
  const [match, second] = await Promise.all([guest, resumed].map(p => p.send('solo', { puzzle, puzzleKey })))
  assert.equal(second, match)
  const opening = await guest.send('watch', { match })
  assert.equal(opening.brief.puzzle, puzzle)
  assert.ok(!JSON.stringify(opening).includes(puzzleKey))
  assert.equal((await matchStore(db).get('matches', match)).seed, 'puzzle/' + position.id)
  await author.send('deletePuzzleDraft', address(shared))
  assert.equal(await resumed.send('solo', { puzzle }), match)
  assert.equal((await resumed.send('communityPuzzle', { puzzle })).title, title)
  assert.deepEqual((await resumed.send('watch', { match })).view, opening.view)
  for (const op of ['solo', 'communityPuzzle', 'watch', 'puzzleSolution', 'spectate'])
    await assert.rejects(stranger.send(op, { puzzle, puzzleKey, match }))
  const tape = await resumed.send('puzzleSolution', { match })
  assertFreshOffer(tape.views[0], opening.view)
  assert.equal(tape.views.at(-1).winner, position.side)
  await session(match).move(guest, 'concede')
  await db.query("UPDATE matches SET data=jsonb_set(data::jsonb,'{lastActiveAt}','1')::text WHERE id=$1", [match])
  assert.equal(await matchStore(db).write(() => compactFinished(db, match)), true)
  assert.equal(await guest.send('solo', { puzzle }), match)
  await assert.rejects(resumed.send('solo', { puzzle, puzzleKey, restartPuzzle: match }), /available/)
  assert.equal((await resumed.send('communityPuzzle', { puzzle })).title, title)
  assert.equal((await resumed.send('puzzleSolution', { match })).views.at(-1).winner, position.side)
  await db.query("UPDATE matches SET data=jsonb_set(data::jsonb,'{guestExpiresAt}','1')::text WHERE id=$1", [match])
  await assert.rejects(guest.send('communityPuzzle', { puzzle }), /available/)
  await matchStore(db).write(() => sweepReplays(db))
  assert.equal((await db.query('SELECT 1 FROM puzzle_snapshots WHERE match_id=$1', [match])).rowCount, 0)
})

test('Public pages omit unlisted editions and keep older puzzles reachable when new ones arrive', async t => {
  const { peer, db } = await localServer(t)
  const author = await peer('author')
  const created = await author.send('savePuzzleDraft', { puzzle: position })
  await db.query(`
    INSERT INTO puzzle_drafts(id, owner, definition, edition, published, published_at)
    SELECT gen_random_uuid(), owner, definition, 'user-' || gen_random_uuid(), definition, now()
    FROM puzzle_drafts CROSS JOIN generate_series(1, $2) WHERE id=$1`,
    [created.id, communityPageSize + 1])
  const link = await author.send('publishPuzzle', { ...address(created), visibility: 'link' })
  const first: CommunityPuzzle[] = await author.send('communityPuzzles')
  assert.equal(first.length, communityPageSize)
  const current = await author.send('publishPuzzle', { ...address(link), visibility: 'public' })
  const rest: CommunityPuzzle[] = await author.send('communityPuzzles', { before: first.at(-1)!.id })
  const ids = new Set([...first, ...rest].map(p => p.id))
  assert.equal(ids.size, communityPageSize + 1)
  assert.ok(!ids.has(current.publication.id))
  assert.equal((await author.send('communityPuzzles'))[0].id, current.publication.id)
})
