import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import type { Client } from 'pg'
import { decks } from '../../catalog.ts'
import { matchHistory } from '../../server/history.ts'
import { matchStore } from '../../server/matchStore.ts'
import { lessonStep } from '../../server/model.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })

function trackLinks(t: TestContext, db: Client) {
  const links: number[] = []
  const query = db.query.bind(db)
  t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
    const result = await query(sql, values)
    if (result.fields.some(f => f.name === 'parent') && !result.fields.some(f => f.name === 'frame'))
      for (const row of result.rows) links.push(row.rev)
    return result
  })
  return links
}

test('the shared timeline reads only new links and rejects a gap after the cached head', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Timeline', { seed: 'timeline' })
  const reader = matchHistory(db)
  const links = trackLinks(t, db)

  await store.move(m, 'corp', 'hold')
  await reader.logPage(m, 'corp', m.head)
  assert.deepEqual(links.splice(0).sort(), [0, 1])
  await reader.history(m, 'runner')
  await reader.logPage(m, 'runner', 0, -1)
  assert.deepEqual(links, [], 'switching seats and requesting earlier pages reuse only metadata')
  await store.move(m, 'corp', 'hold')
  assert.equal((await reader.history(m, 'corp')).history.length, 2)
  assert.deepEqual(links.splice(0), [2])

  await store.move(m, 'corp', 'hold')
  const missing = m.head
  await store.move(m, 'corp', 'hold')
  await db.query('DELETE FROM steps WHERE id=$1 AND rev=$2', [m.id, missing])
  await assert.rejects(reader.logPage(m, 'corp', m.head), /incomplete/)
})

test('lesson undo keeps the Archives practice step across forks and repeats without rereading the timeline', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  let store = matchStore(db)
  const m = await store.create({
    corp: { ...seat('corp'), owner: 'AI', deck: decks['boosted-corp'] },
    runner: { ...seat('runner'), deck: decks['boosted-runner'] },
  }, 'Lesson', { runId: 'lessons', lesson: 'runnerIntro', mission: 'receipt' })
  for (;;) {
    const { frame } = await store.head(m)
    const side = frame.runner.decision
    const step = lessonStep(m, frame[side])!
    if (step.practice) break
    await store.move(m, side, step.key)
  }
  const pos = m.lessonPos
  const links = trackLinks(t, db)
  const gain = async () => {
    const v = (await store.head(m)).frame.runner
    const credit = v.actions.find(a => a.kind === 'credit')!
    assert.ok(lessonStep(m, v)?.alternatives?.includes(credit.key))
    await store.move(m, 'runner', credit.key)
  }
  // Abandon one repeat so subsequent revision numbers exceed the depth.
  await gain()
  await store.move(m, 'runner', 'undo')
  const repeats: number[] = []
  for (const cold of [false, true]) {
    await gain()
    repeats.push(m.head)
    await gain()
    if (cold) store = matchStore(db)
    await store.move(m, 'runner', 'undo')
    assert.deepEqual(m.lessonRepeats, repeats)
    assert.equal(m.lessonPos, pos)
    const v = (await store.head(m)).frame.runner
    assert.equal(v.actions.find(a => a.key === lessonStep(m, v)?.key)?.server, 'archives')
  }
  assert.deepEqual(links, [])
})

test('an aborted decision cannot seed the next log at the same revision', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Aborted log', { seed: 'rollback' })
  for (const side of ['corp', 'runner'] as const) {
    const view = (await store.head(m)).frame[side]
    await store.move(m, side, view.actions.find(a => a.kind === 'keep')!.key)
  }
  async function play(kind: string) {
    const active = await store.get('matches', m.id)
    const view = (await store.head(active)).frame.corp
    await store.move(active, 'corp', view.actions.find(a => a.kind === kind)!.key)
    return active
  }
  await assert.rejects(store.write(async () => {
    const aborted = await play('draw')
    await store.logPage(aborted, 'corp', aborted.head)
    await store.history(aborted, 'corp')
    throw Error('abort')
  }), /abort/)
  const active = await store.write(() => play('credit'))
  const cold = matchStore(db)
  assert.deepEqual(await store.logPage(active, 'corp', active.head), await cold.logPage(active, 'corp', active.head))
  assert.deepEqual(await store.history(active, 'corp'), await cold.history(active, 'corp'))
})

test('history and log readers can miss two rewinds and still follow only their seat on the surviving line', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db), reader = matchStore(db)
  const m = await writer.create({ corp: seat('corp'), runner: seat('runner') }, 'Forks', { seed: 'forks' })
  const sides = ['corp', 'runner'] as const
  async function play(side: typeof sides[number], kind: string) {
    const view = (await writer.head(m)).frame[side]
    await writer.move(m, side, view.actions.find(a => a.kind === kind)!.key)
  }
  for (const side of sides) await play(side, 'keep')
  const common = m.head
  await play('corp', 'credit')
  const abandoned = m.head
  await play('corp', 'credit')
  const expanded: number[] = []
  const picker = matchHistory(db, { reconstruction(path, _, steps) {
    if (path === 'log_page') expanded.push(steps)
  } })
  await picker.history(m, 'corp')
  for (const side of sides) {
    await reader.history(m, side)
    await reader.logPage(m, side, m.head)
  }

  await writer.requestRewind(m, 'corp', abandoned)
  await play('corp', 'draw')
  await writer.requestRewind(m, 'corp', common)
  await play('corp', 'draw')
  const draw = m.head
  const privateCard = (await writer.head(m)).frame.corp.corp.hand.at(-1)!.uid
  await play('corp', 'credit')
  // The picker's old branch shares only the opening and both keeps.
  // Its verified Corp boards cannot seed the Runner's view of the draw.
  for (const side of sides)
    assert.deepEqual(await picker.logPage(m, side, m.head), await matchHistory(db).logPage(m, side, m.head))
  assert.deepEqual(expanded, [2, 5])
  for (const side of sides) {
    const { history } = await reader.history(m, side)
    assert.deepEqual(history, (await matchStore(db).history(m, side)).history)
    assert.equal(history.at(-2)!.label, side === 'corp' ? 'Draw' : 'Corp decision')
    // A client can request an older cutoff in the gap before the new draw.
    for (const through of [abandoned, m.head]) {
      const cold = matchStore(db)
      assert.deepEqual(await reader.matchLog(m, side, through, true), await cold.matchLog(m, side, through, true))
      const page = await reader.logPage(m, side, through)
      assert.deepEqual(page, await cold.logPage(m, side, through))
      assert.deepEqual(page.steps.map(s => s.step), through === abandoned ? [0, 1, common] : [0, 1, common, draw, m.head])
      assert.equal(JSON.stringify(page).includes('"' + privateCard + '"'), side === 'corp' && through === m.head)
    }
  }
})
