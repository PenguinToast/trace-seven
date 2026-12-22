// Consecutive, seat-projected decisions in the actual table. Interrupt each
// cue by restoring an earlier branch while it is still on screen.
import assert from 'node:assert/strict'
import { checkLayout } from './responsive.mjs'
import { scenarios } from './boardMotionCases.mjs'
import { tablePage, walkTableGroups } from './browserTable.mjs'

async function exercise({ hand, still, label }) {
  const root = document.documentElement
  root.dataset.actionHand = hand
  const find = selector => document.querySelector(selector)
  const all = selector => [...document.querySelectorAll(selector)]
  const tick = () => new Promise(resolve => requestAnimationFrame(resolve))
  const moving = '.counterTrail, .damageGuard, .runBranch, .scoreOutline, [data-archive-uid] .faceReverse'
  const effects = moving + ', .deckPeek, .archivesFlip'
  let context, clipped = 0
  const check = (ok, reason) => { if (!ok) throw Error(context + ' · ' + reason) }
  async function expect(selector, hidden) {
    const start = performance.now()
    while (!find(selector) && performance.now() - start < 1500) {
      if (hidden && performance.now() - start > 425 && hidden()) { clipped++; return }
      await tick()
    }
    check(find(selector), 'Missing ' + selector)
    return find(selector)
  }
  const inside = el => {
    const r = el.getBoundingClientRect()
    check(r.width && r.height && r.left >= -1 && r.right <= innerWidth + 1 && r.top >= -1 &&
      r.bottom <= innerHeight + 1, 'Clipped ' + el.className + ' ' + JSON.stringify(r))
    check(getComputedStyle(el).pointerEvents === 'none', el.className + ' takes input')
  }
  for (const { id, frames } of window.cases) for (const side of ['corp', 'runner']) {
    context = [label, hand, still ? 'still' : 'motion', id, side].join(' ')
    const v = frames[1][side], prefix = hand + id + side + still
    const show = (step, branch = 0) => {
      const view = frames[step][side], brief = { id: prefix, side, branch, level: 0, revision: step }
      window.show(view, prefix, step, { view, step, brief, chat: [] })
    }
    show(0)
    if (id === 'transfer' || id === 'charge') find('.rig').scrollIntoView({ block: 'center' })
    await tick()
    show(1)
    if (id === 'stack' || id === 'peek') {
      if (side === 'runner') {
        inside(await expect('.deckPeek'))
        const expected = v.events.findLast(e => e.kind === 'look').ids.map(id => String(window.lang.title({ id })))
        const names = all('.peekTitle').map(el => el.textContent)
        check(names.length && names.every((name, i) => name === expected[i]), 'Wrong deck order')
        if (names.length < expected.length)
          check(find('.peekHeading').textContent.endsWith('+' + (expected.length - names.length)), 'Missing overflow count')
        if (still) check(!find('.peekEntry').getAnimations().length, 'Moving private cards')
      } else {
        await tick(); await tick(); await tick()
        check(!find('.deckPeek'), 'Opponent saw private cards')
      }
    } else if (id.startsWith('archives')) {
      if (id === 'archives-picks' && side === 'runner') {
        check((await expect('.archivesFlipCount')).textContent.includes('+3'), 'Wrong picker count')
        check(all('.quickPortrait .archivesFlipBadge').length === 3, 'Missing Archives copy badges')
        if (!still) {
          await expect('[data-archive-uid] .faceReverse')
          const old = frames[0][side].corp.discard
          for (const row of all('[data-archive-uid]')) {
            const card = old.find(f => f.uid === row.dataset.archiveUid)
            check(!!row.querySelector('.faceReverse') === (!card?.id || !!card.facedown), 'Wrong picker copy')
          }
        }
        check(!find('.archivesFlip'), 'Duplicate Archives reveal')
      } else {
        inside(await expect('.archivesFlip .discardHeading'))
        const total = id === 'archives-large' ? 8 : 3
        const length = all('.archivesFlip .discardTitle').length
        check(length >= 3 && length <= Math.min(total, 5) && all('.archivesFlip .discardPage').length === 1 &&
          find('.archivesFlip .discardHeading').textContent.includes('+' + total), 'Wrong reveal count')
        check(!!find('.archivesFlip .discardSheet') === !still, 'Wrong Archives movement')
        if (id === 'archives-steal') {
          show(2)
          check(!find('.archivesFlip'), 'Reveal covered steal')
        }
      }
    } else if (still) {
      await tick(); await tick()
    } else if (id.startsWith('score')) {
      const offered = v.actions.find(a => a.kind === 'score')
      check(all('.scoreOutline').length === Number(side === 'corp') &&
        find('.scoreOutline')?.parentElement.dataset.uid === offered?.card, 'Wrong scoring copy or seat')
    } else if (id === 'block' || id === 'partial') {
      const guard = await expect('.damageGuard')
      inside(guard)
      check(id === 'block'
        ? guard.dataset.prevented === '3' && !!find('.guardShield') && !find('.shockline')
        : guard.dataset.remaining === '1' && all('.guardPip').length === 3 && all('.guardSafe').length === 2, 'Wrong prevention')
    } else if (id === 'transfer' || id === 'charge') {
      const from = v.rig[0].uid, to = v.rig.at(-1).uid
      const covered = uid => {
        const card = find('.rig .face[data-uid="' + uid + '"]')
        const badge = card.querySelector('.token[data-stat="' + (id === 'charge' ? 'power' : 'virus') + '"]')
        return ![card, badge].filter(Boolean).some(el => {
          const r = el.getBoundingClientRect()
          return card.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2))
        })
      }
      const route = await expect('.counterTrail', () => covered(from) || covered(to))
      if (route) check(route.dataset.from === from && route.dataset.to === to, 'Wrong counter source or recipient')
    } else if (id.startsWith('forced')) {
      await expect('.runBranch[data-direction=out] .branchRing')
      check(find('.runMarker').closest('[data-site]').dataset.site === 'hq', 'Marker followed forced ice')
      show(2)
      if (id === 'forced') await expect('.runBranch[data-direction=back] .branchRing')
      else check(!find('.runBranch, .runMarker'), 'Stopped run resumed')
    }
    if (still) check(!find(moving), 'Reduced motion ignored')
    check(root.scrollWidth <= innerWidth + 1, 'Page overflow')
    show(0, 1)
    check(!find(effects), 'Stale effect after rewind')
  }
  return clipped
}

let clipped = 0
const failures = []
const cases = scenarios.filter(c => new RegExp(process.env.CASE ?? '').test(c.id))
assert(cases.length, 'No matching cases')
async function walk(profile, { p, press, sent, errors }) {
  let covered = 0
  for (const hand of ['right', 'left']) {
    covered += await p.evaluate(exercise, { hand, still: false, label: profile.label })
    if (!cases.some(c => c.id === 'archives-picks')) continue
    const open = () => p.evaluate(() => {
      const { frames } = window.cases.find(c => c.id === 'archives-picks')
      const id = crypto.randomUUID()
      window.show(frames[0].runner, id)
      window.show(frames[1].runner, id, 1)
      return frames[1].runner.actions.find(a => a.id === 'offworld_office').key
    })
    const key = await open()
    await press(p.locator('[data-archives-key="' + key + '"] [data-quick-verb=access]'))
    const confirm = p.locator('[data-resolve-archives]')
    if (profile.layout[0] === 382 && profile.layout[1] === 580) {
      await p.setViewportSize({ width: 669, height: 867 })
      await p.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)))
      await p.setViewportSize({ width: 382, height: 580 })
      await confirm.press('Enter')
    } else await press(confirm)
    assert.equal((await sent())[0].plan.archives.picks[0].key, key)
    await open()
    for (const tab of ['manual', 'quick']) {
      await press(p.locator('[data-archives-' + tab + ']'))
      assert.match(await p.locator('.archivesFlipCount').innerText(), /\+3/)
      assert.equal(await p.locator('[data-archive-uid] .faceReverse').count(), 0)
    }
    await press(p.locator('.quickCardName button[aria-expanded]'))
    assert(await p.evaluate(() => [...document.querySelectorAll('[data-archive-uid]')].every(row => {
      const cards = window.cases.find(c => c.id === 'archives-picks').frames[0].runner.corp.discard
      const old = cards.find(f => f.uid === row.dataset.archiveUid)
      const badge = row.querySelector('.archivesFlipBadge'), copy = row.querySelector('.abilityCopy')
      return !!badge === (!old?.id || !!old.facedown) &&
        (!badge || !copy || copy.getBoundingClientRect().bottom <= badge.getBoundingClientRect().top + 1)
    })))
  }
  await p.emulateMedia({ reducedMotion: 'reduce' })
  await p.waitForFunction(() => document.documentElement.classList.contains('still'))
  await p.evaluate(exercise, { hand: 'right', still: true, label: profile.label })
  assert.deepEqual(errors, [])
  return covered
}
await walkTableGroups('Board motion', async profiles => {
  const jobs = profiles.values()
  async function worker() {
    const first = profiles[0]
    const page = await tablePage(...first.layout.slice(0, 2), true, { ...first, locale: 'de' })
    const { p } = page
    p.setDefaultTimeout(5000)
    try {
      await p.evaluate(cases => { window.cases = cases }, cases)
      for (const profile of jobs) {
        if (profiles.length > 1) {
          const [width, height] = profile.layout
          await p.setViewportSize({ width, height })
          await p.emulateMedia({ reducedMotion: 'no-preference' })
          await p.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)))
          await checkLayout(p, profile.layout)
        }
        try {
          const covered = await walk(profile, page)
          clipped += covered
          if (covered) console.log(profile.label, 'covered counter routes', covered)
        } catch (error) {
          failures.push(profile.label)
          console.error(profile.label, error)
        }
      }
    } finally {
      await p.close()
    }
  }
  await Promise.all(Array.from({ length: Math.min(profiles.length, Number(process.env.WALK_WORKERS ?? 3)) }, worker))
})
console.log('Counter trails omitted for clipped or covered endpoints', clipped)
assert.deepEqual(failures, [])
