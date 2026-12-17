/** Select common worlds for the two candidate actions without inspecting the true state. */
import { createHash } from 'node:crypto'

export function drawWorlds(logWeights: readonly number[], count: number, key: string) {
  if (!Number.isSafeInteger(count) || count < 1 || count > logWeights.length || !logWeights.every(Number.isFinite))
    throw Error('Invalid joint proposal weights')
  // Gumbel top-k samples without replacement. Equal scores give a uniform
  // selection of the legal proposals. The same uniforms pair both methods.
  const draws = logWeights.map((weight, i) => {
    const bits = createHash('sha256').update(`refine/${key}/${i}`).digest().readUInt32LE()
    const u = (bits + .5) / 2 ** 32
    return { i, priority: weight - Math.log(-Math.log(u)) }
  })
  return draws.sort((a, b) => b.priority - a.priority).slice(0, count).map(d => d.i)
}
