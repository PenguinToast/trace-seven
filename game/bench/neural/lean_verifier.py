"""E1041. A 2x2 test of redundant face clearing and per-face diagnostics.

Run on Linux from the private operator game directory with CUDA hidden.
Use the E1028 compact reference in every arm. Replace only the private
tensor module in temporary trees. Every accepted tape, including repaired
games, must retain the independently verified verdict for every step.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from contextlib import ExitStack
import json
from multiprocessing import get_context
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_compact import accepted, bench, candidate, prior, ref, relay
from verified_referee import digest, read, replace, require

TENSOR = 'bench/rust/tensor.ts'
BASE = '1c51f96a45b87c212efbff84c55abd74d6151c04f3084990413c6758329767d8'
SOURCE = '7732df7130e7f39e83f1883452ed237a257d8aa6797ee0d661ee2f4eed9be70c'
LINKS = '06e8e90eb017ed67d88000824e5365a80b4806dd5ff8734b59138a2648359d1e'
ARMS = ('control', 'clear', 'slots', 'both')
# A balanced Latin square. Each treatment follows every other one once.
ORDERS = ((0, 1, 3, 2), (1, 2, 0, 3), (2, 3, 1, 0), (3, 0, 2, 1))


def reduced(raw):
    """Only compactSource can supply the already cleared board.

    Keep a fresh array for enrich(). All action reduction, ranking and
    previous-action addressing are still the reference implementation.
    """
    start = raw.index(b'  state.fill(0, 28, 38)', raw.index(b'function reduce('))
    stop = raw.index(b'  actions.forEach((row, i) => {', start)
    before = raw[start:stop]
    clear = replace(before, b'  let access = 0\n', b'')
    clear = replace(clear, b'  const faces = board.filter(row => row[1] <= 17)\n', b'')
    raw = replace(raw, before, b"""  let access = 0
  const faces = ready ? board.slice() : board.filter(row => row[1] <= 17)
  if (!ready) {
""" + b''.join(b'  '+line for line in clear.splitlines(keepends=True)) + b'  }\n')
    return replace(replace(raw, b'  destinations?: number[]) {\n  // Exclude prompt',
                           b'  destinations?: number[], ready = false) {\n  // Exclude prompt'),
                   b'complete(v, reduce(v, input, previous), true,',
                   b'complete(v, reduce(v, input, previous, undefined, true), true,')


# Traverse visible handles independently of compactSource. Preserve the
# original resolver and all of linkedRows. A missing UID, a second printed
# copy and a duplicate instance have different meanings here.
SLOTS = b"""
function auditPaths(v: View, board: number[][]) {
  if (v.focus !== undefined || v.accessing?.id) throw Error('Unexpected compact focus')
  const cards = new Map<string, Address>(), servers = new Map<string, Address>()
  let cursor = board.findIndex(b => b[1] === 3)
  function address(zone: number): Address {
    if (board[cursor]?.[1] !== zone) throw Error('Unexpected projected path at ' + cursor)
    return { slot: ++cursor, zone, path: '', duplicate: false }
  }
  function visit(f: Face, zone: number) {
    const ref = address(zone)
    if ((zone === 5 || zone === 6) && !f.id) return
    if (cards.has(f.uid)) throw Error('Duplicate projected handle at ' + cursor)
    cards.set(f.uid, ref)
    if (f.hosted) for (const child of f.hosted) visit(child, 17)
  }
  for (const side of ['corp', 'runner'] as const) {
    const i = Number(side === 'runner'), player = v[side]
    visit(player.identity, 3 + i)
    for (const f of player.hand) visit(f, 5 + i)
    for (const f of player.discard) visit(f, 7 + i)
    for (const f of player.scored) visit(f, 9 + i)
    for (const f of player.other) visit(f, 11 + i)
  }
  for (const f of v.rig) visit(f, 13)
  for (const s of v.servers) {
    servers.set(s.id, address(14))
    for (const f of s.ice) visit(f, 15)
    for (const f of s.root) visit(f, 16)
  }
  const prefix = cursor
  for (let i = cursor; i < board.length; i++)
    if (board[i][1] <= 18) throw Error('Unsupported nested focus layout')
"""


def slots(raw):
    start = raw.index(b'function paths(')
    resolver = raw.index(b'  const card = (uid?: string)', start)
    stop = raw.index(b'\n}', resolver)+2
    variant = SLOTS + raw[resolver:stop]+b'\n\n'
    return replace(raw[:start]+variant+raw[start:], b'linkedRows(v, full, paths(v, full.board), ids,',
                   b'linkedRows(v, full, auditPaths(v, full.board), ids,')


def transform(raw, arm):
    require(digest(raw) == BASE and arm in ARMS, 'Wrong guarded compact source or candidate')
    if arm in ('clear', 'both'):
        raw = reduced(raw)
    if arm in ('slots', 'both'):
        raw = slots(raw)
    return raw


def build(folder):
    files = prior.stage(folder, relay.unpack(Path('.neural/cloud-relay-e859').absolute(), folder))
    oracle = candidate(folder, files)
    compact = folder/'compact'
    require(oracle == compact/ref.AUDIT, 'Unexpected compact worker')
    read(compact/'bench/rust/audit_link_rows.ts', LINKS)
    read(compact/'bench/rust/audit_compact_source.ts', SOURCE)
    base = {p.relative_to(compact).as_posix(): read(p) for p in compact.rglob('*') if p.is_file()}
    commands = [oracle]
    pins = {'control': BASE}
    for label in ARMS[1:]:
        target = folder/label
        raw = transform(base[TENSOR], label)
        pins[label] = digest(raw)
        for key, data in (base | {TENSOR: raw}).items():
            path = target/key
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open('xb') as f:
                f.write(data)
            read(path, digest(data))
        commands.append(target/ref.AUDIT)
    require(len(set(pins.values())) == len(ARMS), 'Duplicated arm')
    print(json.dumps(dict(tensors=pins)), flush=True)
    return commands


def run(attempt, indices, workers):
    require(sys.platform == 'linux' and 1 <= workers <= 8, 'Expected Linux CPU replay')
    runtime = Path.cwd()/'.neural/cloud-a/bun'
    read(runtime, relay.RUNTIME)
    require(subprocess.check_output([runtime, '--version']).strip() == b'1.4.4', 'Changed Bun')
    with ProcessPoolExecutor(1, mp_context=get_context('spawn')) as pool:
        batches = pool.submit(accepted, attempt, indices).result()
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).absolute()/'overlay'
        folder.mkdir()
        commands = build(folder)
        sys.path.insert(0, str((folder/ref.NATIVE).parent))
        import native_audit as client
        require(Path(client.__file__) == folder/ref.NATIVE and Path(sys.modules['collect'].__file__) ==
                (folder/ref.NATIVE).with_name('collect.py'), 'Changed E991 client')
        ids = [[] for _ in ARMS]
        with ExitStack() as stack:
            pools = [stack.enter_context(client.AuditWorkers()) for _ in ARMS]
            for i, batch in enumerate([batches[-1], *batches]):
                times = {}
                for k in ORDERS[(i-1) % 4]:
                    times[ARMS[k]] = bench.run_pair(client, pools[k], folder, commands[k], runtime,
                                                    workers, batch, i+1, ids[k])
                    print(json.dumps(dict(generation=i+1, arm=ARMS[k], seconds=times[ARMS[k]]['wall'])), flush=True)
                print(json.dumps(dict(warmup=not i, proof=batch[0], times=times)), flush=True)
        read(runtime, relay.RUNTIME)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('rounds', type=int, nargs='+')
    cli.add_argument('--workers', type=int, default=5)
    args = cli.parse_args()
    run(args.attempt.absolute(), args.rounds, args.workers)
