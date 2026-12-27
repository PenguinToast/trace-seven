import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import type { View } from '../../types.ts'

type Frame = Required<import('../../types.ts').Frame>
type Example = View | Frame

// Fixed, synthetic client inputs. Nothing is played back or evaluated here.
// Keep the original input immutable even in tests that damage a copy.
export function examples(suite: string) {
  const path = new URL('examples/boards.json.br', import.meta.url)
  const data: Record<string, Example | Example[]> = JSON.parse(brotliDecompressSync(readFileSync(path)).toString())[suite]
  function get(key: string, index: number) {
    const entry = data[key]
    const board = Array.isArray(entry) ? entry[index] : index === 0 ? entry : undefined
    if (!board) throw Error('Missing example ' + suite + '/' + key + '/' + index)
    return structuredClone(board)
  }
  return {
    view: (key: string, index = 0) => get(key, index) as View,
    frame: (key: string, index = 0) => get(key, index) as Frame,
  }
}
