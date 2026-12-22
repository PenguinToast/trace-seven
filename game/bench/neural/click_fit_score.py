"""E1252. Summarize matched offline click interactions on unseen registrations.

Use click_fit_score.py FOLDER SHA0 SHA1 SHA2 SHA3 on the four completed fits.
Effects are local importance estimates per choice, never measured game wins.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from click_fit import ARMS, GAMES, PIN, STEPS, WIDTH, source


def metrics(table):
    """Each row is one seat in one game. Equal game weight within seat."""
    x = np.asarray(table,dtype=np.float64)
    require(x.ndim == 2 and x.shape[1] == 6 and np.isfinite(x).all() and
            np.all(x[:,0] > 0) and (x[:,0] == x[:,0].astype(int)).all(), 'Invalid game totals')
    gae, terminal, kl, a, b = (x[:,1:]/x[:,:1]).T
    require((kl >= -1e-12).all(), 'Negative menu divergence')
    return np.column_stack((gae+a, terminal+b, gae, terminal))*1e6, x[:,3].sum()/x[:,0].sum()


def check(doc, slot):
    require(doc['slot'] == slot and doc['seed'] == 125200+slot and doc['source'] == PIN
            and doc['parent'] == source.PARENTS[slot] and doc['held'] == list(range(0,GAMES,3))
            and len(set(doc['fit'])) == len(doc['fit']) >= 60
            and set(doc['fit']) <= set(range(GAMES))-set(doc['held'])
            and doc['settings'] == dict(steps=STEPS,length=16,batch=WIDTH,entropy=.003,kl=.2,
                                        rate=3e-6 if slot in source.GROUPS['lower'] else 6e-6),
            'Invalid split or optimizer')
    prior = np.array(doc['results']['ordinary']['raw'])[:,0]
    require(len(prior) == 72 and 0 < doc['coverage']['in_block'] <= doc['coverage']['total'],
            'Wrong game or click coverage')
    changes, diagnostics = {}, {}
    for arm in ARMS:
        steps = doc['diagnostics'][arm]
        require(len(steps) == STEPS and all(0 < r['norm'] < np.inf for r in steps), 'Incomplete AdamW')
        item = doc['results'][arm]
        kl = {}
        for mode in ('raw','matched'):
            require(np.array_equal(np.array(item[mode])[:,0],prior), 'Changed held seats')
            table,kl[mode] = metrics(item[mode])
            changes[arm,mode] = table.reshape(-1,2,4)
        if arm == 'ordinary':
            require(kl['matched'] == kl['raw'] > 0 and item['raw'] == item['matched'], 'Changed baseline')
            target = kl['raw']
        require(abs(kl['matched']/target-1) < .001, 'KL match failed')
        x = diagnostics[arm] = dict(kl=kl,scale=item['scale'],relative=doc['relative'][arm])
        if arm != 'ordinary':
            norms = [s['correction_norm']/s['original_norm'] for s in steps]
            require(np.isfinite(norms).all() and norms[0] < 1e-4 and max(norms) > 0, 'Gradient check failed')
            x.update(pairs=sum(s['pairs'] for s in steps),first=norms[0],mean=float(np.mean(norms)))
    require(diagnostics['paired']['pairs'] == diagnostics['shuffle']['pairs'], 'Unequal pair counts')
    return changes, diagnostics


def report(folder,pins):
    records, fits, diagnostics = [], [], []
    for slot,pin in zip(range(4),pins,strict=True):
        raw = regular(folder/f'click-fit-e1252-{slot}.json').read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Changed fit')
        doc = json.loads(raw)
        x,d = check(doc,slot)
        fits.append(x)
        diagnostics.append(d)
        records.append(doc)
    require(all(doc['fit'] == records[0]['fit'] and doc['code'] == records[0]['code'] for doc in records),
            'Mixed schedules or source versions')
    draws = np.random.default_rng(1252).multinomial(36,np.full(36,1/36),10000)
    effects = {}
    for mode in ('matched','raw'):
        for other in ('ordinary','shuffle'):
            data = np.stack([x['paired',mode]-x[other,mode] for x in fits])
            table = effects[mode+'-'+other] = {}
            for i,seat in enumerate(('corp','runner')):
                group = table[seat] = {}
                for j,label in enumerate(('combined_gae','combined_terminal','gae','terminal')):
                    by_run = data[:,:,i,j]
                    x = by_run.mean(0)
                    group[label] = dict(mean=float(x.mean()), per_fit=by_run.mean(1).tolist(),
                                        interval=np.quantile(draws@x/len(x),[.025,.975]).tolist())
    return dict(effects=effects, diagnostics=diagnostics, pins=pins,
                coverage=[r['coverage'] for r in records])


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('pins',nargs=4)
    print(json.dumps(report(**vars(cli.parse_args())),sort_keys=True,allow_nan=False))
