"""Fit a small Runner policy update on logged self-play, with no opponent scripts or search."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from learning import Sequence, credit
from model import batch_rows, load, schema
from workers import WorkerPool


TARGETS = ('hq', 'rd', 'archives', 'remote')
FIELDS = ('intercept', 'attempted', 'reached', 'stopped', 'defended', 'rezzed', 'advanced',
          'known_agenda', 'known_asset', 'clicks', 'credits', 'grip')
WIDTH = len(TARGETS)*len(FIELDS)


def features(state, board, actions):
    """Only the public or already remembered fields in the policy's own server row."""
    idx = actions[:, :, 3].long()
    server = board[torch.arange(len(board), device=board.device)[:, None], (idx-1).clamp_min(0)]
    active = (state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2) & (state[:, 24] == 0)
    basic = active[:, None] & (actions[:, :, 1] == 3) & (idx > 0) & (server[:, :, 1] == 14)
    targets = server[:, :, 10:14].float() * basic[:, :, None]
    server_flags = (server[:, :, [16, 17, 18, 5, 8, 7, 22, 24]] > 0).float()
    resources = state[:, [14, 13, 18]].float().asinh().div(2)[:, None, :].expand(-1, idx.shape[1], -1)
    x = torch.cat([torch.ones_like(targets[:, :, :1]), server_flags, resources], dim=2)
    return (targets[:, :, :, None] * x[:, :, None, :]).flatten(2)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def examples(trajectories, spec):
    decisions = []
    for t in trajectories:
        seq = Sequence([s[0] for s in t], int(t[-1][0][3]), [s[1:4] for s in t])
        credit(seq, .95, .95)
        for (row, logprob, _, _, menu), advantage in zip(t, seq.advantages, strict=True):
            if (row[4] != 1 or not 0 <= row[2] < len(menu)
                    or menu[row[2]] != logprob or len(menu) != row[1]):
                raise ValueError('Unmatched Runner action')
            if row[7] == 2 and len(menu) > 1:
                decisions.append((row, menu, advantage))
    for at in range(0, len(decisions), 256):
        rows, menus, gains = zip(*decisions[at:at+256])
        x = features(*batch_rows(rows, torch.device('cpu'), spec)).numpy()
        for r, m, a, f in zip(rows, menus, gains, x, strict=True):
            if f.any():
                yield f[:len(m)].copy(), m, int(r[2]), float(a)


def collect(args):
    from controls import runtime_identity
    from train import reference_hash
    if not args.deals or args.deals.startswith('confirm'):
        raise ValueError('Expected a self-play seed prefix')
    if args.out.exists():
        raise FileExistsError(args.out)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(args.seed)
    spec = schema(2, args.runtime)
    models = {}
    meta = {}
    for pilot, path in [('net', args.checkpoint), ('past', args.past)]:
        net, saved = load(path, spec, 'cpu')
        models[pilot], meta[pilot] = net, saved['metadata']
    ancestry = meta['net'].get('teacher_free')
    if (type(ancestry) is not bool or meta['past'].get('teacher_free') is not ancestry
            or meta['past']['games'] >= meta['net']['games']):
        raise ValueError('Expected same-ancestry frozen learner and earlier opponent')
    config = dict(pool='varied', seed=args.deals, workers=args.workers, parallel=args.parallel,
                  runtime=args.runtime, binary=True, headless=True, selective=True,
                  maxSteps=3000, version=2, deterministic=True)
    info = dict(config=config, teacher_free=ancestry, games=args.games, seed=args.seed,
                checkpoint=digest(args.checkpoint), past=digest(args.past), schema=spec['encoder'],
                targets=TARGETS, fields=FIELDS, torch=str(torch.__version__),
                reference=reference_hash(), binary=runtime_identity(args.runtime), update_code=digest(Path(__file__)))
    data = []
    wins = 0
    with WorkerPool() as pool:
        for start in range(0, args.games, args.parallel):
            jobs = [dict(index=i, corp='past', runner='net') for i in range(start, min(start+args.parallel, args.games))]
            results, trajectories = play(config, jobs, models, sample=True, record=True, pool=pool, record_menu=True)
            if len(trajectories) != len(jobs) or not all(g.get('winner') for g in results):
                raise ValueError('Incomplete training deal')
            wins += sum(g['winner'] == 'runner' for g in results)
            data.extend(examples(trajectories, spec))
            print('games', start+len(jobs), 'wins', wins, 'decision windows', len(data), flush=True)
    info['wins'] = wins
    x, logp, selected, adv = zip(*data)
    with args.out.open('xb') as f:
        np.savez_compressed(f, x=np.concatenate(x), logp=np.concatenate(logp), sizes=list(map(len, logp)),
                            selected=selected, adv=adv, meta=json.dumps(info))


def direction(x, logp, sizes, selected, advantage, ridge=.001):
    """Natural policy gradient on complete menus, including all non-run probabilities."""
    starts = np.cumsum(sizes) - sizes
    if (x.ndim != 2 or x.shape[0] != sizes.sum() or len(logp) != len(x)
            or (sizes < 2).any() or not len(sizes) or selected.shape != sizes.shape
            or advantage.shape != sizes.shape or (selected < 0).any() or (selected >= sizes).any()
            or not np.isfinite(advantage).all() or not np.isfinite(x).all() or not np.isfinite(logp).all()):
        raise ValueError('Invalid training menus')
    p = np.exp(logp.astype(np.float64))
    mass = np.add.reduceat(p, starts)
    if not np.allclose(mass, 1., atol=1e-6):
        raise ValueError('Invalid logged probabilities')
    p /= np.repeat(mass, sizes)
    mean = np.add.reduceat(p[:, None]*x, starts, axis=0)
    gradient = (x[starts+selected]-mean).T @ advantage / len(sizes)
    fisher = (x.T @ (p[:, None]*x) - mean.T @ mean) / len(sizes)
    weights = np.linalg.solve(fisher + ridge*np.eye(x.shape[1]), gradient)
    return weights, p, starts


def step(x, logp, sizes, selected, adv, limit=.02, cap=.8):
    weights, p, starts = direction(x, logp, sizes, selected, adv)
    raw = x @ weights

    def stats(scale):
        delta = np.clip(raw * scale, -cap, cap)
        logz = np.log(np.add.reduceat(p*np.exp(delta), starts))
        kl = np.mean(logz - np.add.reduceat(p*delta, starts))
        ratio = np.exp(delta[starts+selected] - logz)
        return float(kl), float(np.mean((ratio-1)*adv))

    # Backtrack until the old-policy mean KL and improvement estimate both pass.
    # Never use development opponents or evaluation results to choose this step.
    scale = 64.
    while scale > 1.e-6:
        kl, estimate = stats(scale)
        if kl <= limit and estimate > 0:
            return dict(weights=(weights*scale).tolist(), scale=scale, cap=cap, kl=kl,
                        predicted_gain=estimate, windows=len(sizes), limit=limit)
        scale *= .8
    raise ValueError('No positive step on the sampled self-play data')


def fit(args):
    with np.load(args.data, allow_pickle=False) as d:
        info = json.loads(d['meta'].item())
        study = step(d['x'], d['logp'], d['sizes'], d['selected'], d['adv'])
    with args.out.open('x', encoding='utf8') as f:
        json.dump(dict(**study, training=info, data=digest(args.data)), f, indent=2, allow_nan=False)
    print({k: v for k, v in study.items() if k != 'weights'})


def apply_update(net, path, checkpoint, deals):
    """Development evaluation only. Change Runner action scores, never recurrent state."""
    d = json.loads(path.read_text(encoding='utf8'))
    info = d['training']
    if (not deals or deals.startswith('confirm') or deals == info['config']['seed']
            or info['checkpoint'] != checkpoint or info['schema'] != net.spec['encoder']
            or tuple(info['targets']) != TARGETS or tuple(info['fields']) != FIELDS
            or info['config']['pool'] != 'varied' or len(d['weights']) != WIDTH
            or not all(map(math.isfinite, d['weights'])) or d['cap'] != .8 or not 0 <= d['kl'] <= .02):
        raise ValueError('Incompatible run policy update')
    weights = torch.tensor(d['weights'], dtype=torch.float32, device=net.device)

    def adjust(policy, args, result):
        if policy.training or len(result) != 4:
            raise ValueError('Expected a frozen policy')
        offset = features(*args[:3]) @ weights
        return (result[0] + offset.clamp(-d['cap'], d['cap']), *result[1:])
    return net.register_forward_hook(adjust)


def compare(args):
    """Only compare paired challenger games, never score one as its own Hard control."""
    from curve import difference
    from run_audit import candidate_index, jobs
    from scorecard import Deal, FINAL, TRANSFER

    def read(folder):
        plan = json.loads((folder/'plan.json').read_text(encoding='utf8'))
        offset = plan['checkpoints'].pop('run_update', None)
        if (set(plan['opponents']) != set(FINAL) or plan['config']['pool'] != 'dev'
                or not plan['config']['deterministic'] or plan['games'] <= 1):
            raise ValueError('Expected paired development opponents')
        deals = {}
        controls = []
        revisits = {}
        for opponent in FINAL:
            rows = (folder/(opponent+'.jsonl')).read_text(encoding='utf8').splitlines()
            expected = jobs(opponent, plan['start'], plan['games'])
            for local, (line, job) in enumerate(zip(rows, expected, strict=True)):
                r = json.loads(line)
                index = job['index']
                game = r['outcome']
                if (not all(r[k] == v for k, v in job.items()) or game.get('winner') not in ('runner','corp')
                        or r['local'] != local or game['i'] != candidate_index(opponent, local)
                        or r['deal'] != plan['config']['seed'] + '/' + str(index)):
                    raise ValueError('Missing or incomplete development game')
                info = ((game['corp'], game['runner']), tuple(game['lists']), tuple(game['schedule']))
                d = deals.setdefault(index, Deal(*info))
                if info != (d.identities, d.lists, d.labels):
                    raise ValueError('Mismatched development lineup')
                if job['corp'] == 'net':
                    controls.append((game, r['audit']))
                    continue
                d.winners[opponent, 'net'] = game['winner']
                for run in r['audit']['runs']:
                    if 'afterAccess' in run:
                        key = 'remote' if run['server'].startswith('remote') else run['server']
                        counts = revisits.setdefault(key, [0, 0])
                        counts[0] += 1
                        counts[1] += run['steals']
        return plan, offset, list(deals.values()), controls, revisits

    a, off, base, corp, old = read(args.base)
    b, on, new, check, changed = read(args.updated)
    if (a != b or off or not on or corp != check or
            any(x.lists != y.lists or x.labels != y.labels or x.identities != y.identities
                for x, y in zip(base, new, strict=True))):
        raise ValueError('Conditions or unchanged Corp outcomes differ')
    results = {}
    for name, field in [('transfer', TRANSFER), *((o, (o,)) for o in FINAL)]:
        results[name] = dict(games=len(new)*len(field),
                             wins=[sum(d.winners[o,'net'] == 'runner' for d in group for o in field)
                                   for group in (base, new)],
                             **difference(new, base, 'runner', field))
    print(json.dumps(dict(runner=results, identical_corp=len(corp), revisits=[old, changed]), allow_nan=False))


def arguments():
    p = argparse.ArgumentParser(description=__doc__)
    c = p.add_subparsers(dest='mode', required=True)
    a = c.add_parser('collect')
    a.add_argument('out', type=Path)
    a.add_argument('--checkpoint', type=Path, required=True)
    a.add_argument('--past', type=Path, required=True)
    a.add_argument('--seed', type=int, default=17)
    a.add_argument('--games', type=positive, default=512)
    a.add_argument('--workers', type=positive, default=4)
    a.add_argument('--parallel', type=positive, default=128)
    a.add_argument('--deals', default='run-update-a')
    a.add_argument('--runtime', default='node')
    f = c.add_parser('fit')
    f.add_argument('data', type=Path)
    f.add_argument('out', type=Path)
    e = c.add_parser('compare')
    e.add_argument('base', type=Path)
    e.add_argument('updated', type=Path)
    return p.parse_args()


if __name__ == '__main__':
    args = arguments()
    {'collect': collect, 'fit': fit, 'compare': compare}[args.mode](args)
