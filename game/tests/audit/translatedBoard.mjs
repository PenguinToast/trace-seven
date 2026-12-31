// Real seat projections, delivered to the same mounted table. Wrapping a
// label also catches automatic repairs that report no window error.
import assert from 'node:assert/strict'
import { wrapText } from './browserEdits.mjs'
import { tablePage, walkTableProfiles } from './browserTable.mjs'
import { counters, remotes, rezzed, start, virus } from './nativeTable.mjs'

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
const runner = start({ runner: { hand: ['clean_getaway'] } }).project('runner')
const corp = start({
  side: 'corp', corp: { hand: ['pad_campaign', 'crisium_grid'] },
  servers: remotes([rezzed('full_immersion_recstudio')]),
}).project('corp')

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

    // The same remote can offer to replace its host or install an upgrade.
    await p.evaluate(v => window.show(v, 'install'), corp)
    const hand = id => p.locator('.face[data-uid="' + corp.corp.hand.find(f => f.id === id).uid + '"]').first()
    await hand('pad_campaign').press('Shift+Enter')
    const tab = p.locator('[data-site=remote1] .installActions')
    const edge = await tab.elementHandle()
    assert.match(await tab.locator('.siteVerb').evaluate(wrapText), /Replace/)
    await hand('crisium_grid').press('Shift+Enter')
    assert.match(await tab.locator('.siteVerb').textContent(), /Add\s+0₡/)
    assert(await edge.evaluate(el => el.isConnected))
    assert.deepEqual(await sent(), [])

    // Back removes the event price without sending a move or replacing
    // the Run button. The title-end shortcut returns with the basic run.
    await p.evaluate(v => window.show(v, 'run'), runner)
    const event = runner.actions.find(a => a.runTargets)
    const hq = p.locator('[data-site=hq]')
    const shortcut = hq.locator('.siteRun')
    const original = await shortcut.elementHandle()
    const basic = await shortcut.textContent()
    await hq.locator('.runOffer').evaluate(wrapText)
    await p.locator('.face[data-uid="' + event.card + '"]').first().press('Shift+Enter')
    assert.match(await shortcut.evaluate(wrapText), /3₡/)
    await p.keyboard.press('Escape')
    assert.equal(await shortcut.textContent(), basic)
    assert.equal(await hq.locator('.runOffer').textContent(), basic)
    assert(await original.evaluate(el => el.isConnected))
    assert.deepEqual(await sent(), [])
    await press(shortcut)
    await p.waitForFunction(() => window.moved.length > 0)
    const run = runner.actions.find(a => a.kind === 'run' && a.server === 'hq')
    assert.deepEqual((await sent()).map(m => m.key), [run.key])
    assert.deepEqual(errors, [])
  } finally {
    await p.close()
  }
})
