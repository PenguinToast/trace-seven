import unittest

from click_recall import cut


class ClickBoundary(unittest.TestCase):
    def test_same_resets_until_second_main_in_round(self):
        # Pregame, Corp reactions, first menu and prompts, second menu,
        # another prompt, next Corp turn and a first menu after a skipped turn.
        clock = [(1,False),(1,False),(1,True),(1,False),(1,True),(1,False),(2,False),(4,True)]
        previous = last_main = None
        actions = []
        for turn,main in clock:
            actions.append([cut(a,previous,turn,last_main,main) for a in ('first','each')])
            previous = turn
            if main:
                last_main = turn
        self.assertEqual(actions,[[False,False],[False,False],[True,True],[False,False],
                                  [False,True],[False,False],[True,True],[True,True]])
