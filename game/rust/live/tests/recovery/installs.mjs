// An effect picker may already have a paid parent or be waiting for its
// installation host. Reopen the exact choice on the same physical copy.
import assert from 'node:assert/strict'
import { decision as open } from '../../../../tests/recovery/continuation.mjs'

export function installs({ visibility, continuation, fixtures }) {
  function stage(index, instruction) {
    visibility.add(index)
    const row = continuation(index)
    const { selection, active } = open(fixtures[index]).decisionState()
    const finish = active.at(0)?.owner.mechanic === 'play'
    row.stage = { source: (selection.p ?? active[0].state.p).uid, instruction, finish }
    if (selection.t) {
      row.subjectKey = 't'
      row.stage.subject = selection.t.uid
    }
    if (!row.paths) row.manual = true
    return row
  }
  function heldEvent(i) {
    const row = stage(i, { Trigger: 'SuccessfulCentralEnded' })
    row.stage.parent = 'Run'
    row.hosted = true
    // Match native storage order for 'other', resolving before hosts.
    for (const { delta } of row.answers) {
      const other = delta['runner.other']
      if (other) {
        const playing = other.pop()
        assert.equal(typeof playing, 'string')
        other.unshift(playing)
      }
    }
    return row
  }
  function replacedProgram(i) {
    const row = stage(i, { Install: 'Removed' })
    row.stage.subject = open(fixtures[i]).decisionState().selection.old.uid
    row.subjectKey = 'old'
    return row
  }
  function multipleInstalls(i) {
    const { selection } = open(fixtures[i]).decisionState()
    const row = stage(i, { PaidAmount: selection.n })
    assert.equal(selection.n, 2)
    row.manual = true
    // The previous choice fixed installation order. Only one campaign
    // remains available before the second server declaration.
    for (const path of row.paths) {
      path[2].soleInstall = true
      path[2].print = 'launch_campaign'
    }
    return row
  }
  return [
    [
      'partial-instructions',
      [
        { ...stage(413, { Ability: 0 }), hosted: true },
        stage(647, { Overadvance: 1 }),
        stage(951, 'AfterRowDraw'),
        { ...stage(967, { Trigger: 'SuccessfulRun' }), breakerUse: true },
        stage(1473, { BreakFee: 4 }),
        stage(1546, 'AfterRowDraw'),
        stage(1797, { Converted: 2 }),
        ...[1343, 1802].map((i) => {
          const { active } = open(fixtures[i]).decisionState()
          const pending = active.at(-1).state.remaining
          const [next] = i === 1343 ? pending.opposing : pending.list
          const row = stage(i, { Trigger: i === 1343 ? 'FirstCorpInstall' : 'FirstCentralAccessTrash' })
          if (i === 1802) {
            row.stage.parent = 'Run'
            row.stage.completed = 1
          } else {
            // The first installation left play during Asa's extra install.
            // Current rules skip the obsolete offer to expose that same copy.
            const replaced = row.answers.filter((a) => a.delta['corp.discard']?.includes(next.target.id))
            assert.equal(replaced.length, 1)
            replaced[0].lapsedExposure = next.target.uid
          }
          row.stage.remaining = [
            {
              source: next.card.uid,
              subject: next.target.uid,
              completed: 0,
              trigger: i === 1343 ? 'FirstCorpInstall' : 'CorpTrashedDuringCentralRun',
            },
          ]
          return row
        }),
        heldEvent(1800),
        stage(187, 'ReserveProgram'),
        stage(219, 'TrashedStack'),
      ],
    ],
    [
      'resumed-installs',
      [
        stage(600, { Install: 'Copy' }),
        { ...stage(793, { Trigger: 'TurnStarted' }), hosted: true },
        stage(798, { Install: 'Grip' }),
        stage(808, { Install: { Reinstall: 5 } }),
        stage(853, { Install: 'Free' }),
        { ...stage(1208, { Ability: 0 }), hosted: true },
        replacedProgram(1247),
        { ...stage(1494, { Install: 'Heap' }), retiredDecline: 1 },
      ].map((row) => {
        if (row.index === 853) row.stage.parent = 'Run'
        if ([1208, 1247, 1494].includes(row.index)) delete row.manual
        return row
      }),
    ],
    [
      'operation-installs',
      [84, 171].map((i) => {
        visibility.add(i)
        const { active } = open(fixtures[i]).decisionState()
        return {
          ...continuation(i),
          stage: {
            instruction: 'Play',
            finish: true,
            ...(i === 84 ? { parent: 'Response' } : {}),
            completed: Number(i === 171),
            source: active[0].state.p.uid,
          },
        }
      }),
    ],
    [
      'destination-installs',
      [586, 1133, 1735].map((i) => {
        visibility.add(i)
        const { active, selection } = open(fixtures[i]).decisionState()
        const source = active.find((f) => f.owner.card)?.state.p.uid
        const onScore = i === 1735
        return {
          ...continuation(i),
          stage: {
            instruction: onScore ? { Trigger: 'Scored' } : 'Play',
            finish: !onScore,
            source,
            selected: selection.p.uid,
            ...(onScore ? { parent: 'StartWindow' } : {}),
          },
        }
      }),
    ],
    [
      'selected-modes',
      [326, 361].map((i) => {
        visibility.add(i)
        const { active } = open(fixtures[i]).decisionState()
        const { p, taken } = active.at(-1).state
        const row = continuation(i)
        row.stage = {
          source: p.uid,
          instruction: { Install: { Mode: taken.at(-1) } },
          ...(i === 326 ? { finish: true, parent: 'Run' } : {}),
        }
        return row
      }),
    ],
    [
      'committed-picks',
      [
        stage(860, { PaidAmount: 2 }),
        stage(870, 'Copies'),
        multipleInstalls(1120),
        stage(1276, { Recycle: 1 }),
        stage(1373, { Ambush: null }),
        stage(1389, 'TrashHq'),
        stage(1395, { RecoverFacedown: 1 }),
        stage(1415, 'TrashHq'),
        ...[708, 929].map((i) => {
          const row = stage(i, { Ambush: i === 708 ? 'program' : 'hardware' })
          row.stage.parent = 'Access'
          return row
        }),
      ],
    ],
    [
      'credit-reaction',
      [192, 206, 213, 229, 241].map((i) => {
        const row = stage(i, { Trigger: 'FirstAgendaOpCredit' })
        // The pending bonus draw follows both income and draw in 241.
        row.stage.play_tail = i === 229 ? 'ReturnToDeck' : { After: i === 241 ? 2 : 1 }
        return row
      }),
    ],
    [
      'filtered-draw',
      [194, 203, 214, 222, 263, 333].map((i) => {
        const { active } = open(fixtures[i]).decisionState()
        const { side, n } = active.find((step) => step.owner.mechanic === 'draw').state
        assert.equal(side, 'runner')
        const row = stage(i, { BeforeDraw: n })
        const source = open(fixtures[i]).runner.identity.uid
        if (i === 194) row.stage.remaining = [{ source, trigger: 'TurnStarted', completed: 1 }]
        if (i === 214) row.stage.remaining = [{ source, ability: 0, completed: 1 }]
        if (i === 222) row.stage.play_tail = { After: 1 }
        if (i === 333)
          row.stage.remaining = [{ source: active[0].state.p.uid, trigger: 'OwnRunEnded', completed: 1 }]
        if (i === 203 || i === 333) row.stage.parent = 'Run'
        return row
      }),
    ],
    [
      'retired-payouts',
      [217, 322, 465].map((index) => {
        visibility.add(index)
        return { ...continuation(index), closeRaid: true }
      }),
    ],
    [
      'effect-installs',
      [stage(837, { Ability: 0 }), stage(1194, 'Play'), stage(1252, { Trigger: 'FirstRunnerInstall' })],
    ],
    [
      'paid-programs',
      [1424, 1464].map((i) => {
        const { selection } = open(fixtures[i]).decisionState()
        const row = stage(i, i === 1424 ? { Trigger: 'FirstIcePassed' } : { Equipment: selection.n })
        if (i === 1424) {
          row.stage.parent = 'Run'
          row.movement = true
          row.route.combined = true
        } else {
          assert.equal(selection.n, 6)
        }
        // Neither answer requested optional replacement of an installed program.
        delete row.manual
        return row
      }),
    ],
    [
      'mandatory-installs',
      [606, 1119].map((i) => {
        const row = stage(i, 'Play')
        // These archived questions predate mandatory install selection.
        // Keep the complete archived fork, including its receipt, so native
        // recovery must explicitly reject only the no-longer-legal answer.
        const old = row.actions.length - 1
        assert.equal(row.actions[old].kind, 'choice')
        assert.equal(row.actions[old].mode, 'decline')
        assert.ok((row.answers ?? row.paths.map((p) => p[0])).some((f) => f.pick === old))
        row.retiredDecline = old
        return row
      }),
    ],
  ]
}
