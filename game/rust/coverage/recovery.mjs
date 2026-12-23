// The server recovery suite registers named histories and batches from the
// reviewed public manifest. Read only that manifest. Neither game state nor
// positions.br are needed for inventory.
import { digest } from './source.mjs'

export const recovery = 'tests/server/frozenPositions.test.ts'

export function registrations(code, sites, cases, coverage) {
  const byLine = new Map(sites.map(site => [site.ts, site]))
  // Expand only the guarded assertions that actually execute. Their
  // source and each registered name and level participate in review.
  const evidence = byLine.get(recovery + ':27')
  const loops = new Map([
    [39, ['decisions', id => id.startsWith('@ice/trash-runner-card/')]],
    [44, ['abilities', () => true]],
    [45, ['mechanics', id => id !== 'extraction']],
  ])
  evidence.digest = digest(evidence.digest + JSON.stringify(coverage))
  for (const scenario of evidence.scenarios) {
    scenario.assertions = scenario.assertions.flatMap(a => {
      if (!a.unresolved) return [a]
      const [family, keep] = loops.get(Number(a.unresolved.split(':')[1])) ?? []
      if (!family) throw Error('Review the restored evidence loop ' + a.unresolved)
      return Object.entries(coverage[family]).flatMap(([id, level], index) =>
        keep(id) ? [{at:a.at, params:{id, level}, path:[...a.path, [a.unresolved, index]]}] : [])
    })
  }
  const generation = code.slice(code.indexOf('function verify('), code.indexOf("test('replay choices"))
  const batches = byLine.get(recovery + ':55')
  const histories = byLine.get(recovery + ':91')
  const chunks = byLine.get(recovery + ':105')
  if (!batches || !histories || !chunks || batches.assertions[0] !== recovery + ':58:5' ||
      !code.split('\n')[79].trim().startsWith('assert.deepEqual(observe(samples[index], ids)'))
    throw Error('Review the frozen recovery manifest reader against ' + recovery)
  function expand(site, entries, assertion) {
    site.digest = digest(site.digest + generation + JSON.stringify(cases))
    site.scenarios = entries.map(([title, indices]) => ({
      title, assertions: indices.map(index => ({ at: recovery + ':' + assertion + ':5', params: { index }, path: [] })),
    }))
  }
  const owners = [], lines = [], grouped = []
  const groups = new Map([
    ['cold match forks through the next action or victory', []],
    ['isolated decisions', []],
    ['synchronous settlement probes', []],
  ])
  const [cold, isolated, settlements] = groups.values()
  for (const [index, { expected }] of cases.entries()) {
    if (expected.line) lines.push(['full frozen opening and delta history for ' + expected.line, [index]])
    else if (expected.covered) cold.push(index)
    else if ('settled' in expected) settlements.push(index)
    else isolated.push(index)
  }
  function batch(dest, title, indices, n) {
    for (let i = 0; i < indices.length; i += n) {
      const batch = indices.slice(i, i + n)
      dest.push([title + ' ' + (i + 1) + '–' + (i + batch.length), batch])
    }
  }
  batch(owners, 'reject impossible, duplicated or missing owners in frozen samples', [...cases.keys()], 24)
  for (const [title, indices] of groups) batch(grouped, title, indices, 12)
  expand(batches, owners, 58)
  expand(histories, lines, 80)
  expand(chunks, grouped, 80)

  // The replay fixture cannot be observed by the DB-free collector. The
  // remove-virus preview and the two hidden-card branches are exclusive.
  const choices = byLine.get(recovery + ':109')
  const source = code.split('\n')
  if (!choices || source[125].trim() !== "if (option === 'remove-virus') {" ||
      source[129].trim() !== '} else {' || source[137].trim() !== '}' ||
      choices.assertions.map(a => a.split(':')[1]).join() !== '123,124,125,129,131,133,136,137')
    throw Error('Review the frozen replay branches against ' + recovery)
  for (const scenario of choices.scenarios) {
    scenario.assertions = scenario.assertions.filter(({ at, params }) => {
      const line = Number(at.split(':')[1])
      return line < 126 || (params.option === 'remove-virus') === (line === 129)
    })
  }
}
