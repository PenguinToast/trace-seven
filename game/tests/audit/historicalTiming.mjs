import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { choiceMatch } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// The same two seats carry their hidden setup choices, program losses,
// paid break and private pile draft through a single match.
responsive(
  'Directives, special memory and HQ access',
  async ({ server, t, open, press, choose, viewport, feature }) => {
    const control = (page, a) => page.locator('[data-action="' + a.key + '"]:visible').last()
    const wait = (page, n) => page.waitForFunction(n => +document.querySelector('.table')?.dataset.revision >= n, n)
    async function visible(button) {
      // Cropped art in landscape is deliberately wider than the button.
      // Check the entire tile and the caption independently of that crop.
      if (await button.evaluate(el => el.matches('.choiceFace'))) {
        await reachable(button.locator('..'))
        const caption = button.locator('.choiceCaption:visible')
        if (await caption.count()) await reachable(caption)
      } else await reachable(button)
    }
    async function click(page, a) {
      let b = control(page, a)
      const rev = Number(a.key.split('.')[0])
      await wait(page, rev)
      if (a.kind === 'runner-ability') {
        await press(page.locator('.breakPicker button.subRow').first())
        b = page.locator('.breakPicker .breakConfirm')
      } else if (!(await b.count()) && !(await page.locator('dialog[open]').count())) {
        const opener = page.locator('.task button.offerList,.task button.pickOpener').first()
        if (await opener.count()) await press(opener)
      }
      await visible(b)
      await choose(b)
      await wait(page, rev + 1)
    }
    let r
    const { corp, runner, view, move, id } = await choiceMatch(
      server,
      t,
      'sift',
      {
        corp: {
          credits: 20,
          hand: ['bad_times', 'project_atlas', 'hostile_takeover', 'hedge_fund', 'ice_wall'],
          readyIce: 'hq',
        },
        runner: { credits: 20, hand: ['information_sifting'] },
        servers: [{ id: 'hq', ice: ['eli_1_0'], root: ['navi_mumbai_city_grid'] }],
        rig: [
          'deep_red',
          'paparazzi',
          'gordian_blade',
          'mimic',
          'mimic',
          'mimic',
          'knight',
          'rook',
          'bishop',
          'e3_feedback_implants',
        ],
      },
      { ...library['starter-runner'], identity: 'adam_compulsive_hacker' },
      undefined,
      'unlimited',
      async ({ id, runner, watch }) => {
        r = await open('/match/' + id, runner)
        await r.addLocatorHandler(r.locator('[data-dismiss-tip]'), press)
        await r.locator('.pickSheet').waitFor()
        await r.evaluate(() => {
          localStorage.language = 'de'
          localStorage.actionHand = JSON.stringify('left')
        })
        await r.reload()
        await r.locator('html[lang="de"] .pickSheet').waitFor()
        const v = (await watch(runner)).view
        if (viewport.width === 382 && !feature) {
          await r.setViewportSize({ width: 669, height: 867 })
          await visible(control(r, v.actions[0]))
          await r.setViewportSize(viewport)
        }
        await reachable(r.locator('.pickSheet .pickSource'))
        await visible(control(r, v.actions[0]))
        await click(
          r,
          v.actions.find(a => a.id === 'find_the_truth'),
        )
      },
    )
    const c = await open('/match/' + id, corp)
    await c.addLocatorHandler(c.locator('[data-dismiss-tip]'), press)
    const find = async (peer, label) => {
      const v = await view(peer),
        a = v.actions.find(a => a.label.includes(label))
      assert.ok(a, v.phase + ' / ' + label + ' / ' + v.actions.map(a => a.label))
      return a
    }
    await move(corp, 'rez')
    await move(corp, (await find(corp, 'Play Bad Times')).key)
    const costs = (await view(runner)).actions
    assert.equal(costs.length, 3)
    await wait(r, Number(costs[0].key.split('.')[0]))
    await reachable(r.locator('.task .pickContext').first())
    assert.ok((await control(r, costs[0]).innerText()).includes('Freie SE'))
    for (const hand of ['right', 'left']) {
      await r.evaluate(h => (document.documentElement.dataset.actionHand = h), hand)
      for (const cost of costs) await reachable(control(r, cost))
    }
    await press(r.locator('.desk .compactLog:visible,.desk .logLink:visible').first())
    await r.locator('.matchEvents').waitFor()
    await r.keyboard.press('Escape')
    await click(r, await find(runner, 'Caïssa MU −2'))
    for (const id of ['Knight', 'Bishop']) await click(r, await find(runner, id))
    assert.ok(!(await view(runner)).rig.some(t => t.id === 'knight' || t.id === 'bishop'))
    for (const kind of ['credit', 'credit', 'end-turn']) await move(corp, kind)
    await move(runner, (await find(runner, 'Play Information Sifting')).key)
    await click(r, await find(runner, 'Break 1 · 1 click'))
    const before = (await view(runner)).runner.credits
    await click(r, await find(runner, 'Yes'))
    assert.equal((await view(runner)).runner.credits, before - 1)
    await move(runner, 'continue')
    assert.equal((await view(runner)).actions.length, 0)
    const first = await find(corp, 'Project Atlas'),
      second = await find(corp, 'Hostile Takeover')
    const submit = c.locator('.pickSheet [data-commit-picks]')
    await submit.waitFor()
    assert.ok(await submit.isDisabled())
    for (const a of [first, second]) {
      const card = control(c.locator('.pickSheet'), a)
      await visible(card)
      await press(card)
      assert.ok(await submit.isEnabled())
    }
    await reachable(submit)
    await choose(submit)
    await wait(c, Number(first.key.split('.')[0]) + 1)
    const choices = (await view(runner)).actions
    assert.equal(choices.length, 4)
    await wait(r, Number(choices[0].key.split('.')[0]))
    for (const a of choices) await reachable(control(r, a))
    await click(r, await find(runner, 'Pile 1 · 2 cards · Shuffle'))
    for (let i = 0; i < 2; i++) await move(runner, (await find(runner, 'Steal')).key)
    assert.equal((await view(runner)).runner.points, 3)
  },
)
