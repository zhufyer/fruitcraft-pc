"""Unit tests for the Linux launcher (no display, no Wine needed).

    python3 -m unittest discover -s launcher/linux/tests
"""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import fruitcraft as fc  # noqa: E402


class SettingsTest(unittest.TestCase):
    def test_defaults_and_roundtrip(self):
        with tempfile.TemporaryDirectory() as d:
            prof, pref = os.path.join(d, "profiles"), os.path.join(d, "cfg", "server.txt")
            s = fc.Settings(prof, pref)
            self.assertEqual((s.selected, s.server, s.first_free()), (1, "auto", 1))
            s.save_profile(2, "  سارا\n")
            s.save_selected(2)
            s.save_server("global")
            again = fc.Settings(prof, pref)
            self.assertEqual(again.display_name(2), "سارا")
            self.assertEqual((again.selected, again.server, again.first_free()), (2, "global", 1))

    def test_legacy_server_digits(self):
        self.assertEqual(fc.parse_server("0"), "mycountry")
        self.assertEqual(fc.parse_server("2\n"), "global")
        self.assertEqual(fc.parse_server("junk"), "auto")

    def test_clean_name(self):
        self.assertEqual(fc.clean_name("a\tb"), "a b")
        self.assertEqual(len(fc.clean_name("x" * 99)), fc.MAX_NAME)


class ServerTest(unittest.TestCase):
    def test_resolve(self):
        self.assertEqual(fc.resolve_server("mycountry", False, lambda s: False), ("mycountry", False))
        self.assertEqual(fc.resolve_server("auto", True, lambda s: True), ("mycountry", True))
        self.assertEqual(fc.resolve_server("auto", True, lambda s: s == "global"), ("global", True))
        self.assertEqual(fc.resolve_server("auto", False, lambda s: False), ("global", False))


class LayoutTest(unittest.TestCase):
    def test_rtl_and_hits(self):
        xs = [fc.card_rect(n)[0] for n in range(1, 5)]
        self.assertEqual(xs, sorted(xs, reverse=True))
        x, y, w, h = fc.button_rect("start")
        self.assertEqual(fc.hit_test(x + 1, y + 1), ("start", None))
        self.assertIsNone(fc.hit_test(1, 1))
        self.assertEqual(fc.next_profile(4, True), 1)
        self.assertEqual(fc.next_profile(1, False), 4)

    def test_prerendered_labels_complete(self):
        missing = [t for t, f, s, c in fc.fixed_label_specs()
                   if not os.path.isfile(os.path.join(fc.LABELS_DIR, fc.label_key(t, f, s, c)))]
        self.assertEqual(missing, [], "run tools/make_labels.py")


class UpdateTest(unittest.TestCase):
    def test_versions(self):
        self.assertTrue(fc.is_newer("0.2.3", "0.2.2"))
        self.assertTrue(fc.is_newer("v0.10", "0.9.9"))
        self.assertFalse(fc.is_newer("0.2.2", "0.2.2"))
        self.assertFalse(fc.is_newer("0.2.2-beta", "0.2.2"))

    def test_manifest_and_verified_download(self):
        import hashlib
        import http.server
        import json
        import threading
        os.environ["no_proxy"] = os.environ["NO_PROXY"] = "127.0.0.1,localhost"
        data = os.urandom(5000)
        sha = hashlib.sha256(data).hexdigest()
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "fruitcraft-v9.0.0-linux.zip"), "wb") as f:
                f.write(data)
            handler = lambda *a, **k: http.server.SimpleHTTPRequestHandler(*a, directory=d, **k)  # noqa: E731
            httpd = http.server.HTTPServer(("127.0.0.1", 0), handler)
            httpd.RequestHandlerClass.log_message = lambda *a: None
            threading.Thread(target=httpd.serve_forever, daemon=True).start()
            port = httpd.server_address[1]
            try:
                good = "http://127.0.0.1:%d/fruitcraft-v9.0.0-linux.zip" % port
                dead = "http://127.0.0.1:1/fruitcraft-v9.0.0-linux.zip"
                m = fc.parse_manifest(json.dumps({"version": "v9.0.0", "notes_fa": "x",
                                                  "linux": {"zip_url": dead, "zip_fallback_url": good,
                                                            "sha256": sha, "size": len(data)}}))
                self.assertEqual(m["version"], "9.0.0")
                self.assertEqual(m["linux"]["urls"], [dead, good])
                out = os.path.join(d, "out")
                path = fc.download_verified(m["linux"], out)
                with open(path, "rb") as f:
                    self.assertEqual(f.read(), data)
                bad = dict(m["linux"], sha256="0" * 64, urls=[good])
                with self.assertRaises(OSError):
                    fc.download_verified(bad, os.path.join(d, "out2"))
                self.assertFalse(os.path.exists(os.path.join(d, "out2", "fruitcraft-v9.0.0-linux.zip")))
            finally:
                httpd.shutdown()
        self.assertIsNone(fc.parse_manifest("{"))
        self.assertIsNone(fc.parse_manifest('{"linux": {}}'))
        m = fc.parse_manifest('{"version": "1.0", "linux": {"zip_url": "http://evil/x.zip"}}')
        self.assertIsNone(m["linux"])

    def test_switch(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "update.txt")
            self.assertTrue(fc.update_enabled(p))
            with open(p, "w") as f:
                f.write("off\n")
            self.assertFalse(fc.update_enabled(p))


if __name__ == "__main__":
    unittest.main()
