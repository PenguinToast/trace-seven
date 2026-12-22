"""E1488. Replay phase dependencies for two assignments of four learners.

Read the verified first planning wave in the operator game directory.
No live trainer changes. This estimates scheduling effects at fixed costs.
"""
from dataclasses import dataclass
from hashlib import file_digest
from itertools import product
import json
from pathlib import Path
import sys
import tarfile

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import digest, regular, require
from duplex_clock import PHASES, _number, _window

PROOF = 'ea364c207576b6089fc12a41b0e3f633f40948f71be21183c0a2350b4317e8bc'
ROOT = Path('.neural/cloud-forkfirst-e1367/attempt-4651092d9e523debce3c8e3419779656')


@dataclass(frozen=True)
class Phase:
    ready: float
    collect: float
    stage: float
    learn: float
    grant: float
    admit: float


def read(job,pin):
    path = regular(ROOT/(job+'.tar.gz'))
    expected = '.neural/'+job+'/study.json'
    with path.open('rb') as raw:
        require(file_digest(raw,'sha256').hexdigest()==pin, 'Changed job archive')
        raw.seek(0)
        with tarfile.open(fileobj=raw,mode='r|gz') as archive:
            for entry in archive:
                if entry.name==expected:
                    require(entry.isfile() and 0<entry.size<16<<20,'Invalid clock record')
                    return json.loads(archive.extractfile(entry).read())['clock']
    raise ValueError('Missing clock')


def replay(left,right,delays=True):
    """Two sequential lanes share rollout and learning gates, in that order.

    After a rollout releases the collector, its tail, verification and
    preparation can overlap the other lane. Never overlap two collectors,
    two learners, or the next rollout and previous save of the same lane.
    """
    collector = learner = 0.
    saved = [0.,0.]
    for pair in zip(left,right,strict=True):
        for lane,p in enumerate(pair):
            start = max(collector,saved[lane]+p.ready) + (p.grant if delays else 0.)
            collector = start+p.collect
            train = max(collector+p.stage,learner) + (p.admit if delays else 0.)
            learner = saved[lane] = train+p.learn
    return learner


def extract(clock,lo,hi):
    spans = {}
    for slot,run in enumerate(clock['runs']):
        start,end = run['start_iteration'],run['end_iteration']
        events = run['events']
        require(slot==run['slot'] and start<lo<hi<=end==240 and len(events)==4*(end-start),
                'Not a complete warm interval')
        for i in range(lo-1,hi):
            block = events[4*(i-start):4*(i-start+1)]
            index = i*2+slot
            require(tuple(r['event'] for r in block)==PHASES and all(r['index']==index for r in block),
                    'Changed phase order')
            _window(block)
            times = [_number(r['clock']) for r in block]
            require(all(a<b for a,b in zip(times,times[1:])), 'Nonpositive phase')
            spans[index] = (*times,_number(block[0]['wait_s']),_number(block[2]['wait_s']))
    first = 2*lo
    origin = min(spans[j][0]-spans[j][4] for j in (first,first+1))
    lanes = ([],[])
    for j in range(first,2*hi):
        r,c,l,s,waiting,blocked = spans[j]
        previous = origin if j<first+2 else spans[j-2][3]
        collected,learned = (origin,origin) if j==first else (spans[j-1][1],spans[j-1][3])
        ready = r-waiting-previous
        stage = l-blocked-c
        # Extra gate latency includes polling and rounding after the
        # resource became available. New waits come from the new schedule.
        grant = r-max(r-waiting,collected)
        admit = l-max(l-blocked,learned)
        require(min(ready,stage,grant,admit)>=-1.e-6,'Clock overlap')
        lanes[j%2].append(Phase(max(0.,ready),c-r,max(0.,stage),s-l,max(0.,grant),max(0.,admit)))
    span = spans[2*hi-1][3]-origin
    require(abs(replay(*lanes)-span)<1.e-4, 'Failed to reconstruct original clock')
    return lanes


def estimate(a,b,delays=True):
    def elapsed(x,y):
        return replay(x,y,delays)
    left,right = elapsed(*a),elapsed(*b)
    original = max(left,right)
    mixed = {}
    # One of each method on each GPU. Evaluate both lane pairings
    # and every relative order, counting a physical device swap once.
    for slot,i,j in product((0,1),repeat=3):
        first,second = (a[0],b[slot]),(a[1],b[1-slot])
        d0 = elapsed(*(first[::-1] if i else first))
        d1 = elapsed(*(second[::-1] if j else second))
        mixed[f'{slot}{i}{j}'] = (d0,d1)
    makespans = [max(v) for v in mixed.values()]
    return dict(paired_s=left,single_s=right,gap_s=abs(left-right),
                mixed_s=[min(makespans),max(makespans)],
                mixed_gain_pct=[100*(1-t/original) for t in (max(makespans),min(makespans))],
                two_wave_no_barrier_pct=100*abs(left-right)/(2*original),layouts=mixed)


def report():
    path = ROOT/'forkfirst.verified.json'
    require(digest(path)==PROOF,'Unverified training wave')
    a,b = json.loads(path.read_bytes())['devices']
    require((a['job'],b['job'])==('traverse-a','traverse-b') and a['resumed'] and not b['resumed'],
            'Unexpected planning jobs')
    clocks = [read(job['job'],job['archive']) for job in (a,b)]
    result = {}
    for lo,hi in ((40,240),(40,120),(120,240)):
        lanes = [extract(clock,lo,hi) for clock in clocks]
        result[f'{lo}-{hi}'] = dict(measured_delays=estimate(*lanes),
                                    no_delays=estimate(*lanes,delays=False))
    return result


if __name__=='__main__':
    print(json.dumps(report(),allow_nan=False))
