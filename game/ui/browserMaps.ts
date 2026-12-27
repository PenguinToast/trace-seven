import { createHash } from 'node:crypto'
import { SourceMap } from 'node:module'
import { basename } from 'node:path'
import type { OutputFile } from 'esbuild-wasm'

// Only maintenance/symbolicate.mjs requests these maps. Keep them in memory
// and decode only the final scripts and intermediate chunks in the stack.
function lookup(file: OutputFile) {
  let map: SourceMap | undefined
  return (line: number, column: number) => {
    map ??= new SourceMap(JSON.parse(file.text))
    const pos = map.findEntry(line, column)
    if (!('originalSource' in pos) || !pos.originalSource || pos.generatedLine !== line)
      throw Error('No source mapping at this position')
    return pos
  }
}

type Edit = { line: number; column: number; before: number; after: number }

export class BrowserMaps {
  private first = new Map<string, ReturnType<typeof lookup>>()
  private edits = new Map<string, Edit[]>()
  private scripts = new Map<string, { code: string; locate: ReturnType<typeof lookup>; direct: boolean }>()

  chunks(files: OutputFile[]) {
    for (const file of files) if (file.path.endsWith('.js.map'))
      this.first.set(basename(file.path, '.map'), lookup(file))
  }

  // Each replaceAll operates on the previous rewrite's output. Record
  // positions in the new text, in UTF-16 units, so we can undo it in reverse.
  rewrite(name: string, code: string, before: string, after: string) {
    const edits = this.edits.get(name) ?? []
    for (const [line, text] of code.split('\n').entries()) {
      let column = 0
      for (const part of text.split(before).slice(0, -1)) {
        column += part.length
        edits.push({ line, column, before: before.length, after: after.length })
        column += after.length
      }
    }
    this.edits.set(name, edits)
  }

  linked(files: OutputFile[], direct = false) {
    const code = files.find(f => f.path.endsWith('.js'))!.text
    const hash = createHash('sha256').update(code).digest('hex')
    this.scripts.set(hash, { code, locate: lookup(files.find(f => f.path.endsWith('.js.map'))!), direct })
    return code
  }

  // Browser frames are one-based. SourceMap.findEntry takes zero-based
  // offsets and returns the start of the mapped token.
  resolve(prefix: string, line: number, column: number) {
    const matches = [...this.scripts.keys()].filter(hash => hash.startsWith(prefix))
    if (!/^[a-f0-9]{12,64}$/.test(prefix) || matches.length !== 1)
      throw Error('Expected one matching script. Check the release and module hash.')
    const { code, locate, direct } = this.scripts.get(matches[0])!
    const row = code.split('\n')[line - 1]
    if (!row || !Number.isInteger(column) || column < 1 || column > row.length)
      throw Error('Frame outside the generated script')
    const pos = locate(line - 1, column - 1)
    if (direct) return `${pos.originalSource}:${pos.originalLine + 1}:${pos.originalColumn + 1}`
    const chunk = pos.originalSource.replace(/^chunks:/, '')
    if (chunk === 'loader.ts') return `ui/loadModule.ts:${pos.originalLine + 1}:${pos.originalColumn + 1}`
    const original = this.first.get(chunk)
    if (!original) throw Error('Missing chunk map for ' + chunk)
    line = pos.originalLine
    column = pos.originalColumn
    const edits = this.edits.get(chunk)
    if (edits) {
      line-- // linkModules prepends one loader import before this chunk.
      for (const edit of edits.toReversed()) {
        if (line !== edit.line || column < edit.column) continue
        column = column < edit.column + edit.after ? edit.column : column + edit.before - edit.after
      }
    }
    const source = original(line, column)
    return `${source.originalSource.replace(/^\.\.\//, '')}:${source.originalLine + 1}:${source.originalColumn + 1}`
  }
}
