#!/usr/bin/env python3
"""Pre-render the launcher's fixed Persian texts into labels/*.png.

The launcher shapes text at run time with Pillow + libraqm (HarfBuzz). On a
system whose Pillow was built without libraqm it falls back to these images,
so the Persian UI still renders joined and right-to-left. Run this on a
machine WITH libraqm after changing any text (python3 tools/make_labels.py).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

import fruitcraft as fc  # noqa: E402


def main() -> int:
    if not fc.RAQM:
        sys.stderr.write("Pillow has no libraqm here: labels would be unshaped. Aborting.\n")
        return 1
    out = fc.LABELS_DIR
    os.makedirs(out, exist_ok=True)
    for old in os.listdir(out):
        if old.endswith(".png"):
            os.remove(os.path.join(out, old))
    specs = fc.fixed_label_specs()
    for text, font, size, rgb in specs:
        img = fc.render_text(text, font, size, rgb)
        img.save(os.path.join(out, fc.label_key(text, font, size, rgb)), optimize=True)
    print("%d labels written to %s" % (len(specs), out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
