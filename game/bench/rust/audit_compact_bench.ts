/** E868. Run with Bun 1.4.4 from game/ against private E849 tapes.
 * The argument is a scratch directory under .neural with a copy of the
 * E859 frozen source in source/ and the original tapes named a and b.
 * The second argument optionally limits deals per tape for a pilot.
 * E878 uses .neural/audit-e878 and compares E868 to direct construction.
 * Pass --profile-direct last for a separate, untimed CPU sample. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { join, resolve, sep } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Workload, auditor } from './audit.ts'

const root = realpathSync(process.argv[2])
const direct = root === resolve('.neural/audit-e878')
assert(root.startsWith(resolve('.neural') + sep) && (direct || root === resolve('.neural/audit-e868')))
assert.equal(process.versions.bun, '1.4.4')
const width = Number(process.argv[3] ?? 432)
assert(Number.isSafeInteger(width) && width >= 1 && width <= 432)
const profile = process.argv[4] === '--profile-direct'
assert(!profile || direct)
const rust = join(root, 'source/bench/rust')
function read(path: string, expected: string) {
  const data = readFileSync(path)
  assert.equal(createHash('sha256').update(data).digest('hex'), expected)
  return data.toString()
}
const tensor = read(join(rust, 'tensor.ts'), 'a7b19f152678a0d51db74febcca6f6acb8401daeead59d015982af54c3d7f818')
const replay = read(join(rust, 'audit.ts'), '280743d23a57a4c51a3d674fd94ca7ab5ba6ae1e2f648cb045c0388fc255cd21')
const helper = readFileSync(new URL('./audit_link_rows.ts', import.meta.url), 'utf8').replaceAll('\r\n', '\n')
const anchor = '  const compact = reduce(v, { state: full.state, board: full.board.map(b => b.slice()),'
assert.equal(tensor.split(anchor).length, 2)
const insert = `  if (profile.forced_passes && !profile.structured_runs && !profile.linked_choices && !v.accessing?.id)
    return linkedRows(v, full, paths(v, full.board), ids, input =>
      complete(v, reduce(v, input, previous), true, true, true, history, false, true))
`
const fast = "import { linkedRows } from './audit_link_rows.ts'\n" + tensor.replace(anchor, insert + anchor)
const patch = replay.replace("from './tensor.ts'", "from './tensor_fast.ts'")
assert.notEqual(replay, patch)
function stage(file: string, bytes: string) {
  const path = join(rust, file)
  try { writeFileSync(path, bytes, { flag: 'wx' }) }
  catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error
    assert.equal(readFileSync(path, 'utf8'), bytes)
  }
}
stage('audit_link_rows.ts', helper)
stage('tensor_fast.ts', fast)
stage('audit_fast.ts', patch)
if (direct) {
  // The same pinned vocabulary and projection checks on both sides.
  // Never special-case actor choices, even when a menu has only one move.
  const encoder = read(join(rust, '../neural/encode.ts'),
    '5019234ed27e4d8cc1f440e6848abf646bcd448994d070e671eb32f93d585c7a')
  stage('../neural/audit_vocabulary.ts', encoder + '\nexport { kind, phase }\n')
  const code = readFileSync(new URL('./audit_compact_source.ts', import.meta.url), 'utf8')
  stage('audit_compact_source.ts', code.replaceAll('\r\n', '\n'))
  const declaration = 'export function auditObservation('
  const head = '  const full = encode(v, opponent, {}, previous)\n' + insert
  assert.equal(fast.split(head).length, 2)
  assert.equal(fast.split(declaration).length, 2)
  const fastPath = insert.replace('    return linkedRows', ' {\n    const full = source(v, opponent, previous)\n    return linkedRows')
  stage('tensor_direct.ts', "import { kind, phase } from '../neural/audit_vocabulary.ts'\n" +
    "import { compactSource } from './audit_compact_source.ts'\n" +
    fast.replace(declaration, 'const source = compactSource(ids, phase, kind)\n' + declaration)
      .replace(head, fastPath + '  }\n  const full = encode(v, opponent, {}, previous)\n'))
  stage('audit_direct.ts', replay.replace("from './tensor.ts'", "from './tensor_direct.ts'"))
}
const load = async (name: string): Promise<typeof auditor> =>
  (await import(pathToFileURL(join(rust, name)).href)).auditor
const before = await load(direct ? 'audit_fast.ts' : 'audit.ts')
const after = await load(direct ? 'audit_direct.ts' : 'audit_fast.ts')
assert.notEqual(before, after)
const pins = ['f84c245b58f3f1ac7d91cbfd7238b9f80b1adefb53bb359aeea3dc48ded2540a',
  '52e8c5dfe3892774d89cb5a72e2e14fc27a55db77f5a47850bad3bdadb432021']
for (const [tape, name] of ['a', 'b'].entries()) {
  const path = join(root, name)
  const ready = JSON.parse(read(path + '.ready.json', pins[tape]))
  const get = (suffix: string) => JSON.parse(read(path + suffix, ready.files[suffix]))
  const work: Workload = get('.json'), moves: number[][] = get('.choices.json'), { checked } = get('.audit.json')
  assert(work.games === 432 && moves.length === 432 && checked.length === 432 &&
    work.current_links && work.forced_passes && !work.structured_runs && !work.linked_choices)
  const verify = [before(work), after(work)]
  if (profile) {
    for (let i = 0; i < width; i++) {
      const deal = (i * 19) % 432
      assert.deepEqual(verify[1]({ deal, choices: moves[deal], complete: true }), checked[deal])
    }
    console.log(JSON.stringify({ profile: 'direct', name, width }))
    continue
  }
  const seconds = [0, 0]
  let rows = 0, steps = 0, faster = 0
  const pairs = []
  // Coprime stride. Reverse the lead on each deal and on tape B. The
  // eight warmups use the last deals in this ordering and are not timed.
  for (let i = -8; i < width; i++) {
    const deal = ((i + 432) * 19) % 432
    const request = { deal, choices: moves[deal], complete: true }
    const dt = [0, 0]
    for (const arm of ((i+tape)%2 ? [1, 0] : [0, 1])) {
      const start = performance.now()
      const actual = verify[arm](request)
      dt[arm] = (performance.now()-start)/1000
      assert.deepEqual(actual, checked[deal])
      assert(actual.deal === deal && actual.winner && actual.steps === actual.passes + moves[deal].length)
    }
    if (i < 0) continue
    rows += request.choices.length
    steps += checked[deal].steps
    seconds[0] += dt[0]
    seconds[1] += dt[1]
    faster += Number(dt[1] < dt[0])
    pairs.push(dt)
  }
  console.log(JSON.stringify({ name, marker: pins[tape], width, rows, steps, faster, seconds, pairs }))
}
