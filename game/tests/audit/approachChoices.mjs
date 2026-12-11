import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { matchStore } from '../../server/matchStore.ts'
import { peerSeat, session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

const button = (page, name) => page.getByRole('button', { name, exact: true })
const step = (page, state) => page.locator('.task[data-early-choice="' + state + '"]')
const notice = (page, state) => step(page, state).locator('.movementNotice')
const card = (page, name) => page.locator('.face[aria-label*="' + name + '"]').first()
const ability = page => page.locator('.task [data-kind=ability]')
const pass = page => page.locator('.task [data-kind=continue]')

responsive('Choices before approaching a server', async ({ server, open, press, choose, touch, viewport, feature, t }) => {
  const corp = await server.peer('Lex'), runner = await server.peer('Kai')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const seat = (peer, deck, cards) => ({
    ...peerSeat(peer.token), deck: { ...deck, format: 'open', cards: {
      ...deck.cards, ...Object.fromEntries(cards.map(id => [id, 1])),
    } },
  })
  const store = matchStore(server.db)
  const room = await corp.send('room', { side: 'corp', format: 'open', private: true })
  await runner.send('join', { room, side: 'runner' })
  const roots = ['manegarm_skunkworks', 'anoetic_void', 'spin_doctor', 'charlotte_cacador']
  const rig = ['mantle', 'baker', 'rising_tide', 'dreamnet', 'zenit_chip_jz_2mj']
  const { id } = await store.create({
    corp: seat(corp, library.built, [...roots, 'kakurenbo']),
    runner: seat(runner, library['starter-runner'], [...rig, 'no_free_lunch']),
  }, 'Server defenses', { room, seed: 'approaches', setup: {
    runner: { credits: 5, hand: ['no_free_lunch', 'sure_gamble', 'jailbreak', 'overclock', 'creative_commission'] },
    corp: { credits: 10, hand: ['kakurenbo', 'hedge_fund', 'hedge_fund', 'palisade', 'palisade'] },
    servers: roots.map((card, i) => ({ id: 'remote' + (i + 1), root: [card] })), rig,
  } })
  await store.saveRoom({ ...await store.get('rooms', room), match: id })
  const { watch, move } = session(id)
  const view = async seat => (await watch(seat)).view
  await move(corp, 'keep')
  await move(runner, 'keep')
  // Rez both defenses, spend all three clicks and empty HQ.
  for (const id of roots.slice(0, 2)) await move(corp, (await view(corp)).actions.find(a => a.id === id).key)
  await move(corp, 'continue')
  await move(corp, (await view(corp)).actions.find(a => a.id === 'kakurenbo').key)
  for (let i = 0; i < 5; i++) await move(corp, 'select')
  assert.equal((await view(corp)).corp.hand.length, 0)
  const [r, c] = await Promise.all([runner, corp].map(peer => open('/match/' + id, peer)))

  // Even when it is the only response, inspecting an unhighlighted
  // breaker lets the Runner spend a credit without changing Smart.
  async function boost() {
    await press(card(r, 'Rising Tide'))
    const offer = ability(r)
    await reachable(offer)
    assert.match(await offer.innerText(), /expires immediately/i)
    await press(offer)
    await offer.waitFor({ state: 'hidden' })
  }
  await boost()
  assert.equal((await view(runner)).runner.credits, 4)
  await move(corp, 'end-turn')
  await move(runner, (await view(runner)).actions.find(a => a.id === 'no_free_lunch').key)
  async function approach(server) {
    const run = (await view(runner)).actions.find(a => a.kind === 'run' && a.server === server)
    await press(r.locator('[data-action="' + run.key + '"]:visible').first())
    await press(pass(r))
  }

  // A prior ability changes which prices the Runner can pay. Nothing
  // spends the quoted cost until the Corp passes on the same board.
  await move(corp, 'stop/approach-server/always')
  await approach('remote1')
  const prompt = step(r, 'open')
  await reachable(button(prompt, 'Spend 2 clicks'))
  assert.equal(await button(prompt, 'Pay 5 credits').count(), 0)
  assert.equal(await pass(r).count(), 0)
  await press(prompt.locator('.pickContext'))
  await r.locator('dialog[open]').waitFor()
  await r.keyboard.press('Escape')
  await press(prompt.locator('.movementHeading'))
  const help = r.locator('.movementHeading + .statTip:popover-open[style*="top"]')
  await reachable(help)
  assert.match(await help.innerText(), /Timing/)
  await r.keyboard.press('Escape')
  await press(card(r, 'No Free Lunch'))
  await press(ability(r))
  const pay = button(prompt, 'Pay 5 credits')
  await reachable(pay)
  await choose(pay)
  await reachable(notice(r, 'queued'))
  assert.equal((await view(runner)).runner.credits, 7)
  assert.equal((await view(corp)).earlyChoice, undefined)
  await press(card(c, 'Charlotte Caçador'))
  await reachable(notice(r, 'interrupted'))
  await press(pass(c))
  await reachable(button(step(r, 'interrupted'), 'Pay 5 credits'))
  assert.match(await notice(r, 'interrupted').innerText(), /Charlotte Caçador/)
  assert.match(await notice(r, 'interrupted').innerText(), /choose again/i)
  if (touch && !feature) {
    await r.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(notice(r, 'interrupted'))
    await r.setViewportSize(viewport)
  }
  await press(card(r, 'Rising Tide'))
  await reachable(ability(r))
  await press(button(r.locator('.task'), 'Back'))
  await press(button(step(r, 'interrupted'), 'Pay 5 credits'))
  await press(r.locator('[data-access=leave]'))
  await r.locator('.basicActions [data-action]').first().waitFor()
  await move(corp, 'stop/approach-server/smart')
  assert.equal((await view(runner)).runner.credits, 2)

  // Passing without choosing must still allow the redirect when both
  // players have passed. Only the redirect spends the stealth credit.
  await press(card(r, 'Baker'))
  await press(pass(r))
  await prompt.waitFor()
  await press(button(r, 'Timing'))
  await press(r.locator('dialog[open] summary').first())
  await reachable(r.locator('dialog[open] details[open] > p').last())
  const ordinaryPass = button(r.locator('dialog[open]'), 'Pass priority')
  await reachable(ordinaryPass)
  await press(ordinaryPass)
  await press(pass(c))
  await button(r, 'Stay on Archives').waitFor()
  assert.equal((await view(runner)).earlyChoice, undefined)
  // The dialog can close directly over a server title on a tablet.
  // Tap the board tile itself so the double-tap guard stays in place.
  await press(r.locator('[data-site=hq].reachable .node'))
  await r.locator('.basicActions [data-action]').first().waitFor()
  assert.equal((await view(runner)).rig.find(f => f.id === 'mantle').counters.credit || 0, 0)

  // With empty HQ, the Corp can rez a different card to fund Anoetic.
  // Its payment and the mandatory choice of two cards happen afterward.
  await move(runner, 'stop/approach-server/always')
  await approach('remote2')
  await press(r.locator('.task:not([data-movement-choice]) [data-kind=continue]'))
  await step(c, 'open').waitFor()
  assert.equal((await view(corp)).actions.some(a => a.answer === true), false)
  await press(card(c, 'Spin Doctor'))
  const end = c.locator('.task [data-kind=choice]').filter({ hasText: /choose cards/i })
  await reachable(end)
  await press(end)
  await reachable(notice(c, 'queued'))
  assert.equal((await view(runner)).earlyChoice, undefined)
  await boost()
  await reachable(notice(c, 'interrupted'))
  await press(pass(r))
  await reachable(end)
  assert.match(await notice(c, 'interrupted').innerText(), /Rising Tide/)
  assert.match(await notice(c, 'interrupted').innerText(), /choose again/i)
  await press(card(c, 'Spin Doctor'))
  await reachable(ability(c))
  await press(button(c.locator('.task'), 'Back'))
  await press(end)
  const trash = c.locator('dialog[open] [data-commit-picks]')
  await reachable(trash)
  assert.equal((await view(corp)).corp.hand.length, 2)
  await press(trash)
  await r.locator('.discardHand').waitFor()
  assert.equal((await view(corp)).corp.hand.length, 0)
  assert.equal((await view(runner)).run, undefined)
  await boost()
  assert.equal((await view(runner)).runner.credits, 0)
  await r.locator('.discardHand').waitFor()
})
