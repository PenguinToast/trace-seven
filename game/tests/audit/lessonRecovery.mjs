import assert from 'node:assert/strict'
import { setTimeout as delay } from 'node:timers/promises'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

// Browser translation can move even a space between two glossary links.
// Keep the browser's normal insertBefore/removeChild checks in force.
function translate(element) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  const nodes = []
  while (walker.nextNode()) nodes.push(walker.currentNode)
  for (const text of nodes) {
    const tag = document.createElement('font')
    text.replaceWith(tag)
    tag.append(text)
  }
  return element.textContent
}

responsive('Run stages and lesson advice survive edited text without rebuilding the board', async ({ server, open, choose, t }) => {
  const peer = await server.peer('Student')
  t.after(() => peer.ws.close())
  const match = await peer.send('solo', {
    runId: 'lessons', lesson: 'runnerIntro', side: 'runner', level: 0, opponentSteps: true,
  })
  const { watch, stamp } = session(match)
  // Follow the server's guide up to each interaction under test. The
  // opponent may be awaiting Next move or still resolving a forced action.
  async function advance(revision) {
    for (;;) {
      const s = await watch(peer)
      if (s.brief.revision === revision) return
      assert(s.brief.revision < revision)
      if (s.opponentSteps === 'paused') await peer.send('opponentNext', stamp(s))
      else if (s.instruction?.key) await peer.send('move', { ...stamp(s), key: s.instruction.key })
      else await delay(50)
    }
  }
  await advance(9)
  const page = await open('/match/' + match, peer)
  const board = await page.locator('.table').elementHandle()
  const at = revision => page.locator('.table[data-revision="' + revision + '"]')
  await at(9).locator('.divider .runphase').evaluate(translate)
  await choose(at(9).locator('button[data-guide]:visible').first())
  await at(10).locator('.turnTitle').waitFor()
  assert(await board.evaluate(el => el.isConnected))

  await advance(21)
  for (const revision of [21, 22, 23]) {
    const before = await at(revision).locator('#lesson-instruction').evaluate(translate)
    await choose(at(revision).locator('.basicCell[data-kind=credit]:enabled'))
    const after = await at(revision + 1).locator('#lesson-instruction').textContent()
    if (revision === 23) assert.notEqual(after, before)
    assert(await board.evaluate(el => el.isConnected))
  }
})
