"""SSH deadlines with a fake monotonic clock, socket, and remote worker."""
from pathlib import Path
import socket
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_train as train
import cloud_vast as vast


class StallTests(unittest.TestCase):
    def setUp(self):
        self.now = 0.
        self.enterContext(patch.object(vast, 'time', SimpleNamespace(monotonic=lambda: self.now)))
        self.raw = Mock()
        self.raw.recv.side_effect = TimeoutError()
        self.raw.send.return_value = 16
        self.wire = vast._ProgressSocket(self.raw)

    def poll(self, seconds):
        self.now += seconds
        with self.assertRaises(TimeoutError):
            self.wire.recv(32)

    def test_idle_waits_and_completed_sftp_calls_have_no_receive_deadline(self):
        self.poll(7200)
        with self.wire.waiting(90):
            self.poll(89)
        self.poll(7200)
        with self.wire.waiting(90):
            self.poll(89)
        self.raw.shutdown.assert_not_called()

    def test_active_transfer_resets_on_receipts_and_write_progress(self):
        with self.wire.waiting(90):
            for _ in range(5):
                self.raw.send.side_effect = BlockingIOError()
                with self.assertRaises(BlockingIOError):
                    self.wire.send(b'data')
                self.poll(80)
                self.raw.send.side_effect = None
                self.assertEqual(self.wire.send(b'data'), 16)
                self.raw.recv.side_effect = [b'ack', TimeoutError()]
                self.assertEqual(self.wire.recv(32), b'ack')
        self.raw.shutdown.assert_not_called()

    def test_stuck_upload_breaks_packetizer_timeout_retry_on_one_transport_only(self):
        sibling = Mock()
        other = vast._ProgressSocket(sibling)
        self.raw.send.side_effect = TimeoutError()
        for second in (0, 89):
            self.now = second
            with self.assertRaises(TimeoutError):
                self.wire.send(b'data')
        self.now = 90
        with self.assertRaises(ConnectionAbortedError):
            self.wire.send(b'data')
        self.raw.shutdown.assert_called_once_with(socket.SHUT_RDWR)
        sibling.recv.return_value = b'other lane'
        self.assertEqual(other.recv(32), b'other lane')
        sibling.shutdown.assert_not_called()

    def test_negotiating_sftp_times_out_despite_keepalives_and_retries_the_pinned_host(self):
        class Transport:
            def __init__(self, sock):
                self.sock = sock

            def get_security_options(self):
                return SimpleNamespace(ciphers=[])

            def open_sftp_client(transport):
                self.wire = transport.sock
                self.poll(89)
                transport.sock.send(b'keepalive')
                self.now += 1
                transport.sock.recv(32)

        self.enterContext(patch.dict(sys.modules, paramiko=SimpleNamespace(
            Transport=Transport, SSHException=ConnectionError)))
        initial, replacement = MagicMock(), MagicMock()
        for client in (initial, replacement):
            client.get_transport.return_value.get_remote_server_key.return_value.fingerprint = 'pinned'
        initial.open_sftp.side_effect = vast._transport(self.raw).open_sftp_client
        files = replacement.open_sftp.return_value.__enter__.return_value
        files.open.return_value.__enter__.return_value.read.return_value = b'0'
        reconnect = Mock(return_value=replacement)
        save = Mock()
        self.assertIs(train.monitor(reconnect, initial, 'work', 'run', save), replacement)
        reconnect.assert_called_once_with(reconnect=True)
        self.raw.shutdown.assert_called_once_with(socket.SHUT_RDWR)
        save.assert_called_once()
        self.assertIs(save.call_args.args[0], replacement)

    def test_lost_exit_status_is_a_transport_failure_without_repeating_the_command(self):
        ssh = MagicMock()
        transport = ssh.get_transport.return_value
        transport.sock = self.wire
        channel = transport.open_session.return_value.__enter__.return_value
        channel.makefile.return_value.read.return_value = b''

        def lost_status():
            self.poll(119)
            self.now += 1
            with self.assertRaises(ConnectionAbortedError):
                self.wire.recv(32)
            return -1  # Paramiko wakes a pending status wait when the socket closes.

        channel.recv_exit_status.side_effect = lost_status
        with self.assertRaisesRegex(TimeoutError, 'stopped making progress'):
            train.execute(ssh, 'test-command')
        channel.exec_command.assert_called_once_with('test-command')
        self.raw.shutdown.assert_called_once_with(socket.SHUT_RDWR)
