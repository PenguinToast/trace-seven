// Real, signed shortcuts. The narrow duplicate stack needs the same complete
// offer as the full card, even after changing language or resizing the board.
import assert from 'node:assert/strict'
import { openingSerial } from '../../puzzles/types.ts'
import { privateBoard } from '../../server/model.ts'
import { counters, table } from '../matches/rigBoard.ts'
import { locales, setLocale, tablePage, walkTableGroups } from './browserTable.mjs'
import { checkLayout } from './responsive.mjs'

// A single click and a self-trash have just a glyph. Removal of a program
// has two. The other costs include the amount or the explicit minus sign.
const cases = {
  data_dealer: { price: { clicks: '', forfeit: '−' }, gain: 9 },
  self_modifying_code: { price: { credits: '2', trash: '' } },
  technical_writer: { price: { clicks: '', trash: '' }, gain: 3, counters: ['credit', 3] },
  rosetta_2_0: { price: { clicks: '', remove: '' } },
  rubicon_switch: { price: { clicks: '', credits: 'X' } },
  hemorrhage: { price: { clicks: '', counter: '−2' }, counters: ['virus', 2] },
  cache: { price: { counter: '−1' }, gain: 1, counters: ['virus', 3] },
  study_guide: { price: { credits: '2' }, gain: 1, counters: ['virus', 1] },
  reclaim: { price: { clicks: '', trash: '', grip: '−1' } },
  magnum_opus: { price: { clicks: '' }, gain: 2 },
}

function fixture(stacked) {
  const rig = ['the_toolbox']
  if (stacked) rig.push(...Array(3).fill('cybersolutions_mem_chip'), 'akamatsu_mem_chip')
  for (const [id, test] of Object.entries(cases)) {
    const slot = test.counters ? counters(id, ...test.counters) : id
    // Double-digit strength, power and virus wrap on smaller cards.
    if (stacked && id === 'study_guide') slot.counters = { power: 10, virus: 10 }
    rig.push(slot)
    if (stacked && id !== 'rubicon_switch') rig.push(slot)
  }
  const match = table(rig, {
    scored: ['offworld_office'], hand: ['sure_gamble'], deck: ['echelon'],
    ice: [{ id: 'ice_wall', rezzed: true, marks: { iceRezzedTurn: openingSerial({ side: 'runner' }) } }],
  })
  const view = privateBoard(match.project('runner'), 'runner')
  for (const face of view.rig.filter(f => cases[f.id]))
    assert(view.actions.some(a => a.card === face.uid && (a.terms?.boardPrice || a.singleClick)), face.id)
  if (stacked) return { view }
  match.apply('runner', view.actions.find(a => a.id === 'study_guide' && a.kind === 'ability').key)
  return { view, charged: privateBoard(match.project('runner'), 'runner') }
}

async function walk({ touch, sample, deposit }) {
  const { board, cases } = window.fixtures
  const rect = el => el.getBoundingClientRect()
  const center = r => ({ clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 })
  const settle = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  const overlaps = (a, b) =>
    Math.min(a.right, b.right) > Math.max(a.left, b.left) + 1 &&
    Math.min(a.bottom, b.bottom) > Math.max(a.top, b.top) + 1
  const fits = (r, container) => r.left >= container.left - 1 && r.right <= container.right + 1 &&
    r.top >= container.top - 1 && r.bottom <= container.bottom + 1
  const { text, translate } = window.lang
  let stage
  function check(ok, message) {
    if (!ok) throw Error(stage + ' · ' + message)
  }
  function hit(face, r) {
    const { clientX, clientY } = center(r)
    const target = document.elementFromPoint(clientX, clientY)
    check(face.contains(target), 'target covered by ' + target?.className)
    return target
  }
  function placement(face, chip) {
    const tile = rect(face), badge = rect(chip)
    check(fits(badge, tile), 'badge outside tap target')
    // Include the shield drawn outside the strength token. Compare the
    // whole colored badge, even where its text and icons leave empty space.
    let edge = tile.bottom
    for (const token of face.querySelectorAll('.token')) {
      const overhang = token.dataset.stat === 'strength' ? parseFloat(getComputedStyle(token, '::before').top) || 0 : 0
      edge = Math.min(edge, rect(token).top + overhang)
    }
    const gap = edge - badge.bottom
    check(gap >= 0.5 && gap <= 5, 'gap to counters or bottom is ' + gap + 'px')
    const peek = face.parentElement.querySelector('.peek')
    const inspect = rect(peek)
    const { clientX: x, clientY: y } = center(inspect)
    const distance = Math.hypot(Math.max(badge.left - x, 0, x - badge.right),
      Math.max(badge.top - y, 0, y - badge.bottom))
    let radius = inspect.width / 2
    if (peek.matches(':focus-visible')) {
      const style = getComputedStyle(peek)
      const outline = parseFloat(style.outlineWidth)
      check(outline > 0, 'missing Inspect focus ring')
      const scale = inspect.width / parseFloat(style.width)
      radius += Math.max(0, outline + parseFloat(style.outlineOffset)) * scale
    }
    check(distance >= radius, 'Inspect overlaps badge by ' + (radius - distance) + 'px')
  }

  document.documentElement.dataset.actionHand = sample % 2 ? 'left' : 'right'
  // Reverse the order between profiles so the last board stays mounted
  // across the next resize or language switch.
  for (const stacked of sample % 2 ? [1, 0] : [0, 1]) {
    const { view, charged } = board[stacked]
    window.show(view, 'badges-' + stacked, 100 + sample)
    document.body.getBoundingClientRect()
    await document.fonts.ready
    await settle()
    const offers = []
    for (const a of view.actions.filter(a => cases[a.id] && a.kind === 'ability')) {
      stage = (stacked ? 'stack ' : 'single ') + a.id
      const face = document.querySelector('.rig .face[data-uid="' + a.card + '"]')
      check(face?.dataset.action === a.key, 'missing signed shortcut')
      // Only the exposed copy shows the label when both copies are playable.
      if (face.closest('[data-rig-stack="strip"]')) continue
      check(!!face.closest('[data-rig-stack]') === (!!stacked && a.id !== 'rubicon_switch'), 'wrong stack')
      const chip = face.querySelector('.activation[data-priced]')
      check(chip && getComputedStyle(chip).opacity !== '0', 'missing visible badge')
      const price = chip.querySelector('.chipPrice'), effect = chip.querySelector('.chipEffect')
      check(price && effect, 'missing cost or effect')
      offers.push({ a, face, chip, price, effect })
    }
    check(new Set(offers.map(o => o.a.id)).size === Object.keys(cases).length, 'missing example')
    // Visit in board order to avoid scrolling back and forth between rows.
    offers.sort((a, b) => rect(a.chip).top - rect(b.chip).top)
    for (const { a, face, chip, price, effect } of offers) {
      stage = (stacked ? 'stack ' : 'single ') + a.id
      chip.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      const p = rect(price), e = rect(effect), badge = rect(chip), tile = rect(face)
      const inline = p.right <= e.left + 1
      placement(face, chip)
      check(inline || p.bottom <= e.top + 1, 'price must precede effect')
      if (a.id === 'magnum_opus' || (a.id === 'cache' && tile.width >= 58))
        check(inline, 'short price and gain should share a row')
      if (window.lang.locale === 'ja' && a.pickVerbMessage.key === 'Install' && tile.width < 67)
        check(!inline, 'long verb needs its own row')
      const label = face.getAttribute('aria-label')
      for (const message of [a.terms.cost, a.terms.effect])
        check(label?.includes(text(translate(message))), 'missing localized terms in ' + label)
      const expected = cases[a.id]
      const items = [...price.querySelectorAll('[data-cost]')]
      check(items.length === Object.keys(expected.price).length, 'wrong number of costs')
      for (const [kind, amount] of Object.entries(expected.price)) {
        const item = items.find(el => el.dataset.cost === kind)
        check(item?.textContent === amount && item.querySelectorAll('svg').length === (kind === 'remove' ? 2 : 1),
          'wrong cost ' + kind)
      }
      const caption = expected.gain ? '+' + expected.gain : translate(a.pickVerbMessage)
      check(effect.textContent === caption && (!expected.gain || effect.querySelector('svg')), 'wrong effect ' + caption)
      const obstacles = [...face.parentElement.querySelectorAll('.peek svg, .token, .rigCopy')]
      for (const el of [price, effect, ...items, ...chip.querySelectorAll('svg')]) {
        const r = rect(el)
        check(r.width >= 5 && r.height >= 5 && fits(r, badge), 'clipped ' + el.tagName)
        hit(face, r)
      }
      for (const el of [price, effect]) {
        const bounds = rect(el)
        // Stay inside the edge of WebKit's overlay scrollbar for tap
        // samples. The geometry assertions still cover the entire label.
        for (const x of [bounds.left + bounds.width / 4, bounds.right - bounds.width / 4]) {
          const edge = document.elementFromPoint(x, center(bounds).clientY)
          check(face.contains(edge), el.className + ' covered by ' + edge?.className)
        }
        check(el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1, 'elided ' + el.className)
        const range = document.createRange()
        range.selectNodeContents(el)
        for (const r of range.getClientRects()) {
          check(r.left >= badge.left - 1 && r.right <= badge.right + 1, 'clipped contents')
          for (const obstacle of obstacles)
            check(!overlaps(r, rect(obstacle)), 'overlaps ' + obstacle.closest('button, .token, .rigCopy').className)
        }
      }
    }
    // Check keyboard focus above a two-line offer and above wrapped balances.
    const narrow = offers.find(o => o.a.id === (stacked ? 'study_guide' : 'hemorrhage'))
    stage = 'focused ' + narrow.a.id
    const peek = narrow.face.parentElement.querySelector('.peek')
    peek.focus()
    check(peek.matches(':focus-visible'), 'missing keyboard focus')
    placement(narrow.face, narrow.chip)
    peek.blur()

    // Rotate both the card and the side of its badge. A miniature is one
    // command, regardless of which part of the offer received the press.
    const charge = deposit && charged
    const { a, face, chip, price, effect } = charge
      ? offers.find(o => o.a.id === 'study_guide') : offers[sample % offers.length]
    stage = a.id
    chip.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    const r = rect(Math.floor(sample / offers.length) % 2 ? price : effect), target = hit(face, r)
    const press = { ...center(r), detail: 1, bubbles: true, cancelable: true, pointerType: touch ? 'touch' : 'mouse' }
    window.flush(() => {
      // A resize can put the next test's button at the exact same point.
      // Treat this as a fresh press. counterPayouts checks rapid repeats.
      for (const event of [new PointerEvent('pointerdown', press), new PointerEvent('pointerup', press), new MouseEvent('click', press)]) {
        Object.defineProperty(event, 'timeStamp', { value: event.timeStamp + sample * 1000 })
        target.dispatchEvent(event)
      }
    })
    check(window.moved.length === 1 && window.moved[0].key === a.key &&
      !Object.keys(window.moved[0].plan).length, 'wrong command')
    if (charge) {
      stage = 'first power counter'
      check(!face.querySelector('[data-stat=power]'), 'power already visible')
      const tile = rect(face)
      window.show(charged, 'badges-0', 101 + sample)
      await settle()
      for (const stat of ['strength', 'power', 'virus']) {
        const token = face.querySelector('.token[data-stat="' + stat + '"]')
        check(token?.textContent === '1' && rect(token).height > 0, 'missing ' + stat)
      }
      check(Math.abs(rect(face).height - tile.height) < 1 && Math.abs(rect(face).width - tile.width) < 1,
        'counter changed card dimensions')
      const next = charged.actions.find(o => o.card === a.card && o.kind === a.kind)
      check(next && face.dataset.action === next.key, 'missing updated shortcut')
      const badge = face.querySelector('.activation[data-priced]')
      badge.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      placement(face, badge)
      hit(face, rect(badge.querySelector('.chipPrice')))
      hit(face, rect(badge.querySelector('.chipEffect')))
    }
  }
}

const fixtures = { board: [fixture(false), fixture(true)], cases }
let count = 0
await walkTableGroups('Ability badges', async profiles => {
  const first = profiles[0]
  const { p, touch, errors } = await tablePage(...first.layout.slice(0, 2), false, first)
  try {
    await p.evaluate(data => { window.fixtures = data }, fixtures)
    await p.keyboard.press('Tab')
    for (const locale of locales) {
      await setLocale(p, locale)
      for (const { layout, label, mixedPrimary, index } of profiles) {
        try {
          if (profiles.length > 1) {
            const [width, height] = layout
            await p.setViewportSize({ width, height })
            await checkLayout(p, layout)
          }
          await p.evaluate(walk, { touch: touch || mixedPrimary === 'touch', sample: count++,
            deposit: locale === locales[index % locales.length] })
          assert.deepEqual(errors, [])
        } catch (error) {
          console.error(label, locale)
          throw error
        }
      }
    }
  } finally {
    await p.close()
  }
})
console.log(count, 'layout and language pairs passed on single and stacked cards')
