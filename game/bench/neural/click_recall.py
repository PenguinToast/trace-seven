"""E1258. Separate Runner memory across clicks from within-action memory.

Use the same two E1241 development grids. Run each new arm once, keeping
the locked E1241 controls for secondary comparisons.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import plan_features
import turn_recall as base
import turn_recall_score as field
from turn_stakes import save

ARMS = ('first','each')
PINS = ['56f93514ac20891ebd50c009c0cbedea61c65de65f8733f48d5ac13847f0044f',
        'cddff9ae2b62df466354ee607f175535e094ba029b3dfd67babf9d391f24a530']


def cut(arm, previous, turn, last_main, main):
    require(arm in ARMS and turn>=1 and (previous is None or previous<=turn)
            and (last_main is None or previous is not None and last_main<=previous),
            'Invalid seat clock')
    return (previous is not None and previous!=turn) or (main and (arm=='each' or turn!=last_main))


class Clicks(base.Recall):
    def __init__(self,net,count):
        super().__init__(net,count)
        self.last = [None]*count
        self.second = [None]*count

    def decide(self,batch,networks,memory,*args,**kwargs):
        require(networks['net'] is self.net and isinstance(memory,dict),'Unexpected batch')
        requests = []
        for j,item in enumerate(batch):
            if item['pilot']!='net':
                continue
            i = item['i']
            row = base.arena.words(item['row'])
            require(item['side']=='runner' and row[4]==1 and row[6]>=0,'Wrong observation')
            turn = max(1,int(row[6]))
            previous = self.log[i][-1][0] if self.log[i] else None
            main = bool(row[1]>1 and plan_features.main_menu(row[4:52]))
            if cut(ARMS[i%2],previous,turn,self.last[i],main):
                memory.pop((i,'runner'),None)
            if main:
                if self.last[i]==turn and self.second[i] is None:
                    self.second[i] = len(self.log[i])
                self.last[i] = turn
            requests.append((j,i,turn,sha256(row.tobytes()).hexdigest()))
        answers = self.original(batch,networks,memory,*args,**kwargs)
        if requests:
            require(self.sequence.shape==(len(requests),1,self.net.width),'Missing Runner GRU input')
            self.sequence = None
            for j,i,turn,digest in requests:
                self.log[i].append((turn,digest,int(answers[j])))
        return answers

    def collect(self,games,start,foe):
        for j,row in enumerate(super().collect(games,start,foe)):
            a,b = self.second[2*j:2*j+2]
            change = row['each']['first']
            require(a==b and (change is None or a is not None and change['step']>=a),
                    'Divergence before the first cross-click cut')
            yield dict(row,eligible=a)


def signature():
    files = [Path(m.__file__) for m in (base,plan_features,base.arena)]+[Path(__file__)]
    values = {p.name:sha256(regular(p).read_bytes()).hexdigest() for p in files}
    require(values['turn_recall.py']==field.COLLECTOR,'Changed underlying collector')
    return values


def run(grid,folder,pilot):
    code = signature()
    games = 8 if pilot else 144
    with patch.object(base,'ARMS',ARMS),patch.object(base,'Recall',Clicks):
        base.run(grid,folder,games,8 if pilot else 36,2)
    require(code==signature(),'Changed implementation')
    evidence = dict(grid=grid,arms=ARMS,pilot=pilot,code=code,
                    result=sha256(regular(folder/'result.json').read_bytes()).hexdigest())
    print('Published',save(folder/'clicks.json',evidence),flush=True)


def panel(folder,grid,pin):
    refs,environment = field.grid_rows(folder,grid,PINS['ab'.index(grid)])
    root = folder/f'click-recall-e1258-{grid}'
    def load(name,digest):
        raw = regular(root/name).read_bytes()
        require(sha256(raw).hexdigest()==digest,'Changed cell')
        return json.loads(raw)
    proof = load('clicks.json',pin)
    require(proof['grid']==grid and not proof['pilot'] and proof['arms']==list(ARMS)
            and proof['code']==signature(),'Wrong panel')
    data = load('result.json',proof['result'])
    ev = data['evidence']
    cfg = dict(ev['config'])
    cfg.pop('runtime')
    require(ev['pins']==dict(report=field.REPORT,runner=field.RUNNERS[grid],past=field.PAST)
            and ev['reference']==field.REFEREE and ev['code']==field.COLLECTOR
            and (ev['runtime'],ev['torch'])==environment and ev['policy_seed']==base.SEED
            and ev['games']==144 and cfg==dict(pool='dev',seed='turn-recall-e1241-'+grid,workers=2,
                parallel=72,headless=True,version=2,binary=True,manual=True,selective=False,
                temperature=.6,maxSteps=base.LIMIT,deterministic=True),'Mismatched control')
    blocks = []
    for foe in base.FIELD:
        for start in range(0,144,36):
            blocks.extend(json.loads(regular(root/f'{foe}-{start}.json').read_bytes()))
    require(blocks==data['rows'],'Changed data')
    for row,old in zip(blocks,refs,strict=True):
        require(all(row[k]==old[k] for k in ('index','opponent','schedule')),'Changed lineup')
        for arm in ARMS:
            game = row[arm]
            require(0<game['steps']<=base.LIMIT and (game['winner'] in ('runner','corp')
                    and game['step_cap'] is None or game['winner'] is None
                    and game['steps']==game['step_cap']==base.LIMIT),'Invalid outcome')
        change = row['each']['first']
        require(row['first']['first'] is None and (change is None and row['each']==row['first']
                or change is not None and row['eligible'] is not None and change['step']>=row['eligible']),
                'Inconsistent first difference')
        yield {**old,**row}


def summarize(rows):
    comparisons = [('first','each'),('round','first'),('each','current'),('full','first')]
    def effects(row):
        wins = {k:int(row[k]['winner']=='runner') for k in (*ARMS,*field.ARMS)}
        return {a+'_'+b:100*(wins[a]-wins[b]) for a,b in comparisons}
    return dict(field.summarize([(r['index'],effects(r)) for r in rows]),
                eligible=sum(r['eligible'] is not None for r in rows),
                changed=sum(r['each']['first'] is not None for r in rows),
                wins={a:sum(r[a]['winner']=='runner' for r in rows) for a in ARMS},
                caps={a:sum(r[a]['step_cap'] is not None for r in rows) for a in ARMS})


def report(folder,pins):
    grids = [list(panel(folder,g,p)) for g,p in zip('ab',pins,strict=True)]
    rows = grids[0]+grids[1]
    return dict(pins=pins,all=summarize(rows),by_grid=[summarize(g) for g in grids],
                transfer=summarize([r for r in rows if r['opponent']!='hard']),
                by_foe={f:summarize([r for r in rows if r['opponent']==f]) for f in base.FIELD})


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid',choices=['a','b','score'])
    cli.add_argument('folder',type=Path)
    cli.add_argument('--pilot',action='store_true')
    cli.add_argument('--pins',nargs=2)
    args = cli.parse_args()
    if args.grid=='score':
        require(args.pins and not args.pilot,'Missing terminal pins')
        print(json.dumps(report(args.folder,args.pins),sort_keys=True,allow_nan=False))
    else:
        run(args.grid,args.folder,args.pilot)
