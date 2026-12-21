import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { target, choose, attack, finish, start, rezRoot, use, during } from './roots.ts'

test('News Now Hour blocks a current event until the Runner trashes it', () => {
  const g = fixture(true), root = live(g, 'the_news_now_hour'), current = add(g, 'employee_strike')
  g.runner.credits = 15
  g.active = 'runner'
  start(g)
  assert.ok(!actions(g).some(target(current)))
  choose(g, a => a.kind === 'run' && a.server === root.server)
  during(g, a => a.access === 'trash')
  finish(g)
  choose(g, target(current))
  finish(g)
  assert.ok(!g.runner.hand.includes(current))
})

test('Blacklist prevents Clone Chip from installing a heap program until it leaves play', () => {
  const g = fixture(true), root = live(g, 'blacklist'), chip = install(g, 'clone_chip')
  const program = add(g, 'cleaver', 'discard')
  g.runner.credits = 15
  g.active = 'runner'
  start(g)
  assert.ok(!g.canInstall(program))
  choose(g, a => a.kind === 'run' && a.server === root.server)
  during(g, a => a.access === 'trash')
  finish(g)
  use(g, chip)
  if (actions(g).some(target(program))) choose(g, target(program))
  finish(g)
  assert.equal(program.zone, 'installed')
})

test('Trashing Malia restores the selected resource and its printed action', () => {
  const g = fixture(true), account = install(g, 'liberated_account')
  const root = live(g, 'malia_z0l0k4')
  g.active = 'runner'
  start(g)
  assert.ok(!actions(g).some(target(account)))
  choose(g, a => a.kind === 'run' && a.server === root.server)
  during(g, a => a.access === 'trash')
  finish(g)
  const credits = g.runner.credits
  assert.ok(actions(g).some(target(account)))
  use(g, account)
  finish(g)
  assert.equal(g.runner.credits, credits + 4)
})

test('Warden Fatuma’s first arrow fires before Eli can end the run', () => {
  const g = fixture(true), root = live(g, 'warden_fatuma')
  live(g, 'eli_1_0', root.server)
  attack(g, root)
  finish(g)
  assert.equal(g.runner.clicks, 2)
  assert.ok(!g.flags.success)
})

test('Trieste prevents breaker use on Eli but cannot prevent spending clicks on Eli itself', () => {
  const g = fixture(true), ice = live(g, 'eli_1_0', 'rd'), breaker = install(g, 'corroder')
  live(g, 'trieste_model_bioroids')
  attack(g, ice)
  while (!actions(g).some(a => a.kind === 'runner-ability')) choose(g, a => a.kind === 'continue')
  assert.ok(!actions(g).some(a => a.card === breaker.uid && !!a.breakQuote))
  choose(g, a => a.kind === 'runner-ability')
  choose(g, a => a.subIndex === 1)
  assert.ok(g.run!.subs[1].broken)
  assert.equal(g.runner.clicks, 2)
})

test('Front Company can only be rezzed on the Corp turn', () => {
  const g = fixture(true), root = install(g, 'front_company', 'new')
  g.corp.credits = 20
  g.apply('corp', 'stop/approach-ice/always')
  install(g, 'ice_wall', root.server)
  attack(g, root)
  while (!actions(g).some(a => a.kind === 'rez')) choose(g, a => a.kind === 'continue')
  assert.ok(!actions(g).some(a => a.kind === 'rez' && a.card === root.uid))
  finish(g)
  for (let i = 0; i < 3; i++) choose(g, a => a.kind === 'credit')
  choose(g, a => a.kind === 'end-turn')
  finish(g)
  rezRoot(g, root)
  assert.ok(root.rezzed)
})

test('Zealous Judge needs a tag before rez and can then give a second', () => {
  const g = fixture(true), root = install(g, 'zealous_judge', 'new')
  const drago = live(g, 'drago_ivanov')
  drago.counters.advancement = 2
  g.corp.credits = 20
  start(g)
  assert.ok(!actions(g).some(target(root)))
  use(g, drago)
  rezRoot(g, root)
  finish(g)
  assert.ok(root.rezzed)
  use(g, root)
  finish(g)
  assert.equal(g.runner.tags, 2)
})
