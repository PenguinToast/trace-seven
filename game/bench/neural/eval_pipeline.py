"""Time late selection with the TS verifier's compact-9 packing on a fixed development tape.

Both paths use E313 fastContinues, one Bun worker and identical policy batches.
Run from game/ with Python -B bench/neural/eval_pipeline.py in a process
limited to two logical CPUs. Bun hooks are local to the benchmark process.
Timings include IPC and row hashing and exclude inference and worker startup.
"""
import json
import os
from pathlib import Path
import sys


def command(bun):
    # The verifier already restores compact-8 history pointers separately.
    # Defer precisely that choice until the acting policy has responded.
    patches = {
        'tensor.ts': [
            ('    const selected = (row.historyActions ?? row.actions)[choice]',
             '    return { packed, select(choice: number) {\n    const selected = (row.historyActions ?? row.actions)[choice]'),
            ('    return { packed, selected }', '    return selected } }'),
        ],
        'sim.ts': [
            ('if (import.meta.main) await main()', 'await main()'),
            ('const runnerMode = job.runner', 'let compactPack\n  const runnerMode = job.runner'),
            ("import { COMPACT_PROFILE,", "import { auditPacker, COMPACT_PROFILE,"),
            ("      const x = evidence ? observeDecision(v, 'hard', memory[side], list) : undefined",
             """      if (pilot === 'net') {
        if (!fastContinues || !mode.currentLinks || mode.structuredRuns || mode.linkedChoices ||
            !history || selective || supervise || count || refinement || audit || events || exercise || registrationPrefix)
          throw Error('Expected compact 9 development evaluation')
        compactPack ??= auditPacker(list, { live_ice:true, subroutines:true, captions:true,
          run_history:true, access_links:true, current_links:true, forced_passes:true }, history)
        const { packed, select } = compactPack(v, previous[side])
        const move = yield { side, pilot, row: Buffer.from(packed.buffer) }
        if (!Number.isInteger(move) || !v.actions[move]) throw Error('Illegal replay action')
        previous[side] = select(move)
        game.apply(side, v.actions[move].key, v.actions[move].plan)
        history.afterStep(game)
        steps++
        continue
      }
      const x = evidence ? observeDecision(v, 'hard', memory[side], list) : undefined"""),
        ],
    }
    source = 'const patches = '+json.dumps(patches)+""";
    Bun.plugin({name:'eval-pipeline', setup(b) {
      b.onLoad({filter:/(sim|tensor)[.]ts$/}, async ({path}) => {
        let contents = await Bun.file(path).text()
        for (const [old, replacement] of patches[Bun.pathToFileURL(path).pathname.split('/').pop()]) {
          if (contents.split(old).length !== 2) throw Error('Changed benchmark source '+path)
          contents = contents.replace(old, replacement)
        }
        return {contents, loader:'ts'}
      })
    }})
    await import('./bench/neural/sim.ts')
    """
    return [bun, '--no-env-file', '--no-install', '-e', source]


def main():
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from hashlib import sha256
    import torch
    from arena import play
    from model import load, schema
    from panel_continue_bench import Tape
    from workers import WorkerPool
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(17)
    bun = '.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe'
    spec = schema(2, bun)
    net = Path('.neural/parents-e769/a.pt')
    past = Path('.neural/choice-e570/past.pt')
    models = dict(net=load(net, dict(spec, profile='manual-compact-9-pass'), 'cpu')[0],
                  past=load(past, spec, 'cpu')[0])
    config = dict(pool='dev', seed='pipeline-fixed-dev', maxSteps=6000, workers=1, parallel=12,
                  manual=True, version=2, binary=True, headless=True, temperature=.6, runtime=bun,
                  fastContinues=True)
    print(json.dumps({p.name: sha256(p.read_bytes()).hexdigest() for p in (net, past)}), flush=True)
    with WorkerPool() as original, WorkerPool() as cached:
        for rival in ('hard', 'guarded', 'medium', 'past'):
            jobs = [dict(index=i, corp=c, runner=r) for i in range(2)
                    for c, r in (('net', rival), (rival, 'net'))]
            tape = Tape()
            tape.results, _ = play(config, jobs, models, sample=True, pool=original, simulator=tape.simulate())
            if not all(r.get('winner') for r in tape.results):
                raise ValueError('Incomplete development game')
            base, settings, _ = tape.spec
            candidate = command(bun)

            def timed(mode):
                tape.spec = (candidate if mode else base), settings, jobs
                return tape.replay(cached if mode else original, True)

            timed(1)
            timed(0)
            seconds = [[], []]
            for i in range(4):
                for mode in ((0, 1) if i % 2 == 0 else (1, 0)):
                    seconds[mode].append(round(timed(mode), 5))
            print(json.dumps(dict(rival=rival, steps=sum(r['steps'] for r in tape.results),
                                  rows=tape.rows, inputs=tape.digest.hexdigest(),
                                  actions=sha256(json.dumps(tape.answers).encode()).hexdigest(),
                                  original_s=seconds[0], cached_s=seconds[1])), flush=True)


if __name__ == '__main__':
    main()
