import weights from '../../data/expert.json' with { type: 'json' }
import type { View, Server } from '../../types.ts'
import { features, readiness, behavior, location, type History } from './features.ts'

export type Net = { hidden: number[][]; out: number[]; bias: number }
function estimate(net: Net, x: number[]) {
  if (weights.version !== 1 || net.hidden[0].length !== x.length + 1) throw Error('Incompatible search features')
  let logit = net.bias
  for (let i = 0; i < net.hidden.length; i++) {
    const row = net.hidden[i]
    let h = row[x.length]
    for (let j = 0; j < x.length; j++) h += row[j] * x[j]
    logit += Math.max(0, h) * net.out[i]
  }
  return 1 / (1 + Math.exp(-logit))
}

export const winProbability = (v: View, runnerModel?: Net) =>
  runnerModel && v.side === 'runner' ? estimate(runnerModel, [...features(v), ...readiness(v)]) : estimate(weights[v.side], features(v))
export const remoteProbability = (v: View, s: Server, prev?: History) => estimate(weights.remote, location(v, s, prev))
export const hqProbability = (v: View, prev?: History) => estimate(weights.hq, behavior(v, prev))
