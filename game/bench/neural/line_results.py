"""Review every line-credit marker against the original four Voyage schedules."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import line_plan as plan
from sustained_operator import readers
import voyage_window

worker = plan.worker
api = readers(plan, voyage_window, 'cloud-line-e1534',
              {'voyage-a': (2089, 2099), 'voyage-b': (2111, 2113)})
protocol, progress, report = api.protocol, api.progress, api.report
_inputs, _review, _training, _device, _checked = api.inputs, api.review, api.training, api.device, api.checked
