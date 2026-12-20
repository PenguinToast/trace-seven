"""Read each newly published sparse recovery window on the local operator.

Only watches one pinned attempt. No contact with the worker or cloud,
no writes to the campaign and no checkpoint loading. Redirect stdout to
an ignored JSONL file. A failed listener check never advances the cursor.
For a restart use --resume-from PRIOR_JSONL with a new output file.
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


def cursors(text, attempt, names, pin, oracle):
    """Read only complete local summaries. The next read must prove each prefix again."""
    seen = {}
    for line in text.splitlines(keepends=True):
        if not line.endswith('\n'):
            break
        row = json.loads(line)
        if 'cursor' not in row:
            continue  # Individual recovery diagnostics and the watcher's final status.
        name = row['job']
        require(name in names and row['attempt'] == attempt and row['listener'] == pin
                and row['oracle'] == oracle and row['failed'] == 0
                and set(row['archives']) == {name} and type(row['terminal']) is bool
                and type(row['markers']) is int and row['markers'] > 0
                and all(re.fullmatch('[0-9a-f]{64}', x) for x in (row['cursor'], row['archives'][name])),
                'Unusable prior recovery summary')
        if name in seen:
            previous = seen[name]
            require(not previous['terminal'] and row['markers']-previous['markers'] == row['updates'] >= 0,
                    'Noncontiguous recovery summaries')
        seen[name] = row
    require(seen, 'No complete recovery summaries')
    return seen


class RecoveryMismatch(ValueError):
    """The pinned archive was readable but one or more game traces disagreed."""


def advance(state, name, publication, check, *, resuming=False):
    """Only successful checks of a consistent prefix grant a new cursor."""
    if state is not None:
        previous = state['archives'][name], state['terminal']
        if publication == previous and not resuming:
            return None
        require(publication == previous or not state['terminal'], 'Changed terminal publication')
    result = check(name, state['cursor'] if state else None)
    require(result['archives'] == {name: publication[0]} and result['terminal'] is publication[1],
            'Publication changed during review')
    prior = state['markers'] if state else 0
    require(result['markers'] > 0 and result['updates'] == result['markers']-prior >= 0
            and (state is None or (state['listener'], state['oracle']) == (result['listener'], result['oracle'])),
            'Changed prefix, listener or oracle')
    if result['failed'] != 0:
        raise RecoveryMismatch('Recovery check failed for '+name)
    require(result.get('cursor'), 'Missing successful recovery cursor for '+name)
    return result


def review_publications(latest, seen, prior, check):
    """Check both independent archives before stopping on game mismatches."""
    failed = []
    for name, publication in latest.items():
        try:
            result = advance(seen.get(name, prior.get(name)), name, publication, check,
                             resuming=name not in seen)
        except RecoveryMismatch:
            failed.append(name)
            continue
        if result is not None:
            yield name, result
    if failed:
        raise RecoveryMismatch('Recovery check failed for '+', '.join(failed))


def watch(attempt, exe, pin, minutes, *, resume_from=None):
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

    prior = (cursors(resume_from.read_text(), attempt.name, names, pin, review.oracle_hash())
             if resume_from else {})
    seen = {}
    campaign = attempt/'campaign.log'
    deadline = time.monotonic()+minutes*60
    while True:
        # A pinned successor only gets its campaign log when the GPUs transfer.
        latest = publications(campaign.read_text(), names) if campaign.exists() or not minutes else {}
        for name, result in review_publications(latest, seen, prior, check):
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
    parser.add_argument('--resume-from', type=Path, help='Earlier watcher log for this attempt and build')
    args = parser.parse_args()
    done = watch(args.attempt.resolve(strict=True), args.exe.resolve(strict=True), args.sha256, args.minutes,
                 resume_from=args.resume_from)
    print(json.dumps(dict(both_terminal=done)))
