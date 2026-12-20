"""E709. Concurrent collection for the fixed first reciprocal pair only.

League still authenticates both policy sources and the two transfer receipts.
The production duplex clock deliberately rejects this collector schedule.
"""
import math

from duplex_worker import _Gate, PHASES
from reciprocal import roles
from stream_fixture import require


class CrossGate(_Gate):
    """Replace just the preceding collector's tail signal on a crossed visit."""

    def __init__(self, folder, slot, starts, serial, deadline, cuda):
        require(serial is False, 'Crossed collection needs two concurrent workers')
        self.frozen = tuple(starts) == (1, 1)
        super().__init__(folder, slot, starts, serial, deadline, cuda)

    def _sources(self):
        previous = 2 * (self.index // 2 - 1)
        if self.frozen and previous == 0:
            # E689 update zero was already authenticated before either spawn.
            return 0.
        return super().wait(f'saved-{previous}') + super().wait(f'saved-{previous+1}')

    def wait(self, key):
        if self.step == 0 and key == f'collected-{self.index-1}' and roles(self.index // 2):
            return self._sources()
        # In particular, B's learning still waits for A's published update.
        return super().wait(key)

    def event(self, name):
        # The base gate skips wait() entirely for the first worker. A later
        # visit must never inherit the opening exception on a fresh launch.
        if self.index == self.first and self.step == 0 and name == 'rollout' and roles(self.index // 2):
            self._sources()
        super().event(name)


def _number(value):
    return type(value) in (int, float) and math.isfinite(value)


def _lane(run, handoffs, slot, start, end):
    index = 2 + slot
    require(isinstance(run, dict) and _number(run.get('spawn')) and _number(run.get('finished'))
            and start <= run['spawn'] < run['finished'] <= end, 'Invalid worker lifetime')
    streams = run.get('streams')
    require(isinstance(streams, dict) and set(streams) == {'actor', 'ppo'}
            and all(isinstance(pair, list) and len(pair) == 2 and all(type(n) is int for n in pair)
                    and pair[0] > 1 and pair[1] == 1 for pair in streams.values())
            and streams['ppo'][0] <= 3, 'Wrong crossed CUDA capture streams')
    events = run.get('events')
    require(isinstance(events, list) and len(events) == len(PHASES), 'Expected exactly one update')
    previous = run['spawn']
    clocks = {}
    for phase, event in zip(PHASES, events, strict=True):
        require(isinstance(event, dict) and type(event.get('index')) is int and event['index'] == index
                and event.get('event') == phase and _number(event.get('clock'))
                and previous < event['clock'] <= run['finished'] and _number(event.get('wait_s'))
                and 0 <= event['wait_s'] <= event['clock'] - previous
                and (event['wait_s'] == 0 or (phase == 'learning' and slot == 1))
                and type(event.get('reserved')) is int and event['reserved'] >= 0,
                'Incorrect crossed phase, wait or clock')
        previous = clocks[phase] = event['clock']
    require(isinstance(handoffs, list) and len(handoffs) == 1 and isinstance(handoffs[0], dict),
            'Expected one primary handoff')
    window = handoffs[0]
    require(all(type(window.get(key)) is int for key in ('index', 'released_at', 'tail_frames', 'tail_rows'))
            and window['index'] == index and 0 < window['released_at'] <= 32 and window['tail_frames'] > 0
            and window['released_at'] + window['tail_frames'] - 1 <= window['tail_rows']
            <= window['released_at'] * window['tail_frames'], 'Invalid crossed tail')
    require(_number(window.get('primary_end')) and _number(window.get('verified'))
            and clocks['collected'] <= window['primary_end'] <= window['verified']
            <= clocks['learning'] - events[2]['wait_s'], 'Invalid primary or verification time')
    return dict(**clocks, primary_end=window['primary_end'])


def timing(info, runs, end, unix_end, windows):
    """Validate without consuming or normalizing any of the measured evidence."""
    require(isinstance(info, dict) and info.get('cross_pilot') is True and info.get('serial') is False
            and info.get('starts') == [1, 1] and all(type(x) is int for x in info['starts'])
            and type(info.get('rounds')) is int and info['rounds'] == 2
            and info.get('tail_release') is True and info.get('early_release') is True
            and info.get('fresh') == 'graph' and info.get('delivery') is True
            and isinstance(runs, list) and isinstance(windows, list)
            and len(runs) == len(windows) == 2, 'Expected one crossed update from two frozen openings')
    require(all(_number(t) for t in (info.get('start'), info.get('unix_start'), end, unix_end))
            and end > info['start'] and unix_end > info['unix_start'], 'Invalid pilot clock')
    a, b = [_lane(runs[slot], windows[slot], slot, info['start'], end) for slot in range(2)]
    # Count only overlapping full collection. Even the stock duplex gate
    # permits the other worker to start while the first tail is draining.
    overlap = min(a['collected'], b['collected']) - max(a['rollout'], b['rollout'])
    require(overlap > 0, 'No simultaneous crossed collection')
    # The second verified timestamp can be later than A's learner entry.
    # Mutual receipt checks precede both timestamps inside League.exchange.
    require(max(a['primary_end'], b['primary_end']) <= a['learning'] and a['saved'] <= b['learning'],
            'Learning before both primaries finished or overlapping learners')
    return dict(seconds=end-info['start'], simultaneous_s=overlap,
                rollout_to_second_save_s=b['saved']-min(a['rollout'], b['rollout']),
                launch_to_second_save_s=b['saved']-info['start'])
