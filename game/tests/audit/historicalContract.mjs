import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { choiceMatch } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// Test the two empty transfer warnings and a real transfer after the
// first two contracts are gone. The destination must remain private.
responsive(
  'Reconstruction Contract and Mumbad Construction pay before choosing a transfer',
  async ({ server, t, press, choose, open, touch, mixedPrimary }) => {
    const contract = 'reconstruction_contract',
      dedicate = 'dedication_ceremony',
      mumbad = 'mumbad_construction_co',
      atlas = 'project_atlas'
    const { id, corp, runner, view, move } = await choiceMatch(
      server,
      t,
      'reconstruction',
      {
        corp: { credits: 20, hand: [dedicate, dedicate, atlas] },
        runner: {},
        rig: [],
        servers: [1, 2, 3, 4].map(i => ({ id: 'remote' + i, root: [i === 4 ? mumbad : contract] })),
      },
      undefined,
      library['starter-corp'],
      'unlimited',
    )
    const actions = async () => (await view(corp)).actions
    async function find(predicate) {
      const menu = await actions(),
        a = menu.find(predicate)
      assert.ok(a, menu.map(a => a.kind + ' ' + a.label).join(', '))
      return a
    }
    const prep = async predicate => move(corp, (await find(predicate)).key)
    const copies = []
    for (let i = 0; i < 3; i++) {
      const rez = await find(a => a.kind === 'rez' && a.id === contract)
      copies.push(rez.card)
      await move(corp, rez.key)
    }
    for (let i = 0; i < 8 && (await actions()).some(a => a.label === 'Pass priority'); i++) await move(corp, 'continue')
    const rez = await find(a => a.kind === 'rez' && a.id === mumbad)
    await move(corp, rez.key)
    const [c, r] = await Promise.all([open('/match/' + id, corp), open('/match/' + id, runner)])
    for (const page of [c, r]) await page.addLocatorHandler(page.locator('[data-dismiss-tip]'), press)
    await c.locator('.table').waitFor()
    await c.evaluate(() => {
      localStorage.language = 'de'
      localStorage.actionHand = JSON.stringify('left')
    })
    await c.reload()
    await c.locator('html[lang=de] .table').waitFor()
    const wait = (page, n) => page.waitForFunction(n => +document.querySelector('.table')?.dataset.revision >= n, n)
    async function confirm(a, fromCard = false) {
      const n = Number(a.key.split('.')[0])
      await wait(c, n)
      if (fromCard) {
        const face = c.locator('.face[data-uid="' + a.card + '"]').first()
        if (await face.getAttribute('data-action')) {
          if (!touch) await face.hover()
          await press(face.locator('..').locator('.peek'))
        } else await press(face)
      }
      const command = c.locator((fromCard ? '.commands ' : '') + '[data-action="' + a.key + '"]:visible').last()
      await reachable(command)
      if (a.playWarning) assert.match(await command.innerText(), /Keine Entwicklungsmarker|Kein Ziel/i)
      if (mixedPrimary) await c.waitForTimeout(520)
      await choose(command)
      await wait(c, n + 1)
      await wait(r, n + 1)
    }
    async function transfer(card, warning) {
      const a = await find(a => a.card === card && a.kind === 'ability')
      const before = (await view(corp)).corp.credits
      assert.equal(a.playWarning, warning)
      await confirm(a, true)
      if (card === rez.card) assert.equal((await view(corp)).corp.credits, before - 2)
    }
    await transfer(rez.card, 'No advancement counters')
    for (const card of [rez.card, copies[2]]) {
      await prep(a => a.id === dedicate)
      await prep(a => a.card === card)
    }
    await transfer(rez.card)
    await confirm(await find(a => a.card === copies[1]))
    await transfer(copies[0], 'No advancement counters')
    await transfer(copies[1], 'No target')
    await prep(a => a.id === atlas && a.server === 'new')
    await transfer(copies[2])
    if ((await actions()).some(a => a.id === atlas)) await confirm(await find(a => a.id === atlas))
    await confirm(await find(a => a.label === '2'))
    await transfer(rez.card, 'No target')
    const v = await view(runner)
    assert.equal(v.corp.discard.filter(p => p.id === contract).length, 3)
    const root = v.servers.flatMap(s => s.root)
    assert.equal(root.length, 2)
    assert.equal(root.find(p => p.id === mumbad).counters.advancement, 2)
    assert.equal(root.find(p => !p.id).counters.advancement, 2)
  },
)
