/** E1341. Referee a sparse ordered batch of auxiliary continuations. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { referee } from './fork_stop.ts'

const [work, ...flags] = process.argv.slice(2)
const compact = flags[0] === '--compact'
if (compact) flags.shift()
assert.ok(!flags.length || (flags.length === 1 && flags[0] === '--report-mismatch'))
const check = referee(JSON.parse(readFileSync(work, 'utf8')), compact, flags.length === 1)
const cuts: Parameters<typeof check>[0][] = JSON.parse(readFileSync(0, 'utf8'))
assert.ok(Array.isArray(cuts) && cuts.length > 0)
const receipts = cuts.map((cut, i) => {
  assert.ok(i === 0 || cut.deal > cuts[i - 1].deal)
  return check(cut)
})
process.stdout.write(JSON.stringify(receipts))
