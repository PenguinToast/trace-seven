// Real seat projections, delivered to the same mounted table. Wrapping a
// label also catches automatic repairs that report no window error.
import assert from 'node:assert/strict'
import { wrapText } from './browserEdits.mjs'
import { tablePage, walkTableProfiles } from './browserTable.mjs'
import { counters, remotes, start, virus } from './nativeTable.mjs'

const game = start({
  side: 'corp', corp: { discard: [{ id: 'ice_wall', faceup: false }] },
  servers: remotes([counters('hybrid_release', 'advancement', 4)]),
  rig: [virus('imp', 2)],
})
const initial = game.project('corp')
const score = game.pick(a => a.kind === 'score')
const offered = game.project('corp')
const install = game.pick(a => a.kind === 'select')
const choosing = game.project('corp')
const archives = game.pick(a => a.server === 'archives')
const installed = game.project('corp')
const credit = game.pick(a => a.kind === 'credit')
const spent = game.project('corp')

await walkTableProfiles('Translated board actions', async profile => {
  const { p, press, sent, touch, errors } = await tablePage(...profile.layout.slice(0, 2), false, profile)
  try {
    const show = (view, rev) => p.evaluate(([v, r]) => window.show(v, 'translated', r), [view, rev])
    await show(initial, 0)
    const board = await p.locator('.table').elementHandle()
    async function act(button, action, next, rev) {
      if (touch) await press(button)
      else await button.press('Enter')
      await p.waitForFunction(() => window.moved.length > 0)
      assert.deepEqual((await sent()).map(m => m.key), [action.key])
      await show(next, rev)
      assert(await board.evaluate(el => el.isConnected))
    }

    // Scoring inserts the Archives label before the discard count. Picking
    // an ice then replaces the same server's pile cue with a destination.
    const pile = p.locator('[data-discard=corp]').first()
    await pile.evaluate(wrapText)
    await act(p.locator('.face[data-action="' + score.key + '"]').first(), score, offered, 1)
    assert(await pile.evaluate(el => el.classList.contains('pileReady')))
    await p.locator('.siteVerb.discardCue').evaluate(wrapText)
    await act(p.locator('.pickCard[data-action="' + install.key + '"]'), install, choosing, 2)
    assert.equal(await p.locator('.siteVerb.discardCue').count(), 0)
    await act(p.locator('[data-action="' + archives.key + '"]:visible').first(), archives, installed, 3)

    const purge = p.locator('button.basicCell[data-kind=purge]')
    assert(await purge.isEnabled())
    await purge.locator('.basicLabel').evaluate(wrapText)
    await act(p.locator('button.basicCell[data-kind=credit]'), credit, spent, 4)
    assert(await purge.isDisabled())
    assert.match(await purge.textContent(), /Needs 3/)
    assert.deepEqual(errors, [])
  } finally {
    await p.close()
  }
})
