"""E1301. Hold manager credit fixed and break only cross-turn plan continuity."""
from random import Random

from checkpoint_window import require
from option_clock import Clock


RESET = 'reset'


class Execution:
    """One manager draw per two-turn window in both arms.

    In the control, a private, uniformly random code replaces the executor's
    plan for the second round. Keep that code throughout this second round.
    No extra manager loss or action is introduced. The original plan can
    coincide by chance with the replacement (probability one quarter).
    """
    def __init__(self, mode, seed):
        self.reset = mode == RESET
        self.clock = Clock(2 if self.reset else mode, seed)
        self.independent = Random(seed+'/second')
        self.replacement = None

    def decide(self, turn, logp):
        plan, boundary, old = self.clock.choose(turn, logp)
        if boundary:
            self.replacement = self.independent.randrange(4)
        second = self.reset and turn > self.clock.anchor
        option = self.replacement if second else plan
        require(not boundary or plan == option, 'Manager lost its opening action')
        return option, boundary, old, plan
