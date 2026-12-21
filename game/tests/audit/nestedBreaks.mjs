import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { languages } from '../../ui/i18n/messages.ts'
import { choiceMatch } from './choiceMatch.mjs'
import { launchBrowser, reachable, responsive, walkLayout } from './responsive.mjs'

const locales = Object.keys(languages)

// Two Wormholes fire Rototurret against different copies of Leech. A third
// fires Trebuchet at Desperado. All three hand control to the Runner.
async function walk({ server, t, open, choose, press, viewport, mixedPrimary }, locale = process.env.NESTED_LOCALE) {
  const { corp, runner, id, move, view } = await choiceMatch(server, t, 'wormhole-box', {
    corp: { readyIce: 'hq', hand: ['hedge_fund'] },
    runner: { hand: ['cleaver', 'unity', 'sure_gamble', 'diesel', 'overclock'] },
    servers: [{ id: 'hq', ice: ['trebuchet', 'rototurret', 'wormhole', 'wormhole', 'wormhole'] }],
    rig: ['dummy_box', 'leech', 'leech', 'llds_energy_regulator', 'desperado'],
  }, undefined, undefined, 'unlimited')
  // Both seats visit every language over the 35 ordinary layouts.
  const offset = viewport.width + 3 * viewport.height
  const path = '/match/' + id
  async function seat(peer, lang) {
    lang = locale ?? lang
    const p = await open(path, peer, lang)
    await p.addLocatorHandler(p.locator('[data-dismiss-tip]'), press)
    await p.locator('html[lang="' + lang + '"]').waitFor()
    if (locale) await p.evaluate(hand => {
      localStorage.actionHand = JSON.stringify(hand)
      document.documentElement.dataset.actionHand = hand
    }, locales.indexOf(lang) % 2 ? 'left' : 'right')
    async function wait(revision) {
      await p.locator('.table[data-revision="' + revision + '"]').waitFor()
    }
    return { p, peer, lang, wait, last: 0 }
  }

  await move(corp, (await view(corp)).actions.find(a => a.id === 'hedge_fund').key)
  for (let n = 0; n < 2; n++) await move(corp, 'credit')
  await move(corp, 'end-turn')
  await move(runner, (await view(runner)).actions.find(a => a.kind === 'run' && a.server === 'hq').key)
  const c = await seat(corp, locales[offset % locales.length])
  const r = await seat(runner, locales[(offset + 3) % locales.length])
  const messages = r.lang !== 'en' && JSON.parse(readFileSync('data/languages/' + r.lang + '.json', 'utf8'))
  const copies = (await view(runner)).rig.filter(card => card.id === 'leech')
  assert.equal(copies.length, 2)

  async function click(actor, test, stage, reload = false) {
    const v = await view(actor.peer), other = actor === c ? r : c
    const options = v.actions
    const a = options.find(test)
    assert.ok(a, stage + ' · ' + options.map(a => a.label))
    const rev = Number(a.key.split('.')[0])
    const p = actor.p
    if (reload) await p.reload()
    await p.bringToFront()
    await Promise.all([actor.wait(rev), other.wait(rev)])
    assert.equal((await view(other.peer)).actions.length, 0)
    assert.equal(await other.p.locator('[data-action="' + a.key + '"]').count(), 0)
    const b = p.locator('[data-action="' + a.key + '"]:visible').last()
    const more = p.locator('.task button.pickOpener:visible, .task button.offerList:visible').first()
    if (a.kind === 'select' && !await p.locator('dialog[open]').count() && await more.count()) {
      await press(more)
      actor.last = performance.now()
    }
    if (['protect', 'decline', 'hardware'].includes(stage)) {
      const question = p.locator('.task [aria-live="polite"] h3:visible').first()
      await reachable(question)
      const template = messages ? messages[v.promptMessage.key] : v.promptMessage.key
      const displayed = (await question.innerText()).replace(/\s/g, '')
      assert.ok(template && displayed.includes(template.split('{0}₡').at(-1).replace(/\s/g, '')), displayed)
      if (stage === 'hardware') assert.match(displayed, /3/)
    }
    if (stage === 'payment') {
      assert.match(v.prompt, /Leech #2/)
      if (viewport.width === 382 && viewport.height === 580) {
        await p.setViewportSize({ width: 669, height: 867 })
        await reachable(b.locator('..'))
        await p.setViewportSize(viewport)
      }
    }
    if (process.env.NESTED_SHOTS) {
      const name = [p.context().browser().browserType().name(), viewport.width, viewport.height, mixedPrimary, stage].join('-')
      await p.screenshot({ path: process.env.NESTED_SHOTS + '/' + name + '.png' })
    }
    if (await b.evaluate(el => el.matches('.choiceFace'))) {
      await reachable(b.locator('..'))
      const label = b.locator('.choiceCaption:visible')
      if (await label.count()) await reachable(label)
    } else await reachable(b)
    // A card can appear directly over the opener. The chooser deliberately
    // ignores double clicks, including the second tap on the same spot.
    const remaining = 550 - (performance.now() - actor.last)
    if (remaining > 0) await new Promise(done => setTimeout(done, remaining))
    await choose(b)
    actor.last = performance.now()
    await Promise.all([actor.wait(rev + 1), other.wait(rev + 1)])
  }

  const pass = a => a.kind === 'continue'
  for (const pay of [true, false]) {
    const target = copies[pay ? 1 : 0].uid
    await click(r, pass, 'resolve')
    await click(c, a => a.id === 'rototurret', 'source')
    await click(c, a => a.pickPurpose === 'fireSub' && a.mode === 0, 'arrow')
    await click(c, a => a.card === target, 'target')
    await click(r, a => pay ? a.card === target : a.mode === 'decline', pay ? 'protect' : 'decline')
    if (pay) {
      const hidden = (await view(corp)).runner.hand
      assert.ok(hidden.every(card => !card.id))
      await click(r, a => a.id === 'unity', 'payment', true)
    }
    for (const peer of [runner, corp]) {
      const v = await view(peer)
      assert.equal(v.rig.some(card => card.uid === copies[0].uid), pay)
      assert.ok(v.rig.some(card => card.uid === copies[1].uid))
      assert.ok(v.rig.some(card => card.id === 'dummy_box'))
      assert.equal(v.runner.discard.filter(card => card.id === 'unity').length, 1)
      assert.equal(v.runner.discard.filter(card => card.id === 'leech').length, pay ? 0 : 1)
    }
    await click(r, pass, 'movement')
  }
  await click(r, pass, 'resolve')
  await click(c, a => a.id === 'trebuchet', 'source')
  await click(c, a => a.pickPurpose === 'fireSub' && a.mode === 0, 'arrow')
  await click(c, a => a.id === 'desperado', 'target')
  await click(r, a => a.id === 'desperado', 'hardware')
  const credit = offset % 3 !== 0
  await click(r, a => (a.labelMessage?.key === 'Pay {0}₡') === credit, 'hardware-cost')
  for (const peer of [runner, corp]) {
    const v = await view(peer)
    assert.ok(v.rig.some(card => card.id === 'desperado'))
    assert.equal(v.rig.some(card => card.id === 'llds_energy_regulator'), credit)
    assert.equal(v.runner.credits, credit ? 2 : 5)
  }
  await click(r, a => a.kind === 'jack-out', 'jack-out')
  assert.ok((await view(runner)).runner.hand.some(card => card.id === 'cleaver'))
  assert.equal((await view(runner)).run, undefined)
}

responsive('Copied subroutines and Dummy Box', walk)

test('Nested protection in every language on a short landscape phone', { concurrency: Number(process.env.WALK_WORKERS || 2) }, async t => {
  const browser = await launchBrowser('chromium')
  t.after(() => browser.close())
  await Promise.all(locales.map(locale => t.test(locale, { timeout: 60000 }, sub =>
    walkLayout(sub, browser, [568, 320], context => walk(context, locale)))))
})
