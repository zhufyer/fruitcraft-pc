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


if __name__ == "__main__":
    unittest.main()
