"""E1490. Actual training opportunities across all expanded generations.

On the trusted operator run catalog_exposure.py --run and --read.
Recheck each tape against the exact optimizer chain. Reuse completed
rounds without asking either policy to make another choice.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0,str(HERE))
import catalog_retry as trial
from catalog_retry import _claim, game, regular, require, wide
from peer_follow import save

ROOT = Path('.neural/catalog-exposure-e1490')
METRICS = ('registered','in_hand','offered','selected')


def games(pairs,totals):
    require(len(totals)==len(pairs), 'Incomplete exposure field')
    counts = {}
    for pair,table in zip(pairs,totals,strict=True):
        registered = set()
        for side in wide.duel.SIDES:
            for k in pair[side]['cards']:
                require(k not in registered, 'Repeated design across seats')
                registered.add(k)
        require(set(table)<=registered, 'Unregistered hand')
        for k in registered:
            h,o,s = table.get(k,[0,0,0])
            require(all(type(x) is int for x in (h,o,s)) and 0<=s<=o<=h<=24000,
                    'Impossible play counts')
            data = counts.setdefault(k,Counter())
            for name,n in zip(METRICS,[1,h,o,s],strict=True):
                data[name] += int(n>0)
                data[name+'_menus'] += n
    return counts


def summarize(counts,groups):
    out = {}
    for name,ids in groups.items():
        rows = [counts[k] for k in ids]
        out[name] = dict(prints=len(rows),
            distinct={m:sum(r[m]>0 for r in rows) for m in METRICS},
            games={m:sum(r[m] for r in rows) for m in METRICS},
            menus={m:sum(r[m+'_menus'] for r in rows) for m in METRICS[1:]},
            selected_once=sum(r['selected']==1 for r in rows),
            repeated=sum(r['selected']>=4 for r in rows),
            missed_four=sum(r['offered']>=4 and not r['selected'] for r in rows))
    return out


def code():
    return game.hash_json([sha256(regular(HERE/name).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
                           for name in ('catalog_exposure.py','offline/catalog_exposure.ts')])


def run(read):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available()
            and ROOT.resolve()==ROOT.absolute(), 'Expected local CPU audit')
    if not read:
        ROOT.mkdir(exist_ok=True)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun,'--version']).strip()==b'1.4.4', 'Changed Bun')
    trial.evidence()
    source = trial.software(bun)
    pin = code()
    field = wide.field
    with TemporaryDirectory() as tmp, _claim(ROOT):
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root,field.NEW)==field.EXPECTED[field.NEW], 'Changed engine')
        checkpoint = wide.template()
        models = checkpoint.load(game.command(bun,root))
        rounds,registered,excluded = wide.prepare(bun,root,models)
        doc = models[0]
        ids = models[2].spec['cardIds']
        population = {ids[i-1] for i in registered}
        cards = {k:side for pairs in rounds for p in pairs for side in wide.duel.SIDES
                 for k in p[side]['cards']}
        identities = {p[s]['identity'] for pairs in rounds for p in pairs for s in wide.duel.SIDES}
        require(set(cards).isdisjoint(identities) and set(cards)|identities==population, 'Wrong coverage')
        editions = dict(original=set(ids[:wide.transfer.ORIGINAL]),
                        historical=set(doc['historical']),reboot=set(doc['reboot']))
        require(set.union(*editions.values())==set(ids) and sum(map(len,editions.values()))==len(ids),
                'Lost edition')
        groups = {f'{edition}-{s}':{k for k in names if cards.get(k)==s}
                  for edition,names in editions.items() for s in wide.duel.SIDES}
        totals,proofs = {},[]
        for i,pairs in enumerate(rounds):
            folder = trial.folder(i)
            receipt = folder/'verified.json'
            if not read:
                until = time.monotonic()+1800
                while not receipt.exists() and time.monotonic()<until:
                    time.sleep(8)
            seal = json.loads(regular(receipt).read_bytes())
            # The recovery helper restores the original optimizer all the
            # way from its input. Never use an unsealed in-flight generation.
            if i==0 or i==wide.COUNT-1:
                if i:
                    models = checkpoint.load(game.command(bun,root))
                boundary,_ = trial.recover(rounds,excluded,source,models,checkpoint,seal['sha256'])
                require(boundary==i+1,'Different course boundary')
            path = regular(folder/'games.json')
            raw = json.loads(path.read_bytes())
            require(game.hash_json(raw)==seal['receipt']['tape'] and raw['pairs']==pairs and
                    game.hash_json(raw['ends'])==seal['receipt']['audit'], 'Changed training tape')
            key = dict(code=pin,seal=game.hash_json(seal),round=i)
            target = ROOT/f'{i}.json'
            if not read and not target.exists():
                result = json.loads(subprocess.check_output(
                    [*game.command(bun,root,'catalog_exposure'),path.resolve()],timeout=1800))
                require(pin==code() and result['ends']==raw['ends'], 'Exposure replay mismatch')
                field.current(root)
                games(pairs,result['totals'])
                save(target,dict(key=key,report=result,digest=game.hash_json([key,result])),exclusive=True)
            saved = json.loads(regular(target).read_bytes())
            result = saved['report']
            require(saved['key']==key and saved['digest']==game.hash_json([key,result])
                    and result['ends']==raw['ends'], 'Changed coverage readback')
            counts = games(pairs,result['totals'])
            require(set(counts)==set(cards), 'Missing card registration')
            for k,row in counts.items():
                totals.setdefault(k,Counter()).update(row)
            proofs.append(saved['digest'])
            print('Checked',i,saved['digest'],file=sys.stderr,flush=True)
        require(pin==code() and len(proofs)==8, 'Changed observer')
        return dict(terminal=seal['sha256'],digest=game.hash_json(proofs),identities=len(identities),
                    games=sum(map(len,rounds)),coverage=summarize(totals,groups))


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--run',action='store_true')
    mode.add_argument('--read',action='store_true')
    print(json.dumps(run(cli.parse_args().read),sort_keys=True,allow_nan=False))
