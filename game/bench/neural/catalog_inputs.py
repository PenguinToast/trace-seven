"""E1484. Which inputs transfer to previously unseen designs?

Run catalog_inputs.py --check, --run or --read under E1467's operator
environment. Read only the E1467 parent and controls. All interventions
are in memory, never available to the rules engine or the opponent.
"""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from async_snapshot import _claim
import catalog_rivals as field
from catalog_rivals import duel,game,regular,require,wide

ROOT = Path('.neural/catalog-inputs-e1484')
ARMS = ('shuffled','stats','fresh')
EDITIONS = ('historical','reboot')
SEED = 1484


def permutation(doc,n):
    """Reassign entire rules bags within edition, seat and card type."""
    cards = doc['cards']
    added = {c['id'] for c in cards[n:]}
    first,second = (set(doc[k]) for k in EDITIONS)
    require(first.isdisjoint(second) and first|second == added and len(added)==len(cards)-n,
            'Incomplete print partition')
    groups = defaultdict(list)
    for i,c in enumerate(cards[n:],n+1):
        groups[c['id'] in first,c['side'],c['type']].append(i)
    order = list(range(len(cards)+1))
    rng = Random(SEED)
    for group in groups.values():
        rng.shuffle(group)
        for i,j in zip(group,group[1:]+group[:1],strict=True):
            order[i] = j
    require(sorted(order)==list(range(len(order))),'Lost a word vector')
    return order


def table_hash(net):
    return game.hash_json([sha256(t.detach().cpu().contiguous().numpy()).hexdigest()
                           for t in (net.prints,net.text.weight,net.design.weight)])


@torch.no_grad()
def variant(net,arm,order,words,start):
    """Leave all IDs, hidden placeholders and nonlexical features intact."""
    require(arm in ARMS and len(order)==len(net.prints) and order[:start]==list(range(start))
            and sorted(order)==list(range(len(order))) and words.dtype==torch.bool
            and words.shape==(net.prints.shape[1],) and words.any()
            and not net.design.weight[start:].any(), 'Wrong cold start')
    child = deepcopy(net).eval()
    if arm == 'fresh':
        # nn.Embedding uses N(0,1). Use a private stream and keep the
        # new per-design vector constant across all deals and both seats.
        child.design.weight[start:].normal_(generator=torch.Generator().manual_seed(SEED))
    else:
        child.prints[start:,words] = 0. if arm=='stats' else net.prints[order[start:]][:,words]
    require(child._catalog is None and torch.equal(child.prints[:start],net.prints[:start])
            and torch.equal(child.design.weight[:start],net.design.weight[:start])
            and torch.equal(child.prints[:,~words],net.prints[:,~words])
            and torch.isfinite(child.design.weight).all() and table_hash(child)!=table_hash(net),
            'Unaffected or contaminated catalogue')
    return child


@torch.no_grad()
def build(doc,parent,net,pairs):
    n = wide.transfer.ORIGINAL
    ids,table,columns = wide.transfer.features(parent.spec['cardIds'],doc['cards'])
    start = n+1
    require(len(ids)==2653 and ids==net.spec['cardIds'] and torch.equal(net.prints,table)
            and not net.text.weight[:,parent.text.in_features:].any(),'Unmatched bridge')
    words = torch.tensor([c.startswith('word=') for c in columns])
    order = permutation(doc,n)
    names = {name:i for i,name in enumerate(ids,1)}
    require(all(names[ident]<=n and all(names[c]<=n for c,_ in rows)
                for _,ident,rows in duel.lists(pairs[:8])), 'New card in the Standard control')
    original = table_hash(net)
    def embeddings(policy):
        return policy.design.weight+8*policy.text(policy.prints)
    before = embeddings(net)
    actors,exposure = {},{}
    for arm in ARMS:
        child = variant(net,arm,order,words,start)
        changed = (before!=embeddings(child)).any(1)
        require(not changed[:start].any() and changed[start:].any(),'Changed known design')
        pin = game.hash_json([wide.ORIGIN,arm,table_hash(child)])
        actors[arm] = (pin,child)
        covered = {}
        for edition in EDITIONS:
            for side in duel.SIDES:
                decks = [p[side] for p,g in zip(pairs,duel.GROUPS,strict=True) if g==edition]
                copies = sum(count for d in decks for k,count in d['cards'].items() if changed[names[k]])
                identities = sum(bool(changed[names[d['identity']]]) for d in decks)
                covered[edition+'-'+side] = [copies,identities]
        exposure[arm] = dict(changed=int(changed.sum()),decks=covered,pin=pin)
    require(original==table_hash(net) and len({p for p,_ in actors.values()})==len(ARMS),
            'Changed reference or repeated intervention')
    return actors,dict(parent=wide.ORIGIN,base=original,source=net.spec['extended_catalog'],
                       permutation=game.hash_json(order),moved=sum(i!=j for i,j in enumerate(order)),
                       arms=exposure)


def compare(table,base):
    expected = {(r,s,a) for r,s,fixed in field.jobs() if not fixed for a in ARMS}
    require(set(table)==expected,'Incomplete interventions')
    for (r,s,a),rows in table.items():
        duel.validate(rows)
        prior = base[r,s,'parent']
        duel.validate(prior)
        require(rows[:8]==prior[:8],f'Changed Standard trace {r} {s} {a}')


# Draw zero finished and published all 18 panels before the original
# coordinator miscounted controls. Accept only that complete immutable set.
FIRST_CODE = '1ec3f3d534d5f571ef9bb065d19059da511a2d08c6d0f9cd81863e9c80582bc7'
FIRST_SET = '422b282354a79b4604faf54578a03aaf5f7f9c1b2148f76b8f54079f34d45095'


def first_draw():
    folder = ROOT/'draw-0'
    require(folder.resolve()==folder.absolute(), 'Linked input draw')
    contents = [(p.name,json.loads(regular(p).read_bytes())) for p in sorted(folder.glob('*.json'))]
    if not any(r['key']['field']['code_inputs']==FIRST_CODE for _,r in contents):
        return False
    require(game.hash_json([[n,r['digest']] for n,r in contents])==FIRST_SET, 'Different initial draw')
    return True


def block(bun,root,original,draw,nets,pool,read,base,identity):
    # The five controls are already authenticated in the E1467 read.
    # Schedule only the new actors. Reuse field.actor's two-engine check.
    label = f'catalog-rivals-e1467-{draw}'
    pairs = [dict(p,seed=f'{label}/{i}') for i,p in enumerate(original)]
    require(game.resolve(bun,root,pairs)==pairs, 'Wrong deals')
    session = identity(bun,pairs,label)
    folder = ROOT/f'draw-{draw}'
    require(folder.resolve()==folder.absolute(), 'Linked draw path')
    if not read:
        folder.mkdir(exist_ok=True)

    def play(job):
        rival,seat,arm = job
        pin,model = nets[arm]
        key = dict(session,rival=rival,test_seat=seat)
        def simulate():
            require(not read and model is not None,'Missing cached input panel')
            ends = field.actor(label,rival,seat)(bun,root,pairs,deepcopy(model),seat)
            require(identity(bun,pairs,label)==session, 'Changed input evaluator')
            return ends
        rows = duel.collect(folder/f'{rival}-{seat}-{pin}.json',seat,key,pin,simulate)
        print('Verified',draw,rival,seat,arm,game.hash_json(rows),file=sys.stderr,flush=True)
        return rows

    jobs = [(r,s,a) for r,s,fixed in field.jobs() if not fixed for a in nets]
    group = dict(zip(jobs,pool.map(play,jobs),strict=True))
    require(identity(bun,pairs,label)==session, 'Changed input draw')
    field.current(root)
    compare(group,base)
    return {**base,**group}


def run(mode):
    require(mode in ('--check','--read','--run') and os.environ.get('CUDA_VISIBLE_DEVICES')=='-1'
            and not torch.cuda.is_available() and ROOT.resolve()==ROOT.absolute(),'Expected CPU field')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1467)
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun,'--version']).strip()==b'1.4.4','Changed Bun')
    if mode=='--run':
        ROOT.mkdir(exist_ok=True)
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=3) as pool:
        root = Path(tmp).resolve()/field.field.NEW
        field.stage(root)
        pairs = game.resolve(bun,root,duel.requests())
        duel.verify_pairs(pairs,[])
        require(game.hash_json(sorted(duel.lists(pairs)))==wide.prior.RESERVED,'Changed held decks')
        doc,parent,net,_ = wide.template().load(game.command(bun,root))
        actors,audit = build(doc,parent,net.eval(),pairs)
        # E1467 refuses missing controls in read-only mode. Do not use its
        # publication directory for any of the new experiments.
        baseline = [field.block(bun,root,pairs,j,{'parent':(wide.ORIGIN,None)},pool,True)
                    for j in range(field.DRAWS)]
        print('Baseline',field.summary(baseline),flush=True)
        print('Features',json.dumps(audit,sort_keys=True),flush=True)
        if mode=='--check':
            return
        with _claim(ROOT):
            original = first_draw()
            result = []
            for i,base in enumerate(baseline):
                frozen = original and i==0
                def identity(bun,rows,label):
                    code = sha256(regular(Path(__file__)).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
                    return dict(field.identity(bun,rows,label),interventions=audit,
                                code_inputs=FIRST_CODE if frozen else code)
                result.append(block(bun,root,pairs,i,actors,pool,frozen or mode=='--read',base,identity))
                print('Verified draw',i,flush=True)
            return result


if __name__ == '__main__':
    mode, = sys.argv[1:]
    result = run(mode)
    if result:
        print(json.dumps(field.summary(result),sort_keys=True))
