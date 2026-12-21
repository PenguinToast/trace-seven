"""E1222. Repeat the frozen E1219 study on independent development shuffles.

Reuse the same CPU operator and workers. Each of six jobs per grid independently
reconstructs its prefixes. Compare ALL prefixes again at scoring time. The new
directory isolates the old collector's batch and completion file names.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import turn_script as play
import turn_script_score as score
from span_window import _bind
from turn_returns import regular, require, read

NAME = 'turn-replication-e1222'
ROLES = ('diagonal','both',*play.ROLES)
INITIAL = '74cf96cd2e241b88b3e25f82cfca4f878a8c59a69308f79e82a05af3a103f9b6'


def schedule(path,grid,role):
    require(path.name == NAME and path.resolve() == path.absolute()
            and role in ROLES and grid in ('a','b'), 'Wrong study or job')
    require(sha256(regular(path.parent/'turn-script-e1219.json').read_bytes()).hexdigest()==INITIAL,
            'Missing original E1219 result')
    old = 'runner' if role in ROLES[:2] else role
    original,spec = play.proof(path.parent,grid,old)
    jobs = [{k:r[k] for k in ('index','corp','turn')} for r in original]
    seed = f'turn-joint-e1222-{grid}'
    require(seed != spec['seed'], 'Development shuffle repeated')
    spec['code']['turn_replication.py'] = sha256(regular(Path(__file__)).read_bytes()).hexdigest()
    spec['code']['turn_script_score.py'] = sha256(regular(HERE/'turn_script_score.py').read_bytes()).hexdigest()
    return jobs,dict(spec,role=role,seed=seed,initial=INITIAL)


def simulate(proc,actor,config,swap):
    require(swap and config['role'] in ROLES[:4], 'Unknown synthetic assignment')
    if config['role'] in ROLES[:2]:
        return play.sim.evaluate(proc,actor,config,config['role']=='both')
    return play.synthetic(proc,actor,config,True)


def check_jobs(rows,jobs,simulated):
    """Check the scheduled order now. Cross-reference other workers only when sealed."""
    for r,job in zip(rows,jobs,strict=True):
        require({k:r[k] for k in ('index','turn','corp')}==job, 'Changed assignment')
        if r['root']:
            root = r['root']
            require(root['turn']==job['turn'] and 0 < root['step'] < 3000
                    and len(set(root['moves']))==len(root['moves'])==2
                    and all(0 <= m < root['count'] for m in root['moves'])
                    and root['greedy'] in root['moves'], 'Invalid move pair')
        if simulated:
            require(bool(r['root']) == (r['live'] is None), 'Incomplete live result')
            if r['live'] is not None:
                require(play.real.observed(r['live']), 'Missing live winner')


def run(path,grid,role):
    # Only the outer collector tests membership in its first two roles.
    # Script.source retains the original zero/one indices.
    group = ROLES[:2] if role in ROLES[:2] else play.ROLES[:2]
    worker = _bind(play.run,proof=schedule,ROLES=group,
                   synthetic=simulate,validate=check_jobs)
    worker(path,grid,role)


# First run at 78fd80553. Its synthetic reference omitted the expected
# action keys when *reading* real records. The collector is unchanged.
INITIAL_COLLECTOR = '84bfe02818933878e3f7e9168bcd27fdf8cc169f95ac0a11e6a2050cfd920840'


def reference_keys(row):
    # No real outcomes in the simulated reference. The verifier compares
    # only the scheduled keys for a fork, and the entire event otherwise.
    if row['root']:
        return {str(m): None for m in row['root']['moves']}
    return {'-1':row['live']}


def files(path,grid,role,refs):
    jobs,spec = schedule(path,grid,role)
    folder = path/f'turn-script-e1219-{grid}-{role}'
    raw = regular(folder/'complete.json').read_bytes()
    info = json.loads(raw)
    if info['spec']['code']['turn_replication.py']==INITIAL_COLLECTOR:
        spec['code']['turn_replication.py'] = INITIAL_COLLECTOR
    names = [f'{i}.json' for i in range(0,144,16)]
    require(info['spec']==spec and set(info['files'])==set(names), 'Stale or incomplete data')
    result = []
    for j,name in enumerate(names):
        rows = read(folder/name,info['files'][name])
        check_jobs(rows,jobs[48*j:48*j+48],role in ROLES[:4])
        if role == 'diagonal':
            for r in rows:
                r['actual'] = reference_keys(r)
            reference = rows
        else:
            reference = refs[48*j:48*j+48]
        play.validate(rows,reference,role in ROLES[:4])
        result.extend(rows)
    return result,sha256(raw).hexdigest(),info['counts']


def report(path):
    """Use exactly the E1219 scorer and replace only the registry of source files."""
    diagonal = {}
    def refs(folder,grid,_):
        rows,pin,counts = files(folder,grid,'diagonal',None)
        diagonal[grid] = dict(sha256=pin,counts=counts)
        return rows,None
    result = score.report(path,reference=refs,source=files)
    for g,extra in diagonal.items():
        result['evidence'][g]['diagonal'] = extra
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory',type=Path)
    cli.add_argument('--run',nargs=2,metavar=('GRID','ROLE'))
    args = cli.parse_args()
    folder = args.directory/NAME
    if args.run:
        run(folder,*args.run)
    else:
        print(json.dumps(report(folder),allow_nan=False,sort_keys=True))
