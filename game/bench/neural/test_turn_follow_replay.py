"""Differentially replay the one-action worker against the E1206 and E1204 workers."""
import json
from pathlib import Path
import shutil
import subprocess
from unittest import TestCase, skipUnless


BUN = shutil.which('bun')
GAME = Path(__file__).resolve().parents[2]


def session(script, config, original):
    chosen, trace, events = {}, [], []
    with subprocess.Popen([BUN,'--no-install','--no-env-file','bench/neural/offline/'+script+'.ts'],
                          cwd=GAME,stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf8') as proc:
        try:
            message = config
            while True:
                proc.stdin.write(json.dumps(message)+'\n')
                proc.stdin.flush()
                packet = json.loads(proc.stdout.readline())
                def retained(entry):
                    return entry['candidate']==chosen.get(entry['i'],-1) or entry['branch']=='live'
                events.extend(x for x in packet['results'] if retained(x))
                if packet['done']:
                    break
                message = []
                for frame in packet['batch']:
                    f = dict(frame)
                    i,n = f['i'],f['count']
                    end = f['ownTurn']==2 and f['branch']=='sample'
                    a = None if end else (f['steps']+i)%n
                    if retained(f):
                        if f['branch']=='actual':
                            # The real-only E1206 arm also tagged intermediate
                            # forecast horizons. These flags are not policy input.
                            del f['ownTurn'],f['next']
                        trace.append(f)
                    if f['root']:
                        chosen[i]=a
                        if original:
                            a = [a,(a+1)%n]
                    message.append(a)
            proc.stdin.close()
            if proc.wait(timeout=30)!=0:
                raise RuntimeError('Replay worker failed')
        finally:
            if proc.poll() is None:
                proc.kill()
    return chosen,trace,events


@skipUnless(BUN,'Bun is required for offline game parity')
class FollowReplayTest(TestCase):
    def compare(self,sampled):
        # At registration zero both layouts draw exactly worlds 0 and 1.
        jobs = [dict(index=0 if sampled else i,corp=foe,turn=3)
                for i,foe in enumerate(('guarded','medium','hard'))]
        cfg = dict(jobs=jobs,seed='follow-differential-1224',worlds=2,limit=600)
        old = 'turn_factor' if sampled else 'turn_repeat'
        a = session(old,dict(cfg,replica=0),True)
        b = session('turn_follow',dict(cfg,worlds=2 if sampled else 0),False)
        self.assertTrue(a[0])
        self.assertTrue(any(x['branch']==('sample' if sampled else 'actual') for x in a[1]))
        self.assertEqual(a[0],b[0])
        self.assertEqual(len(a[1]),len(b[1]))
        for left,right in zip(a[1],b[1],strict=True):
            self.assertEqual(left,right)
        self.assertEqual(a[2],b[2])

    def test_real_trajectory_and_outcome(self):
        self.compare(False)

    def test_both_simulated_seats_and_horizons(self):
        self.compare(True)
