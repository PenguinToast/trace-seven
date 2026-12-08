"""Summarize complete paired game experiments. Intervals are approximate,
paired across identical opening seeds. They don't cover opponent/deck shift.
Usage: python3 bench/summarize.py RESULTS.jsonl [reference,variant]
"""
from collections import defaultdict
from math import sqrt
from statistics import mean, variance
import json
import sys

deals=defaultdict(dict)
variants=set()
for line in open(sys.argv[1]):
    result=json.loads(line)
    key, policy = result["seed"], result["variant"]
    if deals[key] and result.get("aiSalt", "") != next(iter(deals[key].values())).get("aiSalt", ""):
        raise ValueError("different AI salts for one deal")
    assert policy not in deals[key]
    deals[key][policy]=result
    variants.add(policy)
if any(d.keys()!=variants for d in deals.values()):
    raise ValueError("incomplete pairs")
reference=sys.argv[2] if len(sys.argv)>2 else sorted(variants)[0]
assert reference in variants
groups=defaultdict(list)
for d in deals.values():
    groups["all"].append(d)
    groups["corp/"+d[reference]["c"]].append(d)
    groups["runner/"+d[reference]["r"]].append(d)
def compare(g,policy,side):
    values=[d[policy] for d in g]
    wins=sum(d["winner"]==side for d in values)
    diffs=[int(d[policy]["winner"]==side)-int(d[reference]["winner"]==side) for d in g]
    change=mean(diffs)
    width=1.96*sqrt(variance(diffs)/len(g)) if len(g)>1 else 1
    return dict(wins=wins, percent=round(100*wins/len(g),2),delta=round(100*change,2),
                ci=[round(100*(change-width),2),round(100*(change+width),2)],
                **{k:sum(v[k] for v in values) for k in
                    ["turns","open","disguised","advanced","unicedScores","unicedSteals"]})
print(json.dumps({
    name:{"deals":len(g),"side":side,"reference":reference,
          **{p:compare(g,p,side) for p in sorted(variants)}}
    for name,g in sorted(groups.items())
    for side in ["runner" if name.startswith("runner/") else "corp"]
},indent=2))

