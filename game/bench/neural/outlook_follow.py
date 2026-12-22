"""E1351. Give the matched planning test the next available Summit handoff.

Use this on the same retained lease only. The unrelated long continuation
cannot claim the same predecessor once this experiment starts.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import outlook_plan as plan
import outlook_results
import stream_follow as follow
import traverse_follow as summit
from traverse_follow import origin, prior, storage, terminal


def available():
    require(plan.handoff is summit.plan.parents and not list(summit.plan.TARGET.glob('attempt-*')),
            'Summit already assigned to scaling')


def inputs():
    available()
    require(plan.PLAN and plan.LAUNCH and plan.parents.PARENTS and plan.handoff.PARENTS
            and plan.handoff.REPORT and follow.d.digest(regular(origin()/'selection.json')) == summit.SELECTION
            and plan.build(origin(), check=True)['launch'] == plan.LAUNCH, 'Changed Outlook parents or package')


def contract(folder, receipt, instance, after):
    available()
    return summit.successor(folder, receipt, instance, after, plan.TARGET)


def gate(folder, receipt, key, instance, after):
    require(key and key == plan.LAUNCH, 'Wrong Outlook plan')
    terminal(*contract(folder, receipt, instance, after))
    inputs()
    summit.admit(folder, receipt, instance, after, 'outlook')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(plan.LAUNCH and outlook_results.protocol().launch == plan.LAUNCH, 'Missing Outlook reader')
    terminal(*contract(folder, receipt, instance, after))
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='outlook', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Outlook training', result['games'], flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--after', type=Path, required=True)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--instance', type=int, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    cli.add_argument('--resume-wait', action='store_true')
    launch(**vars(cli.parse_args()))
