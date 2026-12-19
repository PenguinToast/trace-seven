import { readFile } from 'node:fs/promises'
import ts from 'typescript'

// Render the real React components in Node, without a build or browser.
// Ordinary TypeScript still uses the same Node loader as the engine tests.
export async function load(url, context, next) {
  if (url.endsWith('.css')) return { format: 'module', source: 'export default {}', shortCircuit: true }
  if (!url.endsWith('.tsx')) return next(url, context)
  const { outputText } = ts.transpileModule(await readFile(new URL(url), 'utf8'), {
    fileName: url, compilerOptions: {
      target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext, jsx: ts.JsxEmit.ReactJSX,
    },
  })
  return { format: 'module', source: outputText, shortCircuit: true }
}
