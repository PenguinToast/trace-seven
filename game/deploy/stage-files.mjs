import { posix as path } from 'node:path'

// Model only the repo's source copies. Generated assets, installed packages
// and mounts outside the game source tree are checked by the image build.
const workdir = '/srv/netrunner/game'
const lines = text => text.replace(/\\\r?\n/g, ' ').split(/\r?\n/)
  .map(s => s.trim()).filter(s => s && !s.startsWith('#'))

// The context allowlist uses **/ for zero or more directories. COPY uses
// only ordinary filename globs or literal directories. Match case on every OS.
function pattern(glob) {
  if (!/^[\w.\-/*?]+$/.test(glob)) throw Error('Unsupported file pattern: ' + glob)
  const re = glob.replace(/\*\*\/|\*\*|\*|\?|\./g, part => ({
    '**/': '(?:.*/)?', '**': '.*', '*': '[^/]*', '?': '[^/]', '.': '\\.',
  })[part])
  return new RegExp('^' + re + '(?:/|$)')
}

export function contextFilter(ignore) {
  const rules = lines(ignore).reverse().map(rule => ({
    include: rule.startsWith('!'), test: pattern(rule.replace(/^!?\/?/, '').replace(/\/$/, '')),
  }))
  return file => rules.find(rule => rule.test.test(file))?.include ?? true
}

function copy(args, stage, stages, context) {
  const dest = args.pop()
  const exclude = []
  let from
  while (args[0]?.startsWith('--')) {
    const flag = args.shift()
    if (flag.startsWith('--from=')) from = flag.slice(7)
    else if (flag.startsWith('--exclude=')) exclude.push(pattern(flag.slice(10)))
    else if (flag !== '--link') throw Error('Unsupported COPY flag: ' + flag)
  }
  if (from && !stages.has(from)) throw Error('Unknown COPY stage: ' + from)
  const source = from ? stages.get(from).files : context
  const root = from ? workdir + '/' : 'game/'
  for (const arg of args) {
    if (!arg.startsWith(root)) {
      if (/^(library|reference)\//.test(arg) || (from && arg.startsWith('/'))) continue
      throw Error('Unsupported COPY source: ' + arg)
    }
    const src = arg.slice(root.length)
    if (src.split('/')[0] === 'node_modules') continue
    const dir = arg.endsWith('/') ? src : path.dirname(src) + '/'
    // Project imports use the same paths in every stage. Fail explicitly
    // if a new copy renames or relocates source instead of guessing.
    const expected = path.resolve(workdir, dir)
    if (path.resolve(workdir, dest) !== expected)
      throw Error('Expected COPY ' + arg + ' into ' + expected + ', got ' + dest)
    const match = pattern(src.replace(/\/$/, '') || '**')
    for (const file of source) {
      if (!match.test(file)) continue
      const relative = dir === './' ? file : file.slice(dir.length)
      if (!exclude.some(rule => rule.test(relative))) stage.files.add(file)
    }
  }
}

export function stageFiles(files, dockerfile, ignore) {
  const includes = contextFilter(ignore)
  const context = new Set(files.filter(file => includes('game/' + file)))
  const stages = new Map()
  let stage
  for (const line of lines(dockerfile)) {
    const [op, ...args] = line.split(/\s+/)
    switch (op.toUpperCase()) {
      case 'FROM': {
        const [base, as, name] = args
        if (as !== 'AS' || !name || stages.has(name)) throw Error('Expected named stage: ' + line)
        const parent = stages.get(base)
        stage = { files: new Set(parent?.files), runs: [], cmd: parent?.cmd }
        stages.set(name, stage)
        break
      }
      case 'COPY': copy(args, stage, stages, context); break
      case 'CMD': stage.cmd = JSON.parse(args.join(' ')); break
      case 'RUN': stage.runs.push({ command: args.join(' '), files: new Set(stage.files) }); break
      case 'WORKDIR':
        if (args[0] !== workdir) throw Error('Unexpected game working directory: ' + line)
        break
      case 'ADD': throw Error('Use COPY for game sources: ' + line)
    }
  }
  return { stages, context }
}
