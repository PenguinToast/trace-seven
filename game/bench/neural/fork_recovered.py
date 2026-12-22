"""E1514. Replay all ordinary batches that required TypeScript recovery in either planning wave.

From the operator game directory run python3 -IB bench/neural/fork_recovered.py
under Ubuntu. The two published terminal archives per wave are fixed. This
check cannot stand in for mandatory pre-training verification or full parity.
"""
from hashlib import file_digest
import json
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as actor
from curve_replay import _task, require

BINARY = Path('.neural/linux-e1514/trace7-sim')
PIN = '37b9ad8f724f4a6577105529e96d544af728f15eee73a19cbf9094a79ac445f0'
ARCHIVES = {
    'forkfirst': ('5edc4fb6d15b8db3e5cf4b0dcbbe7594cef1bc02753948141fa497514bcac5e0',
                  'bbc2c441e0425df54ff1890516ffe53ef8e8faa69891f52bc027907c724077d5'),
    'forksecond': ('d18b0a801d29bfc884ed74750941bbc9f31aed8c78bbe6476972d5c41d10f7e8',
                   'f6af631138f01a4980c27e3db86297b073aea3eca1ed887584f29c2b6434e8f4'),
}


def check(archive, job, pin, count):
    require(archive.resolve(strict=True)==archive.absolute(), 'Unexpected archive path')
    stems = {f'lane{lane}/{j:04d}' for lane in range(2) for j in range(240)}
    prefix = '.neural/'+job+'/'
    targets = {prefix+s+suffix for s in stems
               for suffix in ('.ready.json','.audit.json','.json','.choices.json')}
    files = {}
    with archive.open('rb') as src:
        require(file_digest(src,'sha256').hexdigest()==pin,'Different archive')
        src.seek(0)
        with tarfile.open(fileobj=src,mode='r|gz') as f:
            for item in f:
                if item.name not in targets:
                    continue
                name = item.name[len(prefix):]
                require(item.isreg() and item.size<64*1024*1024 and name not in files,'Invalid member')
                files[name] = f.extractfile(item).read()
    require(len(files)==len(targets),'Missing update')
    results = {}
    for stem in sorted(stems):
        _,_,data,moves,raw = _task(None,job,stem,files)
        audit = json.loads(raw)
        if not audit['replayed']:
            continue
        require(len(audit['checked'])==432,'Incomplete reference')
        print('Checking',job,stem,file=sys.stderr,flush=True)
        result = actor.replay(BINARY,data,json.loads(moves),audit['checked'])
        results[stem] = dict(**result,recovered=len(audit['replayed']))
    require(sum(r['recovered'] for r in results.values())==count,'Lost a recovery')
    actor.pinned(BINARY,PIN)
    return results


def run():
    require(BINARY.resolve(strict=True)==BINARY.absolute(),'Unexpected executable')
    actor.pinned(BINARY,PIN)
    results = {}
    for wave,pins in ARCHIVES.items():
        folder, = Path(f'.neural/cloud-{wave}-e1367').glob('attempt-*')
        terminal = json.loads((folder/(wave+'.verified.json')).read_bytes())
        for job,pin,device in zip(('traverse-a','traverse-b'),pins,terminal['devices'],strict=True):
            require(device['job']==job and device['archive']==pin and device['games']==207360,
                    'Unexpected terminal')
            key = wave+'/'+job
            results[key] = check(folder/(job+'.tar.gz'),job,pin,device['replays'])
            print(key,results[key],file=sys.stderr,flush=True)
    return results


if __name__ == '__main__':
    print(json.dumps(run(),sort_keys=True))
