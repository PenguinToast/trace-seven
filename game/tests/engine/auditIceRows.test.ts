import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { breakers } from '../../engine/breakers.ts'
import { add, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'

// Use the printed row number, even for repeated instructions. A later copy
// can resolve on its own if every subroutine before it has been broken.
function scenario(id: string) {
  const g = fixture()
  const ice = rez(g, id)
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  for (let k = 0; k < 5; k++) add(g, 'sure_gamble')
  return { g, ice, r }
}

type Outcome = {
  ended?: boolean, corp?: number, runner?: number, tags?: number, damage?: number,
  core?: number, clicks?: number, power?: number, trash?: string, selfTrash?: boolean,
  draw?: number,
}

function instruction(s: string): Outcome | undefined {
  if (s === 'end the run') return { ended: true }
  if (s === 'the runner loses [click]') return { clicks: -1 }
  if (/^place 1 power counter on (this ice|snoop|free lunch)$/.test(s)) return { power: 1 }
  if (/^trash (this ice|data mine|lab dog|special offer)$/.test(s)) return { selfTrash: true }
  if (/^(you|the corp) may draw [12] cards?$/.test(s)) return { draw: s.includes('2') ? 2 : 1 }
  let m = /^give the runner (\d+) tags?$/.exec(s)
  if (m) return { tags: +m[1] }
  m = /^do (\d+) (net|core) damage$/.exec(s)
  if (m) return { damage: +m[1], core: m[2] === 'core' ? +m[1] : 0 }
  m = /^(gain|the corp gains|the runner loses|the runner gains|each player gains) (\d+)\[credit\]$/.exec(s)
  if (m) {
    const n = +m[2]
    return m[1] === 'the runner loses' ? { runner: -n } : m[1] === 'the runner gains' ? { runner: n }
      : m[1] === 'each player gains' ? { corp: n, runner: n } : { corp: n }
  }
  m = /^(?:trash|the runner trashes) (?:1|an) (?:installed )?(program|piece of hardware|resource|runner card|of their installed cards|icebreaker|ai program|console)$/.exec(s)
  if (m) return { trash: m[1] === 'piece of hardware' || m[1] === 'console' ? 'desperado' :
    m[1] === 'resource' ? 'daily_casts' : m[1] === 'ai program' ? 'crypsis' : 'corroder' }
}

function parse(text: string) {
  const trace = /^Trace\[(\d+)\]\. If successful, /.exec(text)
  const toll = / unless (?:the Runner|they) (?:pays? (\d+)\[credit\]|spends ((?:\[click\])+))\.$/.exec(text)
  const tagged = text === 'End the run if the Runner is tagged.'
  const result: Outcome = {}
  const clauses = tagged ? 'end the run' : text.slice(trace?.[0].length ?? 0, toll?.index ?? -1)
    .toLowerCase().replace(/, if able/g, '')
  for (const s of clauses.split(/\. | and /)) {
    const clause = instruction(s)
    if (!clause) return
    Object.assign(result, clause)
  }
  return { result, trace: trace && +trace[1], toll, tagged }
}

for (const c of Object.values(cards).filter(c => c.type === 'ice')) {
  const rows = c.text.split('\n').filter(l => l.startsWith('[subroutine]'))
  for (const [i, line] of rows.entries()) {
    const text = line.slice('[subroutine]'.length).trim()
    const rule = parse(text)
    if (!rule) continue
    test(`${c.title} #${i + 1} · ${text}`, () => {
      const { result, trace, toll, tagged } = rule
      for (const applies of trace !== null || toll || tagged ? [true, false] : [true]) {
        const { g, ice, r } = scenario(c.id)
        if (tagged) g.runner.tags = Number(applies)
        const target = result.trash && put(g, result.trash)
        const before = {
          corp: g.corp.credits, runner: g.runner.credits, tags: g.runner.tags, drawn: g.corp.hand.length,
          clicks: g.runner.clicks, power: ice.counters.power ?? 0,
        }
        // Test both sides of the trace threshold. A tie belongs to the Runner.
        const bid = trace !== null ? trace + 1 - Number(applies) : 0
        let step = 0
        play(g.fireSub(ice, r.subs.filter(s => s.native !== false)[i]), d => {
          step++
          if (trace !== null && step <= 2) return d.side === 'corp' ? 1 : bid
          if (toll && step === 1) return d.options.findIndex(o => applies === !!o.subEffect)
          if (result.draw) return Math.max(0, d.options.findIndex(o => /^Draw|^Yes/.test(o.label)))
          return next(d)
        })
        const expect = applies ? result : {}
        assert.equal(r.ended, !!expect.ended)
        assert.equal(g.corp.credits, before.corp + (expect.corp ?? 0) - Number(trace !== null))
        assert.equal(g.runner.credits, before.runner + (expect.runner ?? 0) - bid - (!applies ? Number(toll?.[1] ?? 0) : 0))
        assert.equal(g.runner.clicks, before.clicks + (expect.clicks ?? 0) - (!applies ? (toll?.[2]?.length ?? 0) / '[click]'.length : 0))
        assert.equal(g.runner.tags, before.tags + (expect.tags ?? 0))
        assert.equal(g.runner.hand.length, 5 - (expect.damage ?? 0))
        assert.equal(g.runner.core, expect.core ?? 0)
        if (expect.damage) assert.equal(g.flags.netDamage, expect.core ? 0 : 1)
        assert.equal(g.corp.hand.length, before.drawn + (expect.draw ?? 0))
        if (!expect.selfTrash) assert.equal(ice.counters.power ?? 0, before.power + (expect.power ?? 0))
        assert.equal(ice.zone, expect.selfTrash ? 'discard' : 'installed')
        if (target) assert.equal(target.zone, expect.trash ? 'discard' : 'installed')
      }
    })
  }

  const price = /^(?:Lose ((?:\[click\])+)|(\d+)\[credit\]): Break (?:up to )?(\d+) subroutine/m.exec(c.text)
  if (!price) continue
  test(`${c.title} · Runner breaks chosen subroutines for the printed cost`, () => {
    const { g, ice, r } = scenario(c.id)
    const cost = price[1] ? price[1].length / '[click]'.length : +price[2]
    const payment = price[1] ? 'clicks' : 'credits'
    const offer = () => breakers(g).find(o => o.card === ice.uid && o.breakSelected)
    g.runner[payment] = cost - 1
    assert.equal(offer(), undefined)
    g.runner[payment]++
    const action = offer()
    assert.ok(action)
    const count = +price[3]
    assert.equal(action.breakQuote!.per, count)
    const chosen = r.subs.map((_, i) => i).slice(-count)
    play(action.breakSelected!(chosen))
    assert.equal(g.runner[payment], 0)
    assert.deepEqual(r.subs.map(s => s.broken), r.subs.map((_, i) => chosen.includes(i)))
  })
}
