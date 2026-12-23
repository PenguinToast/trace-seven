import { decision as open } from '../../../../tests/recovery/continuation.mjs'
import { answerQuestion } from '../../../../engine/effects.ts'
import { cardPool } from '../../../../engine/cardPool.ts'
import { pointTotal } from '../../../../engine/playerStats.ts'
import { refreshed } from './reviewed.mjs'
import assert from 'node:assert/strict'
// Each group uses the original position, answer and receipt. Bind any
// outstanding effects to their physical source before applying that answer.
const groups = [
  [
    'first-encounters',
    [
      387, 392, 393, 400, 405, 411, 417, 420, 433, 440, 446, 651, 679, 695, 700, 714, 903, 909, 930, 959, 960,
      965, 978, 981, 983,
    ],
  ],
  ['first-access', [384, 388, 394, 416, 422, 426, 435, 608, 638, 658, 818, 835, 876, 893, 949]],
  [
    'first-install',
    [
      365, 368, 375, 382, 390, 391, 404, 407, 423, 459, 469, 471, 472, 474, 476, 607, 650, 668, 781, 824, 882,
      966, 971,
    ],
  ],
  [
    'first-effects',
    [359, 364, 421, 436, 481, 598, 622, 628, 642, 704, 705, 784, 787, 817, 831, 832, 889, 904, 906, 931, 932],
  ],
  ['first-piles', [370, 415, 419, 601, 614, 629, 630, 799, 800, 850, 862, 884, 908, 927]],
]
export function first(source) {
  return groups.map(([name, indices]) => [name, indices.map((i) => bind(source, i))])
}

function copy(pile, id) {
  const matching = pile.filter((p) => p.id === id)
  assert.equal(matching.length, 1, 'Ambiguous ' + id)
  return matching[0].uid
}

function bind({ visibility, continuation, capture, fixtures, material, hash }, i) {
  visibility.add(i)
  const g = open(fixtures[i])
  if (['runner', 'corp'].some((side) => pointTotal(g, g[side]) !== material(g)[side][3])) refreshed.add(i)
  const s = g.decisionState().selection
  let row
  if ([387, 390, 668, 959].includes(i)) {
    row = capture(i)
    const { run } = g
    if (run)
      row.route = {
        phase: run.phase,
        source: run.source?.uid,
        ice: run.ice?.uid,
        run: material(g).run,
        rows: run.subs.map((r) => [!!r.broken, !!r.fired]),
      }
  } else row = continuation(i)
  assert(!row.paths)
  row.manual = true
  const resume = (instruction, options = {}) => Object.assign(row, { first: { instruction, ...options } })
  const trigger = (event) => ({ Trigger: event })
  const ability = (n) => ({ Ability: n })
  const stage = (instruction, options = {}) =>
    Object.assign(row, { stage: { source: s.p.uid, instruction, ...options } })
  if ([387, 420, 651, 668, 959, 965, 978].includes(i)) {
    for (const answer of row.answers) {
      const fork = open(fixtures[i])
      const result = answerQuestion(fork.current, answer.pick)
      assert(result.done)
      const stops = fork.transcript.project('runner').events.filter((e) => e.kind === 'run' && e.outcome)
      const stop = stops.at(-1)?.outcome
      assert.equal(stops.length, fork.run.ended ? 1 : 0)
      if (stop) {
        assert.equal(fork.run.flags.reportedStop, 1)
        answer.delta.run = null
        answer.stop = [stop.server, stop.kind === 'stop' ? 'ice' : stop.kind, stop.iceAhead]
      } else {
        answer.first = i === 387 || i === 668 ? ['runner', 'approach-ice'] : ['runner', 'encounter-ice']
        answer.stop = null
      }
    }
  }
  if ([393, 909].includes(i))
    for (const a of row.answers)
      if (!a.next)
        a.first = ['runner', i === 393 && !row.actions[a.pick].answer ? 'encounter-ice' : 'movement']
  if (i === 359) return resume('charge', { finish: true })
  if (i === 365 || i === 607)
    return Object.assign(stage(trigger('TurnStarted')), { first: { instruction: 'held' } })
  if (i === 368 || i === 375) return Object.assign(stage(ability(1)), { first: { instruction: 'held' } })
  if (i === 598)
    return Object.assign(stage('Play', { finish: true }), { first: { instruction: 'gained-virus' } })
  if (i === 419) return stage(ability(0), { completed: 1 })
  if (i === 433) return resume('subtype', { parent: 'run' })
  if (i === 601 || i === 629 || i === 630) return resume('stack-copy', { offer: i !== 629 })
  if (i === 614) return resume('bottom')
  if (i === 784) {
    for (const a of row.actions) {
      assert(['odd', 'even'].includes(a.value))
      a.value = a.value === 'odd'
    }
    return resume('wager', { finish: true })
  }
  if (i === 817) {
    for (const a of row.actions) if (a.value === 'remove') a.value = 'remove-tag'
    return resume('bonus')
  }
  if (i === 983)
    return resume('breaker', {
      breakers: g.rig.filter((t) => g.run.flags['breaker:' + t.uid]).map((t) => t.uid),
    })
  if (i === 416) {
    // Identical prints still represent distinct physical choices.
    assert.deepEqual(
      row.actions.map((a) => [a.id, a.value]),
      g.corp.deck.slice(0, 3).map((t) => [t.id, t.uid]),
    )
    return resume('reveal', { count: 3, parent: 'run' })
  }
  if (i === 705) return resume('transfer', { finish: true })
  if (i === 469) return resume('move', { source: s.t.uid })
  if (i === 651) return resume('tag')
  if (i === 978 || i === 420) return resume('spend')
  if (i === 714 || i === 965) return resume('pay', { trash: i === 714 })
  if (i === 903 || i === 930) {
    for (const a of row.answers) {
      if (!a.next) a.first = ['runner', 'encounter-ice']
      else if (i === 903) {
        // The first break is optional now, just like subsequent breaks.
        assert(a.next[2].every((t) => t.value.startsWith('sub/')))
        a.next[2].push({ kind: 'choice', value: 'done' })
      }
    }
    return resume(i === 903 ? 'combined' : 'variable')
  }
  if (i === 908) {
    row.retiredDecline = row.actions.length - 1
    return stage(trigger('Scored'))
  }
  if ([799, 800].includes(i)) {
    if (i === 799) delete row.manual
    for (const list of [row.actions, ...row.answers.map((a) => a.next?.[2])].filter(Boolean))
      for (const a of list) {
        if (a.mode === 'decline') {
          delete a.mode
          a.answer = false
        }
      }
    return stage('Play', {
      finish: true,
      ...(i === 800 ? { prior: [{ runner: { assign: s.server } }] } : {}),
    })
  }
  if (i === 668) return resume('jack', { parent: 'run' })
  if (i === 959) return resume('copied', { parent: 'run' })
  if (i === 949) return resume('replace', { parent: 'run', finish: true, endBreach: true })
  if (i === 423)
    return resume('swap-approached', { source: copy([...g.corp.other, ...g.corp.discard], 'mitra_aman') })
  if (i === 390) {
    row.stage = { source: s.p.uid }
    for (const a of row.answers) {
      const fork = open(fixtures[i])
      const t = fork.decisionState().selection.q
      answerQuestion(fork.current, a.pick)
      assert.equal(t.host?.uid ?? t.host, row.actions[a.pick].card)
      a.fact = { isolated_choice: { host: [t.uid, row.actions[a.pick].card] } }
    }
    return resume('host')
  }
  if (i === 932) return resume('trash-limit', { finish: true })
  if (i === 904) return Object.assign(stage(trigger('Scored')), { retiredTarget: true })
  if (i === 906) return resume('power')
  if (i === 981) return resume('swap')
  if (i === 850) {
    for (const a of row.answers)
      if (!row.actions[a.pick].answer) {
        const fork = open(fixtures[i])
        answerQuestion(fork.current, a.pick)
        const corp = material(fork).corp
        corp[3] = pointTotal(fork, fork.corp)
        a.delta.corp = corp
      }
    return stage('Play', { prior: [{ runner: { assign: s.server } }], finish: true })
  }
  if (i === 971) {
    for (const a of row.answers)
      if (a.delta.servers)
        a.delta.servers = a.delta.servers.filter(
          ([id, ice, root]) => !id.startsWith('remote') || ice.length || root.length,
        )
    return stage(ability(0))
  }
  if (i === 370) return resume('recycle', { source: copy(g.runner.other, 'the_back') })
  if (i === 391) return resume('swap-ice')
  if (i === 400)
    return resume('repeat-cost', { parent: 'run', source: copy(g.corp.scored, 'sisyphus_protocol') })
  if (i === 405) {
    for (const a of row.answers) if (!a.next) a.first = ['runner', 'approach-ice']
    return resume('repeat', { parent: 'run' })
  }
  if (i === 459) {
    delete row.manual
    for (const a of row.answers) {
      a.firstSettle = 'install'
      a.soleDestinationId = row.actions[a.pick].id
    }
    return resume('enforce', { finish: true })
  }
  if (i === 471 || i === 476) {
    for (const list of [row.actions, ...row.answers.map((a) => a.next?.[2])].filter(Boolean))
      for (const a of list) {
        if (a.mode?.startsWith('remote')) {
          a.value = a.mode
          delete a.mode
        }
      }
    return resume('remote', { limit: i === 471 ? 1 : 2 })
  }
  if (i === 481) return resume('hand', { parent: 'run' })
  if (i === 787) {
    for (const a of row.actions) {
      assert(['credit', 'trash'].includes(a.value))
      assert.equal(s.cost, 3)
      a.value = a.value === 'credit' ? 0 : 1
    }
    return resume('protect')
  }
  if (i === 884) {
    for (const a of row.answers) {
      a.delta.servers = (a.delta.servers ?? material(g).servers).filter(
        ([id, ice, root]) => !id.startsWith('remote') || ice.length || root.length,
      )
    }
    return resume('recycle-rd')
  }
  if (i === 889) return resume('virus', { gain: true })
  if (i === 931) return resume('placed')
  if (i === 966) return resume('deva')
  if (i === 388) return resume('more', { parent: 'run', extra: g.run.extra })
  if ([638, 658, 435, 608].includes(i)) {
    if (i === 608) for (const a of row.actions) if (Number.isInteger(a.mode)) a.amount = a.mode
    return resume('breach', { ordered: i === 435 })
  }
  if (i === 411) return resume('derez', { parent: 'run' })
  if (i === 421) return resume('reward')
  if (i === 781) {
    assert.equal(s.discount, 0)
    return resume('buy')
  }
  if (i === 960) {
    row.stage = { source: s.p.uid }
    for (const a of row.answers) {
      const r = a.delta.run
      const index = g.servers
        .find((t) => t.id === r[0])
        .ice.findIndex((p) => p.uid === row.actions[a.pick].card)
      assert.equal(index, r[1])
      a.fact = { isolated_choice: { passed: row.actions[a.pick].card, inside: index } }
      // The current movement step still owes the pass decrement.
      r[1]++
    }
    return resume('copy', { parent: 'run' })
  }
  if (i === 407) return resume('aside')
  if (i === 824) return resume('false-echo', { parent: 'run' })
  if (i === 650 || i === 882) {
    if (i === 650) for (const a of row.answers) if (!a.next) a.first = ['runner', 'approach-server']
    const site = g.servers.find((t) => t.root.includes(s.p))
    assert(site)
    for (const a of row.answers) {
      const payload = a.delta['corp.other']
      if (!payload) continue
      const onHost = payload.filter((card) => card.at(-1) === s.p.id)
      assert.equal(onHost.length, 1)
      const servers = structuredClone(material(g).servers)
      servers.find(([id]) => id === site.id)[2].push(...onHost)
      a.delta.servers = servers
      a.delta['corp.other'] = payload.filter((card) => card.at(-1) !== s.p.id)
    }
    if (i === 882) return stage(ability(0))
    const guest = g.corp.other.find((t) => t.host === s.p || t.host === s.p.uid)
    assert(guest)
    row.firstMigrate = { hosted: guest.uid, server: site.id, route: row.route.run }
    return resume('wake', { parent: 'run' })
  }
  if (i === 446) return resume('pass')
  if (i === 704) {
    const effects = g.decisionState().active[0].state.row.effects
    const paid = (side) =>
      effects
        .filter((t) => t.kind === 'credits' && t.side === side)
        .reduce((total, t) => total + t.before - t.after, 0)
    return resume('standalone-trace', { corp: paid('corp'), runner: paid('runner') })
  }
  if (i === 622 || i === 628) {
    for (const a of row.answers) {
      const fork = open(fixtures[i])
      const target = fork.decisionState().selection.t
      const result = answerQuestion(fork.current, a.pick)
      if (result.done && !target.marks.preventExpose) {
        for (const seat of a.information.seats) {
          assert.deepEqual(seat.revealed, [])
          seat.revealed.push(target.id)
        }
      }
    }
    for (const list of [row.actions, ...row.answers.map((a) => a.next?.[2])].filter(Boolean))
      for (const a of list)
        if ('value' in a) {
          assert(['no', 'trash', 'pay'].includes(a.value))
          a.value = { no: false, trash: 0, pay: 1 }[a.value]
        }
    return resume('expose')
  }
  if (i === 831 || i === 832) return resume('inspect-grip', { accepted: i === 832 })
  if (i === 364 || i === 436 || i === 642) {
    const trace = g.decisionState().active.find((t) => t.owner.mechanic === 'trace')?.state
    if (!trace)
      for (const a of row.answers) {
        const fork = open(fixtures[i])
        assert.equal(fork.flags.trace, 6)
        answerQuestion(fork.current, a.pick)
        a.first = { trace: fork.flags.trace }
      }
    return resume(
      'reduce',
      trace ? { trace: trace.p.uid, arrow: trace.origin.arrow - 1 } : { base: g.flags.trace },
    )
  }
  if (i === 404) {
    for (const a of row.answers) if (!a.next) a.first = ['runner', 'approach-ice']
    return resume('install-order', { parent: 'run' })
  }
  if (i === 893) return resume('replace-hq')
  if (i === 695)
    return Object.assign(stage(trigger('EncounterEndedAfterBreak')), {
      first: {
        instruction: 'held',
        designated: g.rig.flatMap((p) =>
          Object.keys(p.marks)
            .filter((k) => k.startsWith('server:'))
            .map((k) => [p.uid, k.slice(7)]),
        ),
      },
    })
  if (i === 384 || i === 818) {
    if (i === 818) for (const a of row.answers) a.firstSettle = 'public-archives'
    // The direct-access unit setup left a placeholder run. The native
    // final host action closes that access and the otherwise empty run.
    if (i === 384) {
      for (const a of row.answers)
        if (!a.next) {
          assert(g.run.phase === 'approach-ice' && !g.run.ice)
          a.delta.run = null
        }
    }
    return resume('archive', { parent: 'run' })
  }
  if (i === 382) return Object.assign(stage(trigger('Scored')), { first: { instruction: 'held' } })
  if (i === 440 || i === 700 || i === 392) {
    if (i === 700) assert.equal(s.p.marks[g.run.ice.uid], 1)
    for (const a of row.answers)
      if (!a.next) a.first = ['runner', row.actions[a.pick].answer ? 'movement' : 'encounter-ice']
    return resume('bypass', {
      pending: i === 440 ? g.decisionState().active.at(-1).state.remaining.list[0].card.uid : undefined,
      mark: i === 700 ? g.run.ice.uid : undefined,
      grant:
        i === 700
          ? copy(
              g.servers.flatMap((t) => t.ice),
              'sensei',
            )
          : undefined,
    })
  }
  if (i === 876) return resume('fee')
  if (i === 387) return resume('trash-or-end', { parent: 'run' })
  if (i === 394) return resume('recover', { parent: 'run' })
  if (i === 426) return resume('grip-trash', { source: g.run.source.uid, remaining: 1 })
  if (i === 835) {
    for (const a of row.answers) {
      assert.equal(a.delta.run[0], 'hq')
      const fork = open(fixtures[i])
      answerQuestion(fork.current, a.pick)
      const runner = material(fork).runner
      runner[3] = pointTotal(fork, fork.runner)
      a.delta.runner = runner
      // The transient HQ access belongs to an effect outside a run.
      a.fact = { isolated_choice: { breach: a.delta.run } }
      a.delta.run = null
    }
    return stage('Play', { finish: true })
  }
  // The old "select a discarded copy" menu was not committed.
  // Rebuild the naming domain from the pinned physical pool. A name
  // absent from Archives exercises the old no-retrieval branch.
  if (i === 862) {
    const pool = cardPool(g)
    const ids = pool.all
      .filter((c) => pool.includesDesign(c.id, g.publicFormat ?? 'unlimited') && c.id !== s.p.id)
      .map((c) => c.id)
      .sort()
    assert.equal(ids.length, new Set(ids).size)
    for (const a of row.answers) {
      const pick = row.actions[a.pick]
      const id = pick.id ?? ids.find((name) => !g.corp.discard.some((t) => t.id === name))
      assert(pick.id || pick.mode === 'decline')
      a.pick = ids.indexOf(id)
      assert(a.pick >= 0)
    }
    row.actions = { names: hash(ids) }
    return stage(trigger('Played'), { finish: true })
  }
  if (i === 927) {
    for (const t of row.actions)
      if (t.mode === 'decline') {
        delete t.mode
        t.answer = false
      }
    return stage(trigger('FirstIceRezzed'), { subject: s.t.uid, prior: [{ answer: true }] })
  }
  if (i === 422) return resume('optional-hq')
  // A synthetic pass on an unrezzed card can have placeholder rows.
  // Only the pending host triggers actually fire.
  if (i === 417) {
    assert(!g.run.ice.rezzed)
    assert(row.route.rows.every(([a, b]) => !a && !b))
    row.route.rows = []
    const [queued] = g.decisionState().active.at(-1).state.remaining.list
    const other = queued.card
    assert.equal(other.host, g.run.ice)
    assert.notEqual(other, s.p)
    assert.equal(other.id, s.p.id)
    return resume('pass-host', { sibling: other.uid })
  }
  if (i === 472)
    return resume('faceup', { source: s.t.uid, playing: copy(g.corp.other, 'mitosis'), finish: true })
  if (i === 474) return resume('offer-rez', { source: s.replacement.uid })
  if (i === 679) {
    for (const a of row.answers) {
      if (!a.next) {
        const fork = open(fixtures[i])
        answerQuestion(fork.current, a.pick)
        assert.equal(fork.run.flags.derezzedIce, 1)
        a.first = { derezzed: g.run.ice.uid }
      }
      for (const t of a.next?.[2] ?? []) if (t.value === 'decline') t.value = false
    }
    return resume('protect-break', { parent: 'run' })
  }
  if (i === 393) return row
  if (i === 415) return stage(trigger('RezzedAgainstThisServer'))
  if (i === 909) return stage(trigger('PassedHere'), { subject: s.t.uid, parent: 'Run' })
  throw new Error('Unbound recovery sample ' + i)
}
