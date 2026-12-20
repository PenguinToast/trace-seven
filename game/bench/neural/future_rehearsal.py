"""Exercise E899 checkpoint recovery with the rendered E859 worker on CPU.

From the operator game/ directory, use the training Python with -IB.
The two synthetic games and audit stand-in never launch a simulator. The
actual queue loader, credit, compact stream DLL, two PPO passes, checkpoint
writer and marker-based restart run inside a disposable temporary folder.
This checks learning and persistence only, not rules or verifier parity.
"""
from contextlib import chdir, nullcontext, redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import monotonic
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
import torch

import arena
import future_overlay
import future_smoke
from future_objective import require
import model
import native_audit
import queue_catalogue
import queue_native as queue
from test_encoder_pack import fixture


class Interrupted(Exception):
    """Stop immediately after the first committed update."""


def exercise(root, mode, net, histories):
    script, parent = root/'native.py', root/'scratch.pt'
    script.write_bytes(future_overlay.render(script.name, (future_smoke.SOURCE/script.name).read_bytes()))
    # Start with existing AdamW history. The forecast's age starts at zero.
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False)
    for name, param in net.named_parameters():
        if not name.startswith('belief.'):
            param.grad = torch.full_like(param, .001)
    opt.step()
    model.save(parent, net, opt, 32, teacher_free=True, source='fixture')
    warm = dict(parent=dict(adam_steps=1, checkpoint=queue.digest(parent)), shared=True, rate=3e-6)
    schedule = root/'workload.json'
    rounds = [dict(seed=f'fixture/{i}', games=2, parallel=2, pairs=[[0, 1], [2, 3]]) for i in range(2)]
    schedule.write_text(json.dumps(dict(rounds=rounds)), encoding='utf8')
    (root/'experiment.json').write_text('{}', encoding='utf8')

    def play(config, jobs, networks, *, simulator, **kw):
        results, trajectories = [], []
        for i in range(2):
            results.append(dict(i=i, winner=('corp', 'runner')[i]))
            for side, seq in enumerate(histories):
                rows = [(row.copy(), *entry) for row, entry in zip(seq.rows, seq.behavior, strict=True)]
                rows[-1][0][3] = 1 if side == i else -1
                trajectories.append(rows)
        simulator.trace = [[0], [0]]
        return results, trajectories

    def audit(*args, **kw):
        return nullcontext(SimpleNamespace(finish=lambda results, *_args, **_kw: results))

    def restore(model, optimizer, state, args, record):
        # As in warm_rate.restore, the queue takes over the policy optimizer
        # on the first resumed epoch. A new job loads its signed parent.
        if state['metadata'].get('warm_rate') != record:
            optimizer.load_state_dict(state['optimizer'])

    adapter = SimpleNamespace(admit=lambda *a: warm, restore=restore,
                              ppo_args=lambda args, _: args, forecast_mode=lambda _: mode)

    def worker(lane):
        argv = [str(schedule), str(root/lane), '--checkpoint', str(parent),
                '--device', 'cpu', '--iterations', '2', '--epochs', '2', '--batch', '1024',
                '--resident', '--forced-passes', '--current-links', '--catalogue-padding',
                '--ppo-no-prefill', '--stream-audit', '--audit-workers', '2',
                '--entropy', '.003', '--kl-penalty', '.2', '--lr', '3e-6']
        learned, graph = future_smoke.modules(True)
        with (patch.dict(sys.modules, learning=learned, encoder_graph=graph, warm_rate=adapter),
              patch.object(arena, 'play', play), patch.object(model, 'schema', lambda *_: net.spec),
              patch.object(native_audit, 'StreamAudit', audit), redirect_stdout(StringIO()),
              patch.object(sys, 'path', sys.path.copy())):
            queue_catalogue.worker(script, argv, monotonic())

    publish = queue.receipt

    def interrupt(path, marker):
        publish(path, marker)
        require(path.name == '0000.ready.json', 'Wrong interruption point')
        raise Interrupted

    worker('full')
    with patch.object(queue, 'receipt', interrupt):
        try:
            worker('resumed')
        except Interrupted:
            pass
        else:
            raise ValueError('Missing interruption')
    # Reject a prefix produced by the opposite mode before taking another step.
    other = 'probe' if mode == 'shared' else 'shared'
    with patch.object(adapter, 'forecast_mode', lambda _: other):
        try:
            worker('resumed')
        except ValueError as error:
            require(str(error) == 'Wrong forecast checkpoint', 'Unexpected mode mismatch')
        else:
            raise ValueError('Accepted a changed forecast mode')
    worker('resumed')

    for i in range(2):
        a, b = [queue.read(root/lane/f'{i:04d}.ready.json') for lane in ('full', 'resumed')]
        require(a['files']['.pt'] == b['files']['.pt']
                and [x['ppo'] for x in a['log'] if 'ppo' in x] == [x['ppo'] for x in b['log'] if 'ppo' in x]
                and a['log'][-1]['future_labels'] == b['log'][-1]['future_labels']
                and a['shuffle'] == b['shuffle'] and a['cpu'] == b['cpu'], 'Changed resumed update')
        state = torch.load(root/'resumed'/f'{i:04d}.pt', map_location='cpu', weights_only=True)
        head = state['metadata']['forecast']
        require(head['mode'] == mode and head['next'] == i+1 and head['steps'] == 2*(i+1)
                and all(s['step'].item() == head['steps'] for s in head['opt']['state'].values())
                and all(s['step'].item() == head['steps']+1 for s in state['optimizer']['state'].values())
                and head['model']['weight'].abs().max().item() > 0
                and a['log'][-2]['ppo']['forecast']['eligible'] > 0, 'Missing forecast or AdamW steps')
    return dict(mode=mode, updates=2, steps=head['steps'], checkpoint=a['files']['.pt'])


def main():
    torch.set_num_threads(1)
    library = Path('.neural/compact-e807/compact_stream.dll').resolve(strict=True)
    # The initial source path is serialized. Use a stable relative path.
    with (patch.dict(os.environ, TRACE7_COMPACT_STREAM_LIBRARY=str(library)),
          patch.object(future_smoke, 'SOURCE', future_smoke.SOURCE.resolve(strict=True))):
        for mode in ('probe', 'shared'):
            with TemporaryDirectory() as folder, chdir(folder):
                net, histories, _ = fixture()
                print(json.dumps(exercise(Path('.'), mode, net, histories)), flush=True)


if __name__ == '__main__':
    main()
