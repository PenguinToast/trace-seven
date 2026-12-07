import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync, inflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { cardName, english, joinMessages, msg } from '../../engine/messages.ts'
import { compactReplayVersion } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { promoteReplays } from '../../server/promoteReplays.ts'
import { decode, type Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const displayFields = new Set(['promptMessage', 'pickHintMessage', 'labelMessage', 'logMessages'])
const legacy = (recording: unknown) =>
  JSON.stringify(recording, (k, value) => displayFields.has(k) ? undefined : value)

test('only the acting seat’s exact ordered picks can recover a compact decision', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Historical picks', { level: 1, seed: 'historical-picks' })
  await store.move(game, 'corp', 'hold')
  const step = async (rev: number) => (await db.query('SELECT key,frame FROM steps WHERE id=$1 AND rev=$2', [game.id, rev])).rows[0]
  const previous = JSON.parse(inflateSync((await step(0)).frame).toString())
  const current = await step(1)
  assert.equal(previous.formatVersion, compactReplayVersion)
  previous.menu = ['semantic-a', 'semantic-b']
  const actor = previous.frame.corp
  actor.decision = 'corp'
  // Saved semantic menu order differs from the displayed action array order.
  const cards = [cardName('Sure Gamble'), cardName('Hedge Fund')]
  actor.actions = cards.map((labelMessage, i) => ({ key: '7.' + (1-i), kind: 'select', labelMessage }))
  const setParent = async (value: typeof previous) => {
    const frame = deflateSync(JSON.stringify(value))
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, frame])
    return frame
  }
  const setMove = async (key: string, side = 'corp') =>
    db.query('UPDATE steps SET key=$2,side=$3 WHERE id=$1 AND rev=1', [game.id, key, side])
  const picks = ['semantic-b', 'semantic-a']
  const suffix = ', "recovery": 1.00, "key":"7.1", "parentDigest":' + JSON.stringify(previous.digest) +
    ', "input":' + JSON.stringify({ route: [], choice: picks[0], picks }) + ' }'
  const prefix = '{ "labelMessage" : '
  for (const command of ['Trash', 'Advance']) {
    actor.pickGroup = { commitMessage: msg(command) }
    const parentBytes = await setParent(previous)
    const old = msg(command + ' {0}', msg('@legacy', '· Sure Gamble, Hedge Fund'))
    const key = prefix + JSON.stringify(old) + suffix
    await setMove(key)
    const preview = await promoteReplays(db, { apply: false })
    assert.equal(preview.invalid, 0)
    assert.equal(preview.needsPromotion, 1)
    assert.equal((await step(1)).key, key)
    const applied = await promoteReplays(db, { apply: true })
    assert.equal(applied.updated, 1)
    const expected = joinMessages([msg(command), joinMessages(cards, ', ')])
    assert.equal(english(old), english(expected))
    assert.deepEqual(await step(1), { frame: current.frame, key: prefix + JSON.stringify(expected) + suffix })
    // The wire key refers to the first card. An exported replay must use the
    // whole recovered choice, and only for a viewer allowed to see it.
    const finished = { ...game, winner: 'corp' as const }
    const tape = await store.replay(finished, 'corp', 'corp')
    assert.deepEqual(tape.decisionMessages!.at(-1), joinMessages([msg('corp'), expected]))
    const both = await store.replay(finished, 'runner', 'omni')
    assert.deepEqual(both.decisionMessages, tape.decisionMessages)
    assert.equal((await store.replay(finished, 'runner', 'runner')).decisions.at(-1), 'corp decision')
    assert.deepEqual((await step(0)).frame, parentBytes)
    assert.equal((await promoteReplays(db, { apply: true })).needsPromotion, 0)
  }
  const old = msg('Advance {0}', msg('@legacy', '· Sure Gamble, Hedge Fund'))
  const key = prefix + JSON.stringify(old) + suffix
  // Some earlier writers left the entire selection opaque.
  await setMove(prefix + JSON.stringify(msg('@legacy', english(old))) + suffix)
  assert.equal((await promoteReplays(db, { apply: true })).decisionMessages, 1)
  assert.deepEqual(JSON.parse((await step(1)).key).labelMessage, joinMessages([msg('Advance'), joinMessages(cards, ', ')]))
  const ambiguous = structuredClone(previous)
  ambiguous.frame.corp.actions[1].key = '8.1'
  const stale = structuredClone(previous)
  stale.frame.corp.actions[1].key = '8.0'
  const detached = structuredClone(previous)
  detached.digest = 'another-parent'
  const tooMany = structuredClone(previous)
  tooMany.frame.corp.pickProgress = { picked: ['earlier'], limit: 2 }
  const unknown = structuredClone(previous)
  unknown.menu[1] = 'another-semantic-id'
  const mismatched = structuredClone(previous)
  mismatched.frame.corp.actions.reverse().forEach((action: { key: string }, i: number) => { action.key = '7.' + (1-i) })
  const unstructured = structuredClone(previous)
  unstructured.frame.corp.actions[0].labelMessage = msg('@legacy', 'Sure Gamble')
  for (const [board, side] of [[previous, 'runner'], [ambiguous, 'corp'], [unknown, 'corp'],
    [stale, 'corp'], [detached, 'corp'], [tooMany, 'corp'], [mismatched, 'corp'], [unstructured, 'corp']] as const) {
    await setParent(board)
    await setMove(key, side)
    await promoteReplays(db, { apply: true })
    assert.deepEqual(await step(1), { frame: current.frame, key })
  }
})

test('promotion keeps recovery inputs, pinned branches and each seat’s own log across a rewind', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Old game', { level: 1, seed: 'migrate-replay' })
  await store.move(game, 'corp', 'hold')
  await db.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=1', [game.id])
  await store.move(game, 'corp', 'hold')
  await store.requestRewind(game, 'corp', 0)
  await store.move(game, 'corp', 'funding')
  game.version = 'earlier-engine'
  await store.save(game)

  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  const history = async () => (await db.query('SELECT * FROM decisions WHERE id=$1 ORDER BY rev', [game.id])).rows
  for (const step of await steps()) {
    if (!step.frame.length) continue
    // Start with text-only saves and an opening frame from the transitional
    // writer, which already supplied messages alongside every caption.
    const record = JSON.parse(inflateSync(step.frame).toString())
    assert.equal(record.formatVersion, compactReplayVersion)
    assert(!('log' in record.frame.corp))
    assert(!('label' in record.frame.corp.actions[0]))
    record.frame = decode(step).frame
    delete record.formatVersion
    record.build = game.version
    if (step.rev) record.frame.corp.log.push('Unpublished Corp choice from retired rules')
    record.futureField = { preserved: true }
    if (step.rev) {
      const label = english(JSON.parse(step.key).labelMessage)
      await db.query('UPDATE decisions SET label=$3 WHERE id=$1 AND rev=$2', [game.id, step.rev, label])
    }
    const key = step.rev === 0 ? step.key : step.rev === 1 ? 'retired-input' : legacy(JSON.parse(step.key))
    await db.query('UPDATE steps SET frame=$3,key=$4 WHERE id=$1 AND rev=$2',
      [game.id, step.rev, deflateSync(step.rev ? legacy(record) : JSON.stringify(record), { level: 1 }), key])
  }
  const before = await steps(), decisions = await history()
  assert.deepEqual(before.map(s => !!s.frame.length), [true, true, false, true])
  const old = decode(before[3]).frame
  const keep = old.corp.actions.find(a => a.kind === 'keep')!
  assert.equal(english(keep.labelMessage!), keep.label)
  assert.equal(old.corp.logMessages!.at(-1)!.raw, old.corp.log.at(-1))
  assert.ok(!JSON.stringify(old.runner).includes('Unpublished Corp choice'))

  const preview = await promoteReplays(db, { apply: false })
  assert.equal(preview.needsPromotion, 3)
  assert.equal(preview.decisionMessages, 1)
  assert.equal(preview.redundantLabels, 1)
  assert.equal(preview.retiredMoves, 1)
  assert.ok(preview.unknownMessages >= 2)
  assert.deepEqual(await steps(), before)
  assert.deepEqual(await history(), decisions)
  const writer = new pg.Client({ connectionString: url })
  await writer.connect()
  try {
    await writer.query('BEGIN')
    await writer.query('SELECT id FROM matches WHERE id=$1 FOR UPDATE', [game.id])
    assert.equal((await promoteReplays(db, { apply: true })).busy, 3)
    assert.deepEqual(await steps(), before)
    assert.deepEqual(await history(), decisions)
    await writer.query('COMMIT')
  } finally {
    await writer.end()
  }

  const applied = await promoteReplays(db, { apply: true })
  assert.equal(applied.updated, 3)
  assert.equal(applied.plannedByteChange, preview.plannedByteChange)
  const after = await steps()
  const bytes = (rows: Step[]) => rows.reduce((n, row) => n + row.frame.length + Buffer.byteLength(row.key ?? ''), 0)
  assert.equal(bytes(after) - bytes(before) - Buffer.byteLength(decisions.at(-1).label), preview.plannedByteChange)
  assert.deepEqual(await history(), decisions.map(d => d.rev === after[3].rev ? { ...d, label: null } : d))
  assert.deepEqual(after.map(({ frame, key, ...row }) => row), before.map(({ frame, key, ...row }) => row))
  assert.deepEqual(after[2], before[2])
  assert.equal(after[0].key, before[0].key)
  assert.equal(after[1].key, 'retired-input')
  const move = JSON.parse(after[3].key)
  assert.equal(english(move.labelMessage), decisions.at(-1).label)
  assert.equal(legacy(move), before[3].key)
  for (const i of [0, 1, 3]) {
    const record = JSON.parse(inflateSync(after[i].frame).toString())
    assert.equal(record.formatVersion, compactReplayVersion)
    assert(!('log' in record.frame.corp))
    assert(!('prompt' in record.frame.corp))
    assert(!('label' in record.frame.corp.actions[0]))
    assert(record.frame.corp.logMessages.every((entry: object) => !('raw' in entry)))
    const prior = JSON.parse(inflateSync(before[i].frame).toString())
    assert.deepEqual({ ...record, formatVersion: undefined, frame: decode(after[i]).frame },
      { ...prior, formatVersion: undefined, frame: decode(before[i]).frame })
  }
  assert.equal((await promoteReplays(db, { apply: true })).needsPromotion, 0)
  assert.deepEqual(await steps(), after)
  const fresh = matchStore(db)
  const restored = await fresh.get('matches', game.id)
  await fresh.move(restored, 'corp', keep.key)
  assert.equal((await fresh.head(restored)).frame.corp.decision, 'runner')
})

test('promotion skips corrupt frames and conflicting metadata while processing later pages and label-only upgrades', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Archived moves', { level: 1, seed: 'old-moves' })
  await store.move(game, 'corp', 'hold')
  const original = (await db.query('SELECT key,frame FROM steps WHERE id=$1 AND rev=1', [game.id])).rows[0]
  const label = english(JSON.parse(original.key).labelMessage)
  const key = '  ' + legacy(JSON.parse(original.key)) + '\n'
  await db.query(`INSERT INTO steps(id,rev,parent,side,key,frame)
    SELECT $1, n, 0, 'corp', $2, $3 FROM generate_series(2,66) n`, [game.id, key, original.frame])
  await db.query(`INSERT INTO decisions(id,rev,label)
    SELECT id, n, $2 FROM decisions CROSS JOIN generate_series(2,66) n WHERE id=$1 AND rev=1`, [game.id, label])
  // A previously promoted move needs only the redundant SQL label removed.
  await db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=3', [game.id, original.key])
  await db.query("UPDATE steps SET frame='bad'::bytea WHERE id=$1 AND rev=2", [game.id])
  await db.query("UPDATE decisions SET label='Different decision' WHERE id=$1 AND rev=1", [game.id])
  const result = await promoteReplays(db, { apply: true })
  assert.equal(result.scanned, 67)
  assert.equal(result.invalid, 2)
  assert.equal(result.updated, 64)
  assert.equal(result.decisionMessages, 63)
  assert.equal(result.redundantLabels, 64)
  const labels = await db.query('SELECT rev,label FROM decisions WHERE id=$1 AND label IS NOT NULL ORDER BY rev', [game.id])
  assert.deepEqual(labels.rows, [{ rev: 1, label: 'Different decision' }, { rev: 2, label }])
  const { rows } = await db.query('SELECT rev,key,frame FROM steps WHERE id=$1 AND rev IN (1,2,66) ORDER BY rev', [game.id])
  assert.equal(rows[0].key, original.key)
  assert.equal(rows[1].key, key)
  assert.equal(rows[1].frame.toString(), 'bad')
  assert.deepEqual(rows[2].frame, original.frame)
  assert.ok(rows[2].key.startsWith(key.trimEnd().slice(0, -1) + ',"labelMessage":'))
  assert.equal((await promoteReplays(db, { apply: false })).needsPromotion, 0)
})

test('promotion of an existing fallback changes only the public decision label within a stored move', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Earlier captions', { level: 1, seed: 'migrate-existing-label' })
  await store.move(game, 'corp', 'hold')
  const step = async () => (await db.query('SELECT key,frame FROM steps WHERE id=$1 AND rev=1', [game.id])).rows[0]
  const original = await step()
  const move = JSON.parse(original.key)
  delete move.labelMessage
  const fallback = msg('@legacy', 'Mulligan')
  const privateField = [{ labelMessage: fallback, note: 'braces } and "labelMessage" in private input' }]
  const prefix = '{ "future" : ' + JSON.stringify(privateField) + ', "number": 1.00, "label\\u004dessage" : '
  const suffix = ', ' + JSON.stringify(move).slice(1) + '\n'
  const previous = JSON.stringify(fallback)
  const key = prefix + previous + suffix
  await db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=1', [game.id, key])
  assert.equal((await db.query('SELECT label FROM decisions WHERE id=$1 AND rev=1', [game.id])).rows[0].label, null)

  assert.deepEqual((await store.history(game, 'corp')).history.at(-1)!.labelMessage, msg('Mulligan'))
  assert.equal((await store.history(game, 'runner')).history.at(-1)!.label, 'Corp decision')
  const preview = await promoteReplays(db, { apply: false })
  assert.equal(preview.decisionMessages, 1)
  assert.equal(preview.redundantLabels, 0)
  assert.equal(preview.needsPromotion, 1)
  assert.equal((await step()).key, key)
  const result = await promoteReplays(db, { apply: true })
  assert.equal(result.updated, 1)
  assert.equal(result.invalid, 0)
  assert.equal(result.plannedByteChange, preview.plannedByteChange)
  const updated = await step()
  assert.equal(updated.key, prefix + JSON.stringify(msg('Mulligan')) + suffix)
  assert.deepEqual(updated.frame, original.frame)
  assert.equal((await promoteReplays(db, { apply: true })).needsPromotion, 0)

  // Already compact boards can also carry a reviewed fallback. Preserve
  // the distinct English spelling, projected metadata and recovery envelope.
  const recording = JSON.parse(inflateSync(original.frame).toString())
  recording.extra = { buildData: true }
  const board = recording.frame.corp
  board.promptMessage = fallback
  board.logMessages.push({ side: 'corp', kind: 'other', message: msg('@legacy', 'Mission complete'), variant: 'lower' })
  const compact = deflateSync(JSON.stringify(recording), { level: 1 })
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [game.id, compact])
  const read = decode({ ...original, frame: compact }).frame
  assert.equal(read.corp.log.at(-1), 'mission complete')
  assert.deepEqual(read.corp.logMessages!.at(-1)!.message, msg('Mission complete'))
  assert.deepEqual(read.corp.promptMessage, msg('Mulligan'))
  assert.ok(!read.runner.log.includes('mission complete'))
  assert.equal((await promoteReplays(db, { apply: false })).needsPromotion, 1)
  assert.deepEqual((await step()).frame, compact)
  assert.equal((await promoteReplays(db, { apply: true })).updated, 1)
  board.promptMessage = msg('Mulligan')
  board.logMessages.at(-1).message = msg('Mission complete')
  assert.deepEqual(JSON.parse(inflateSync((await step()).frame).toString()), recording)
  assert.equal((await promoteReplays(db, { apply: true })).needsPromotion, 0)

  const duplicate = prefix + previous + ', "labelMessage": ' + previous + suffix
  await db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=1', [game.id, duplicate])
  assert.equal((await promoteReplays(db, { apply: true })).invalid, 1)
  assert.equal((await step()).key, duplicate)
})
