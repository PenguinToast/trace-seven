// One genuine two-seat decision tree across the full locale × device matrix.
// Fork at saved decisions, then submit the built Table's commands to Rust.
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { raid } from './nativeTable.mjs'
import { locales, setLocale, tablePage, walkTableGroups } from './browserTable.mjs'
import { checkLayout } from './responsive.mjs'

const game = raid('remote1', {
  rig: ['bio_modeled_network'], runner: { hand: ['cleaver', ...Array(4).fill('sure_gamble')] },
  servers: [{ id: 'remote1', root: ['snare', 'anoetic_void'] }],
})
game.until(v => v.actions.some(a => a.pickPurpose === 'access'))

async function play({ p, sent, touch, cdp }, g, seat, step, yes) {
  assert.equal(g.actingSeat, seat)
  const hidden = seat === 'corp' ? ['cleaver'] : step === 'access-order' ? ['snare', 'anoetic_void'] : ['anoetic_void']
  const v = g.project(seat)
  for (const id of hidden) assert(!JSON.stringify(v).includes('"' + id + '"'))
  if (step === 'access-order') assert(v.actions.every(a => a.pickPurpose === 'access'))
  else assert.equal(v.focus.id, step === 'spring-trap' ? 'snare' : 'bio_modeled_network')
  const chosen = v.actions.find(a => a.answer === yes)
  const [x, y] = await p.evaluate(
    ({ v, hidden, step, chosen, yes }) => {
      window.show(v, step + '-' + yes)
      const { text, translate, title } = window.lang
      const board = document.querySelector('main')
      const root = document.documentElement
      const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
      const safe = k => parseFloat(getComputedStyle(root).getPropertyValue('--safe-' + k)) || 0
      if (root.scrollWidth > innerWidth + 1) throw Error('Board wider than viewport')
      const button = a => {
        const node = board.querySelector('button[data-action="' + a.key + '"]')
        if (!node || node.disabled) throw Error('Missing enabled control: ' + a.label)
        return node
      }
      const names = v.actions.map(a => {
        const n = button(a)
        const name = n.getAttribute('aria-label') || n.innerText
        if (!name) throw Error('Missing name: ' + a.label)
        if (step === 'access-order') {
          if (n.querySelector('img.cardart') || !name.includes(text(translate(a.labelMessage))))
            throw Error('Wrong hidden target: ' + name)
        } else if (step === 'spring-trap' && !name.includes(text(translate(a.labelMessage)))) {
          throw Error('Wrong answer: ' + name)
        }
        return name
      })
      if (names.length !== 2 || names[0] === names[1]) throw Error('Indistinguishable choices: ' + names)
      const exposed = board.innerText + names.join(' ')
      for (const id of hidden) if (exposed.includes(title({ id }))) throw Error('Exposed ' + id)
      const node = button(chosen)
      node.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      const r = node.getBoundingClientRect()
      if (
        !panes.some(
          p =>
            r.left >= p.left + safe('left') - 1 &&
            r.right <= p.right - safe('right') + 1 &&
            r.top >= p.top + safe('top') - 1 &&
            r.bottom <= p.bottom - safe('bottom') + 1,
        ) ||
        r.width < 24 ||
        r.height < 24 ||
        (step !== 'access-order' && node.scrollWidth > node.clientWidth + 1)
      )
        throw Error('Clipped, undersized or out of bounds: ' + chosen.label + ' ' + JSON.stringify(r.toJSON()))
      // Distinct presses across saved branches must not look like a double tap
      // when a scrolled dock puts the two buttons in the same place.
      const fraction = step !== 'prevent-net' ? 0.5 : yes ? 0.35 : 0.93
      const x = r.x + r.width * fraction,
        y = r.y + r.height / 2
      if (!node.contains(document.elementFromPoint(x, y))) throw Error('Obscured: ' + chosen.label)
      return [x, y]
    },
    { v, hidden, step, chosen, yes },
  )
  if (touch) await p.touchscreen.tap(x, y)
  else if (cdp && yes !== false) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  } else await p.mouse.click(x, y)
  const moves = await sent()
  assert.equal(moves.length, 1, step + ' / ' + chosen.label)
  assert.equal(moves[0].key, chosen.key)
  g.apply(seat, moves[0].key, moves[0].plan)
}

async function walk(table) {
  const g = game.reopen()
  const credits = g.corp.credits
  await play(table, g, 'runner', 'access-order')
  const decline = g.reopen()
  await play(table, decline, 'corp', 'spring-trap', false)
  assert.equal(decline.corp.credits, credits)
  assert.equal(decline.runner.tags, 0)
  assert.equal(decline.runner.hand.length, 5)
  assert(decline.project('runner').actions.some(a => a.access === 'leave'))

  await play(table, g, 'corp', 'spring-trap', true)
  assert.equal(g.corp.credits, credits - 4)
  assert.equal(g.runner.tags, 1)
  for (const prevent of [false, true]) {
    const damage = g.reopen()
    await play(table, damage, 'runner', 'prevent-net', prevent)
    assert.equal(damage.rig.length, prevent ? 0 : 1)
    assert.equal(damage.runner.hand.length, prevent ? 4 : 2)
    assert.equal(damage.runner.discard.length, prevent ? 2 : 3)
    assert(damage.project('runner').actions.some(a => a.access === 'leave'))
  }
}

let count = 0
await walkTableGroups('Snare! access', async profiles => {
  const profile = profiles[0]
  const [w, h] = profile.layout
  const table = await tablePage(w, h, false, profile)
  if (profile.mixedPrimary) table.cdp = await table.p.context().newCDPSession(table.p)
  try {
    for (const locale of locales) {
      await setLocale(table.p, locale)
      for (const { layout, label } of profiles) {
        try {
          if (profiles.length > 1) {
            const [width, height] = layout
            await table.p.setViewportSize({ width, height })
            await checkLayout(table.p, layout)
          }
          await walk(table)
          assert.deepEqual(table.errors, [])
          count++
        } catch (err) {
          const path = join(tmpdir(), 'decision-' + label + '-' + locale + '.png')
          console.error(label, locale, path)
          await table.p.screenshot({ path })
          throw err
        }
      }
      if (profiles.length > 1) console.log(profile.engine, locale, profiles.length, 'sizes passed')
    }
  } finally {
    await table.p.close()
  }
})
console.log(count, 'layout and language pairs passed')
