import { writeFileSync } from 'node:fs'
import { agendas } from '../engine/cards/historical/agendas.ts'
import { corp } from '../engine/cards/historical/corp.ts'
import { runner } from '../engine/cards/historical/runner.ts'
import { ice, breakers } from '../engine/cards/historical/ice.ts'

const ids = [corp, runner, ice, breakers, agendas].flatMap(group => Object.keys(group)).sort()
writeFileSync(new URL('historicalRules.json', import.meta.url), JSON.stringify(ids, null, 2) + '\n')
