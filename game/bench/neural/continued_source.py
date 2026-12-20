"""E689. Audited E686 ordinary parents and the next 72 updates per learner."""
from pathlib import Path

ROUNDS = 72
SEEDS = dict(a=1021, b=1031)
PINS = dict(a='3857853a2eeb6f6c95ed9672e5e5862ad3cfda54c374e88a46c39fd635747648',
            b='f8172796afa4de03a69fc6b49bc8667dbb4556a448c134d146d33a8d696c21ff')
ROOT = Path('.neural/continued-e686/graph')
PARENTS = dict(
    a=dict(path=ROOT/'a-graph/0023.pt', update=24, adam_steps=136842,
           checkpoint='6fb6303ece9e1f3048c549d41a7d9d7a9d1b6154c0f88249296563d8312a6029'),
    b=dict(path=ROOT/'b-graph/0023.pt', update=24, adam_steps=137474,
           checkpoint='bee227d44c9479dc356ff1def637bd9eec31179f0149a7b05ed82d749203c95e'),
)
