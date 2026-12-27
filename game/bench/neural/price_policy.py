"""Recover initial action probabilities from two matched price_probe archives.

Rebuild each opening once without answering any prompt. Validate the archived
policy draw and its prefix hash before comparing temperatures with zero memory.
"""
import argparse
import hashlib
import json
from pathlib import Path
import random
import subprocess
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _sample
from collect import require_script
from model import batch_rows, load, schema
from panel import digest
from plans import fund, unpack
from price_probe import BUDGETS
from wire import words

OPENINGS = """
import { setup, play } from './bench/neural/sim.ts'
const { config, count, offsets } = await Bun.stdin.json()
for (const breakerOffset of offsets) {
  const start = setup({ ...config, breakerOffset })
  for (let index = 0; index < count; ++index) {
    const first = play(start, { index, runner: 'net', corp: 'net' }, 1).next()
    if (first.done || first.value.side !== 'runner' || first.value.pilot !== 'net')
      throw Error('Expected a first Runner observation')
    console.log(first.value.row.toString('base64'))
  }
}
"""


def openings(runtime, config, count):
    if (config['version'] != 2 or config['pool'] != 'varied' or config['breakerProbe'] != 'installed'
            or config['temperature'] != .6 or not config['selective'] or not config['binary']):
        raise ValueError('Expected sampled full v2 price_probe output')
    args = dict(config=config, count=count, offsets=list(BUDGETS.values()))
    data = subprocess.check_output([runtime, '-e', OPENINGS], input=json.dumps(args).encode())
    rows = [words(line.decode('ascii')) for line in data.splitlines()]
    if not count or len(rows) != count * len(BUDGETS):
        raise ValueError('Wrong number of openings')
    return {k: rows[i*count:(i+1)*count] for i, k in enumerate(BUDGETS)}


def verify(row, record, i, seed, offset):
    event = record['event']
    data = row.tobytes()
    move = event['sampled']
    h = hashlib.sha256(len(data).to_bytes(4, 'little') + data + move.to_bytes(4, 'little'))
    found = fund(row, f'{seed}/{i}/plans')
    if (h.hexdigest() != event['prefix'] or i != record['index'] or not found
            or any(event[k] != v for k, v in found.items() if k != 'follow')
            or found['credits'] != record['required'] + offset
            or not 0 <= move < row[1] or unpack(row)[2][move, 1] != event['kind']):
        raise ValueError(f'Opening mismatch at deal {i}, offset {offset}')
    return event


def summarize(prob):
    credit, attack = prob.T
    return dict(credit=credit.mean(), attack=attack.mean(), other=1-credit.mean()-attack.mean(),
                expected_credits=credit.sum(), credit_median=np.median(credit),
                credit_p95=np.quantile(credit, .95), credit_above_attack=int((credit > attack).sum()))


@torch.inference_mode()
def measure(model, archive, menus):
    config = archive['config']
    step = config['parallel'] // 3
    seed = config['seed']
    result = {t: {} for t in (.6, 1.)}
    for name, offset in BUDGETS.items():
        rows = menus[name]
        events = [verify(row, record[name], i, seed, offset)
                  for i, (row, record) in enumerate(zip(rows, archive['rows'], strict=True))]
        values = {t: [] for t in result}
        for start in range(0, len(rows), step):
            batch = rows[start:start+step]
            seats = [(start+j, 'runner') for j in range(len(batch))]
            draws = {s: random.Random(json.dumps([archive['policy_seed'], seed, *s])) for s in seats}
            logits = model(*batch_rows(batch, 'cpu', model.spec), hidden=torch.zeros(len(batch), model.width))[0]
            group = events[start:start+step]
            picks = torch.tensor([[e['credit'], e['attack']] for e in group])
            for t in values:
                scores = logits.float() / t
                if t == config['temperature']:
                    sampled = _sample(scores.log_softmax(-1).numpy(), seats, draws)
                    if sampled != [e['sampled'] for e in group]:
                        raise ValueError(f'Policy draw mismatch at {name}, batch {start}')
                # Full legal denominator, including runs on the other servers.
                values[t].append(scores.double().softmax(-1).gather(1, picks).numpy())
        for t in result:
            result[t][name] = summarize(np.concatenate(values[t]))
    return result


def run(args):
    require_script(Path(__file__).with_name('sim.ts'))
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    spec = schema(2, args.runtime)
    result = {}
    for lane, checkpoint in [('scratch', args.scratch), ('imitation', args.imitation)]:
        archive = json.loads((args.reference / (lane + '.json')).read_bytes())
        if archive['sha256'] != digest(checkpoint) or archive['encoder'] != spec['encoder']:
            raise ValueError(f'Changed checkpoint or encoder for {lane}')
        model, ck = load(checkpoint, spec, 'cpu')
        if (ck['metadata']['teacher_free'] != (lane == 'scratch')
                or ck['metadata']['games'] != archive['games']):
            raise ValueError('Wrong policy lineage')
        count = len(archive['rows'])
        if not result:
            config = archive['config']
            menus = openings(args.runtime, config, count)
        if archive['config'] != config or [r['index'] for r in archive['rows']] != list(range(count)):
            raise ValueError('Unmatched price probe archives')
        result[lane] = measure(model.eval(), archive, menus)
    return dict(positions=count, prefixes_checked=count*len(BUDGETS)*len(result), policies=result)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path)
    parser.add_argument('scratch', type=Path)
    parser.add_argument('imitation', type=Path)
    parser.add_argument('--runtime', default='bun')
    print(json.dumps(run(parser.parse_args()), allow_nan=False, indent=2))
