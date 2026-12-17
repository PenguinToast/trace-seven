"""Synthetic Kineto records. No torch import, inference or GPU required."""
import json
import unittest

from timeline import summarize


def event(cat, name, ts, dur, **args):
    return dict(ph='X', cat=cat, name=name, ts=ts, dur=dur, args=args)


def step(i, ts, dur):
    return event('user_annotation', f'ProfilerStep#{i}', ts, dur)


class TimelineTest(unittest.TestCase):
    def test_union_across_streams_separates_work_overlap_memset_and_gaps(self):
        events = [
            step(6, 0, 20), step(7, 25, 10),
            event('kernel', 'ampere_gemm', 2, 6, stream=1),
            event('kernel', 'reduce_kernel', 5, 5, stream=2),
            event('gpu_memcpy', 'Memcpy HtoD (Pinned -> Device)', 7, 5, bytes=512),
            event('gpu_memcpy', 'Memcpy DtoD', 9, 2, bytes='12'),
            event('gpu_memset', 'Memset', 16, 3, bytes=128),
            event('kernel', 'ignored between steps', 20, 5),
            event('kernel', 'cutlass::gemm', 26.25, 2.5),
            event('gpu_memcpy', 'Memcpy DtoH', 29, 1, bytes=8),
            event('cuda_runtime', 'cudaMemcpyAsync', 0, 35, bytes=5000),
            event('gpu_user_annotation', 'ProfilerStep#6', 0, 35),
        ]
        r = summarize({'traceEvents': events[::-1]}, top=2)
        self.assertEqual(r['status'], 'ok')
        self.assertEqual((r['step_ids'], r['duration_us']), ([6, 7], 30))
        self.assertEqual((r['kernel_busy_us'], r['kernel_work_us']), (10.5, 13.5))
        self.assertEqual((r['copy_us'], r['kernel_copy_overlap_us'], r['memset_us']), (6, 3, 3))
        self.assertEqual((r['gpu_busy_us'], r['idle_us'], r['idle_gaps']), (16.5, 13.5, 6))
        self.assertEqual((r['gpu_busy_pct'], r['kernel_busy_pct']), (55, 35))
        self.assertEqual((r['leading_idle_us'], r['trailing_idle_us']), (3.25, 6))
        self.assertEqual(r['steps'][0]['idle_us'], 7)
        self.assertEqual(r['largest_gaps'], [dict(step=7, offset_us=5, duration_us=5),
                                            dict(step=6, offset_us=12, duration_us=4)])
        self.assertEqual(r['known_bytes'], dict(HtoD=512, DtoD=12, DtoH=8))
        self.assertEqual(r['transfer_bytes'], 532)
        self.assertEqual([(k['category'], k['work_us']) for k in r['kernel_categories']],
                         [('matrix', 8.5), ('reduction', 5)])
        json.dumps(r, allow_nan=False)

    def test_boundary_spanning_transfers_count_once_and_partial_bytes_remain_unknown(self):
        events = [step(8, 0, 10), step(9, 10, 10), step(10, 20, 10),
                  event('kernel', 'softmax', -3, 15),
                  event('gpu_memcpy', 'Memcpy DtoH', 8, 4, bytes=128),
                  event('gpu_memcpy', 'Memcpy DtoH', 14, 1)]
        r = summarize(events)
        self.assertEqual((r['copies'], r['known_bytes']), ({'DtoH': 2}, {'DtoH': 128}))
        self.assertEqual((r['kernel_busy_us'], r['copy_us'], r['kernel_copy_overlap_us']), (12, 5, 4))
        self.assertIsNone(r['transfer_bytes'])
        self.assertEqual(r['steps'][2]['idle_us'], 10)
        self.assertEqual(r['idle_gaps'], 3)
        self.assertEqual(r['largest_gaps'][0]['duration_us'], 10)
        clipped = summarize(events, skip=1)
        self.assertEqual((clipped['step_ids'], clipped['kernel_busy_us']), ([9, 10], 2))
        self.assertEqual((clipped['known_bytes'], clipped['unknown_or_partial_copies']), ({}, 2))

    def test_no_idle_claim_from_cpu_only_missing_or_malformed_capture(self):
        events = [step(7, 1, 3), event('cuda_driver', 'cuLaunchKernel', 1, 2),
                  event('kernel', 'outside', 5, 3), event('kernel', 'invalid', 2, 0)]
        self.assertEqual(summarize(events, skip=1)['status'], 'no_steps')
        r = summarize(events)
        self.assertEqual(r['status'], 'no_cuda_events')
        self.assertNotIn('idle_pct', r)
        events.append(event('gpu_memcpy', 'Memcpy HtoD', 2, 1, bytes=0))
        r = summarize(events)
        self.assertEqual(r['status'], 'no_cuda_kernels')
        self.assertNotIn('idle_pct', r)
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            summarize(events + [step(8, 2, 2)])
        with self.assertRaisesRegex(ValueError, 'one GPU'):
            summarize(events + [event('kernel', 'gemm', 1, 1, device=1)])


if __name__ == '__main__':
    unittest.main()
