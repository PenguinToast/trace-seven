import type { Plugin } from 'esbuild-wasm'
import * as traits from '../ai/traits.ts'

// Bots and hints share traits derived from public card capabilities.
// Ship only the resulting IDs and estimates, never executable rules.
type Trait = number | boolean | Set<string> | { [key: string]: Trait }
function source(value: Trait): string {
  if (typeof value !== 'object') return JSON.stringify(value)
  if (value instanceof Set) return 'new Set(' + JSON.stringify([...value]) + ')'
  return '{' + Object.entries(value).map(([key, ids]) => JSON.stringify(key) + ':' + source(ids)).join(',') + '}'
}

export function hintData(): Plugin {
  return {
    name: 'hint-traits',
    setup(build) {
      build.onLoad({ filter: /[\\/]ai[\\/]traits\.ts$/ }, () => ({
        contents: Object.entries(traits).map(([name, value]) => 'export const ' + name + '=' + source(value)).join('\n'),
      }))
    },
  }
}
