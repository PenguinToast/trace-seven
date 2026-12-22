"""E1256. How many games can a perfect two-move ranking save at one root?

Use only completed E1249 development evidence and the four published hashes
in score order. Never give the actor a real continuation or a hidden card.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_stakes_score as base
from checkpoint_window import regular, require
from turn_repeat_score import signal

SCALES = (.05, .10, .20)


def measures(d, eligible):
    """Linear estimands per scheduled game, including zero for missing roots.

    If g is the true alternative-minus-sample win gap given the full deal,
    max(g,0) <= (g*g + 2*s*g + s*s)/(4*s) for any fixed positive s.
    The excess is (abs(g)-s)**2/(4*s). Independent repeat products estimate
    g*g. The hindsight ceiling uses the SAME future to choose and evaluate.
    """
    require(len(d)==3 and (eligible or not any(d)), 'Invalid futures')
    g2 = signal(d)
    mean = sum(d)/3
    hindsight = sum(int(x>0) for x in d)/3
    honest = sum(x for x in d if sum(d)-x > 0)/3
    bounds = [(g2 + 2*s*mean + s*s*int(eligible))/(4*s) for s in SCALES]
    return [int(eligible),mean,g2,honest,hindsight,*bounds]


def extract(folder, grid, arm, pin):
    # Reuse the full referee, grid, coverage and prefix checks. Read the
    # signed differences from those same immutable records.
    verified, proof = base.read(folder,grid,arm,pin)
    root = folder/f'turn-stakes-e1249-{grid}-{arm}'
    def read(file, expected):
        raw = regular(root/file).read_bytes()
        require(sha256(raw).hexdigest()==expected, 'Changed publication')
        return json.loads(raw)

    records = {}
    for name,expected in read('result.json',pin)['files'].items():
        chunk = read(name,expected)
        for j,row in enumerate(chunk['rows']):
            key = row['index'],row['corp']
            a,b = map(str,row['root']['moves']) if row['root'] else ('-1','-1')
            outcomes = [row['actual'],*[r[j]['actual'] for r in chunk['repeats']]]
            d = [int(x[b]['winner']=='runner')-int(x[a]['winner']=='runner') for x in outcomes]
            data = measures(d,bool(row['root']))
            require(data[2]==verified[key]['signal'] and sum(map(abs,d))==verified[key]['splits']
                    and key not in records, 'Changed paired outcomes')
            records[key] = data
    require(records.keys()==verified.keys(), 'Missing games')
    return records,proof


def summarize(games, draws):
    # Group all opponents, grids and continuations on one registration.
    x = np.asarray(games,dtype=np.float64)
    require(x.ndim==3 and x.shape[0]==144 and x.shape[2]==8 and np.isfinite(x).all(),
            'Expected 144 complete groups')
    pair = x.mean(1)
    mean = pair.mean(0)
    boot = draws@pair/len(pair)
    # Four upper estimates for each of the two times. Allow simultaneous
    # selection among them for this panel with a Bonferroni percentile.
    upper = np.quantile(boot[:,4:],1-.05/8,axis=0)
    def interval(i):
        return [100*float(mean[i]),*(100*np.quantile(boot[:,i],[.025,.975])).tolist()]
    return dict(games=int(np.prod(x.shape[:2])),eligible=int(x[:,:,0].sum()),
                swap=interval(1), squared_difference=float(mean[2]), held_future=interval(3),
                same_future=interval(4), moment_points=(100*mean[5:]).tolist(),
                upper_each=(100*upper).tolist(),upper=float(100*min(upper)))


def report(folder,pins):
    groups,code = {},None
    for (grid,arm),pin in zip([(g,a) for g in 'ab' for a in base.ARMS_BY_TIME],pins,strict=True):
        cells,proof = extract(folder,grid,arm,pin)
        require(code is None or code==proof,'Changed runtime or referee')
        code = proof
        groups[grid,arm] = cells
    draws = np.random.default_rng(1256).multinomial(144,np.full(144,1/144),40000)
    panels = {}
    for name,rivals in [('all',base.FIELD),('transfer',base.FIELD[:2]),*((f,(f,)) for f in base.FIELD)]:
        panels[name] = {arm:summarize([[groups[g,arm][i,f] for g in 'ab' for f in rivals]
                                       for i in range(144)],draws) for arm in base.ARMS_BY_TIME}
    return dict(pins=pins,scales=SCALES,panels=panels)


if __name__=='__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder',type=Path)
    parser.add_argument('pins',nargs=4)
    print(json.dumps(report(**vars(parser.parse_args())),sort_keys=True,allow_nan=False))
