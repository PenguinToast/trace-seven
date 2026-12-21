// Preloaded in each isolated Node test worker, including the build's rules checks.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { enableCompileCache } from 'node:module'
import type { View } from '../types.ts'
import type { Message } from '../engine/messages.ts'

// Reuse compiled modules across workers. V8 coverage needs fresh bytecode.
if (!process.env.NODE_V8_COVERAGE) enableCompileCache()

// Audit real projections, including hidden information and generated costs.
if (/[/\\]tests[/\\](?:engine|heist|matches|rulings)[/\\]/.test(process.argv[1])) {
  const { Match } = await import('../engine.ts')
  const { checkPaymentClaims } = await import('./audit/paymentAudit.ts')
  const { checkPuzzleOptions, checkPuzzlePlan } = await import('./audit/puzzleParity.ts')
  const { validateBoundary } = await import('../engine/restore/obligations.ts')
  // Exercise real argument shapes too. TypeScript permits surplus fields
  // when a caller passes an existing object into a narrower rule.
  const apply = Match.prototype.apply
  Match.prototype.apply = function (...args) {
    const [side, key, plan] = args
    const before = plan && Object.keys(plan).length && project.call(this, side, false)
    const result = apply.apply(this, args)
    if (before) checkPuzzlePlan(before, key, plan)
    checkPaymentClaims(this)
    if (!this.winner) validateBoundary(this, this.decisionState())
    return result
  }
  const { playedMove, validPlaybackMove, moveMessage } = await import('../engine/playbackMove.ts')
  const { promoteView } = await import('../engine/promoteReplay.ts')
  const { validMessage } = await import('../engine/legacyMessages.ts')
  const { summarizeChanges } = await import('../ui/table/changeSummary.ts')
  const { preventionMenu } = await import('../ui/table/encounterOffers.ts')
  const { panelAbilitySources } = await import('../ui/table/abilitySources.ts')
  const { checkOwners } = await import('./audit/receiptChecks.ts')
  const { translated } = await import('../ui/i18n/messages.ts')
  const { language } = await import('../ui/i18n/translator.ts')
  const builtIn = language('en')
  const { formerSystemTitles, heistCards } = await import('../heist/physical.ts')
  const { cardReference } = await import('../catalog.ts')
  const sharedTitles = new Set([...heistCards.map(c => c.title), ...formerSystemTitles.values()])
  const { localizedCatalog } = await import('../data/localizedCatalog.ts')
  const checked = new Set<string>()
  const packs = new Map<string, Record<string, string>>()
  function check(message: Message) {
    const { key, args } = message
    assert.notEqual(key, '@legacy', 'A new game emitted a legacy caption')
    if (key === '@card' && sharedTitles.has(String(args?.[0])))
      assert.ok(cardReference(message), 'Ambiguous live card title: ' + args?.[0])
    if (!checked.has(key) && key !== '@card' && key !== '@join' && /[a-z]/i.test(key.replace(/\{\w+\}/g, '')) && !builtIn.hasKey(key)) {
      for (const locale of translated) {
        if (!packs.has(locale)) packs.set(locale, JSON.parse(readFileSync('data/languages/' + locale + '.json', 'utf8')))
        let pack = packs.get(locale)!
        if (!Object.hasOwn(pack, key) && !Object.hasOwn(pack, '[subroutine] ' + key)) {
          pack = localizedCatalog(locale)
          packs.set(locale, pack)
        }
        assert.ok(Object.hasOwn(pack, key) || Object.hasOwn(pack, '[subroutine] ' + key), locale + ' missing gameplay key ' + key)
      }
      checked.add(key)
    }
    if (args) for (const value of Object.values(args)) if (typeof value === 'object') check(value)
  }
  function caption(label: string | undefined, message: Message | undefined) {
    if (label === undefined) return
    assert.ok(validMessage(message, label), 'Invalid change caption: ' + label)
    check(message)
  }
  // A summary spans two views. Never pair snapshots from different seats.
  const previous = new WeakMap<InstanceType<typeof Match>, Map<string, View>>()
  const project = Match.prototype.project
  Match.prototype.project = function (...args) {
    const view = project.apply(this, args)
    // A freshly produced view must already be complete and round-trip
    // through the exact validator used for imported recordings.
    assert.equal(promoteView(view, true, check), false, 'Live view needed legacy promotion')
    if (view.actions.some(a => a.terms?.prevention || a.pickPurpose === 'preventDamage')) {
      const menu = preventionMenu(view.actions, view.incomingDamage)
      assert.ok(menu && view.focus?.id, 'Incomplete prevention choice')
      for (const { terms } of menu.offers) assert.ok(terms.prevention, 'Missing prevention terms')
    }
    for (const offers of [view.actions, view.responses, view.nextActions]) {
      for (const { terms } of offers ?? []) {
        if (!terms) continue
        check(terms.effect)
        if (terms.cost) check(terms.cost)
        if (terms.detail) check(terms.detail)
        if (terms.prevention?.gain) check(terms.prevention.gain)
      }
    }
    for (const action of view.actions) {
      const fact = playedMove(view, action.key)
      assert.ok(validPlaybackMove(fact) && fact.kind !== 'legacy', 'Invalid replay move: ' + JSON.stringify(fact))
      check(moveMessage(fact))
    }
    if (view.actions.length && args[0] === view.decision) {
      checkPuzzleOptions(view, key => this.playbackMode(view.side, key))
      // Check every projected activation, even cards absent from the
      // rendered fixtures. A tool used on an accessed card owns its action.
      const sources = panelAbilitySources(view, view.actions)
      for (const a of view.actions) {
        const tool = a.accessSource && a.mode !== 'skip-faceup'
        if (!tool && !a.kind.endsWith('ability') && a.kind !== 'expend' && !a.trigger) continue
        const id = tool ? a.accessSource : a.id ?? view[view.side].hand.find(f => f.uid === a.card)?.id
        const uid = tool ? a.accessUid : a.card
        const source = sources.get(a)
        assert.ok(id && source?.id === id && (!uid || source.uid === uid), 'Missing ability source: ' + a.label)
      }
    }
    const seats = previous.get(this) ?? new Map<string, View>()
    const before = seats.get(args[0])
    seats.set(args[0], view)
    previous.set(this, seats)
    const { targets, rows } = summarizeChanges(before, view)
    checkOwners(args[0], view, rows)
    for (const row of [...targets, ...rows]) {
      if (row.logMessage) {
        assert.equal(row.logMessage.raw, row.label)
        check(row.logMessage.message)
      } else caption(row.label, row.labelMessage)
      caption(row.compactLabel, row.compactMessage)
    }
    return view
  }
}
