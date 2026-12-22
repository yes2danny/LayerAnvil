from io import BytesIO
from threading import BoundedSemaphore
from unittest import TestCase
from unittest.mock import Mock, patch

from forge import discover, studio
from tools.benchmark_discover import sample


class DiscoverUploadTests(TestCase):
    def handler(self, payload):
        handler = object.__new__(studio.Handler)
        handler.rfile = BytesIO(payload)
        handler.connection = Mock()
        handler.path = "/discover/review"
        return handler

    def test_large_project_auto_closes_after_review(self):
        data = sample(3)
        handler = self.handler(data)
        with patch("forge.discover.review", wraps=discover.review) as review:
            handler.read_review(len(data))
            temp = review.call_args.args[0]
            self.assertTrue(temp.closed)
            handler.connection.settimeout.assert_called_once_with(15)

    def test_small_project_avoids_disk(self):
        data = sample(1)
        with patch("forge.studio.TemporaryFile") as temp:
            self.handler(data).read_review(len(data))
            temp.assert_not_called()

    def test_short_requests_do_not_read_as_valid_projects(self):
        for size in (500, studio.IN_MEMORY_REVIEW + 1):
            with self.assertRaisesRegex(ValueError, "Incomplete upload"):
                self.handler(b"abc").read_review(size)

    def test_limited_capacity_and_slot_release(self):
        handler = self.handler(b"xyz")
        handler.server = Mock(url="http://127.0.0.1:9050")
        handler.headers = Mock()
        handler.headers.get_content_type.return_value = "application/octet-stream"
        handler.headers.get.side_effect = {
            "Origin": handler.server.url,
            "Content-Length": "3",
        }.get
        handler.read_review = Mock(side_effect=[TimeoutError(), OSError(), b"{}"])
        handler.send_error = Mock()
        handler.respond = Mock()
        with patch.object(studio, "review_slots", BoundedSemaphore(1)) as slots:
            with slots:
                handler.do_POST()
                self.assertEqual(handler.send_error.call_args.args[0], 503)
                handler.read_review.assert_not_called()
            for code in (408, 500):
                handler.do_POST()
                self.assertEqual(handler.send_error.call_args.args[0], code)
            handler.do_POST()
            handler.respond.assert_called_once_with(b"{}", "application/json")
