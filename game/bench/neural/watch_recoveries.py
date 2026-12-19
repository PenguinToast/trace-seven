"""Read each newly published sparse recovery window on the local operator.

Only watches one existing attempt. No contact with the worker or cloud,
no writes to the campaign and no checkpoint loading. Redirect stdout to
an ignored JSONL file. A failed listener check never advances the cursor.
"""
import argparse
import json
from pathlib import Path
import re
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_recoveries as review
from dual_report import require


def publications(text, names):
    """The archive is replaced in place. Only the last complete receipt can be read."""
    latest = {}
    for line in text.splitlines(keepends=True):
        if not line.endswith('\n'):
            break
        fields = line.split()
        if not fields or fields[0] not in names:
            continue
        name, *rest = fields
        terminal = rest[:1] == ['completed']
        if not terminal and rest[:2] != ['backed', 'up']:
            continue
        data = rest[1 if terminal else 2:]
        require(len(data) == 4 and re.fullmatch('[0-9a-f]{64}', data[2]), 'Invalid publication receipt')
        latest[name] = data[2], terminal
    return latest


def advance(state, name, publication, check):
    """Only successful checks of a consistent prefix grant a new cursor."""
    if state is not None:
        previous = state['archives'][name], state['terminal']
        if publication == previous:
            return None
        require(not state['terminal'], 'Changed terminal publication')
    result = check(name, state['cursor'] if state else None)
    require(result['failed'] == 0 and result.get('cursor'), 'Recovery check failed for '+name)
    require(result['archives'] == {name: publication[0]} and result['terminal'] is publication[1],
            'Publication changed during review')
    prior = state['markers'] if state else 0
    require(result['markers'] > 0 and result['updates'] == result['markers']-prior >= 0
            and (state is None or (state['listener'], state['oracle']) == (result['listener'], result['oracle'])),
            'Changed prefix, listener or oracle')
    return result


def watch(attempt, exe, pin, minutes):
    spec = review.curve_results.study_for(attempt.parent)
    jobs, _ = review.heads.plan(attempt.parent, study=spec)
    names = [job['name'] for job in jobs]
    require(len(set(names)) == len(jobs) == 2 and all('--window-curve' in job['args'] for job in jobs)
            and 0 <= minutes <= 1440, 'Expected two sparse jobs and a bounded duration')
    selection = json.loads((attempt/'selection.json').read_bytes())
    require(selection['attempt'] == attempt.name and selection['plan'] == spec.launch
            and selection['project'] == spec.root, 'Unexpected attempt')

    def check(name, cursor):
        return review.run(attempt, exe, pin, window_job=name, after=cursor)

    seen = {}
    deadline = time.monotonic()+minutes*60
    while True:
        latest = publications((attempt/'campaign.log').read_text(), names)
        for name, publication in latest.items():
            result = advance(seen.get(name), name, publication, check)
            if result is not None:
                print(json.dumps(dict(attempt=attempt.name, job=name, **result)), flush=True)
                seen[name] = result
        if all(seen.get(name, {}).get('terminal') for name in names):
            return True
        remaining = deadline-time.monotonic()
        if remaining <= 0:
            return False
        time.sleep(min(15, remaining))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--minutes', type=int, default=0, help='Zero reads available publications once')
    args = parser.parse_args()
    done = watch(args.attempt.resolve(strict=True), args.exe.resolve(strict=True), args.sha256, args.minutes)
    print(json.dumps(dict(both_terminal=done)))
