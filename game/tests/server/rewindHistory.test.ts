import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { event, msg } from '../../engine/logMessages.ts'
import { archiveStep } from '../../server/boardStorage.ts'
import { matchStore } from '../../server/matchStore.ts'
import { deal } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })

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

test('replacing a recording at the same head refreshes the detailed log page', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Edited log', { seed: 'log-epoch' })
  const before = await store.logPage(m, 'corp', m.head)
  const game = deal(m)
  game.log(event(msg('Opening deal')))
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu(), build: m.version },
    { kind: 'opening' }, 0, undefined, game)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [m.id, bytes])
  const edited = { ...m, recordingEpoch: 1 }
  const after = await store.logPage(edited, 'corp', edited.head)
  assert.notDeepEqual(after, before)
  assert.deepEqual(after, await matchStore(db).logPage(edited, 'corp', edited.head))
})
