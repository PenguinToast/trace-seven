"""Immutable identifiers for the E219 and E367 Scratch horizon studies."""
from heads_replicates import Study

# Also checked by the operator, which has no training dependencies.
LONG_QUEUE = 'cloud-horizon-e219'
LONG_LAUNCH = '85a1b722a25a9ec4389f8f7898d056ad3103d2e3c2e30a9b3fac1f62ff099183'
LONG_PLAN = 'ce12173a9eba42dc996b926afb2fb31beb91346661d5d92b016e00ef95729043'

HORIZON = Study(
    'cloud-horizon-e367', 'horizon', {'horizon-g': 479, 'horizon-h': 487}, 16, '.neural/progress-e367',
    {'control': {'runner_critic': [.95, 1.]}, 'longer': {'runner_critic': [.98, 1.]},
     'scaled': {'runner_critic': [.98, .66]}},
    '85a83974e42b9ca9c0ec02014a2fe93225aad3c4369f5d8620e1da6c6579f15e', '6a02302358ccccba726abe3df4711714e672dcf56c71d65051e4d5f805870ac1', '46efd962bb7b0803b56c24735e7266a9a819e8a24a428ca784f5a49dfbef5ecf')
HORIZON_WORKLOADS = {
    'horizon-g': 'a576f898f9032260f30c303eb9f5ec7f011e1ffb4037003e72310bf909019c03',
    'horizon-h': '8c52a912bcb9fbd3b4619c0312c564802d9b4d3189459151b6e358115ed41dc0',
}
HORIZON_REGISTRATIONS = 'e567650ea3632df4468a9bb7dc435327ca389ffb94204bc7c5f471b80a1cec6f'
