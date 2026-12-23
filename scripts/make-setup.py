#!/usr/bin/env python3
"""Windows packaging helpers (run on any OS; CI runs them on the Windows runner
after the engine's icon was replaced).

  make-setup.py zip <folder containing Fruitcraft/> <out.zip>
      zips Fruitcraft/ (deflate) - the portable Windows package

  make-setup.py setup <fruitcraft-setup.exe> <package.zip> <out-setup.exe>
      appends the package to the setup program:
      [program][zip][zip length: u64 little endian][b"FCSETUP\\0"]
      (read by installer/windows/src/payload.rs)

  make-setup.py check <setup.exe>
      prints the program and package sizes and lists the package
"""
import os
import struct
import sys
import zipfile

MAGIC = b"FCSETUP\0"


def make_zip(src_parent, out):
    root = os.path.join(src_parent, "Fruitcraft")
    if not os.path.isdir(root):
        raise SystemExit("no Fruitcraft/ folder in " + src_parent)
    if os.path.exists(out):
        os.remove(out)
    n = 0
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames.sort()
            for f in sorted(filenames):
                full = os.path.join(dirpath, f)
                rel = os.path.relpath(full, src_parent).replace(os.sep, "/")
                if f.startswith(".fruitcraft-write-test"):
                    continue
                z.write(full, rel)
                n += 1
    print("%s: %d files, %d bytes" % (out, n, os.path.getsize(out)))


def make_setup(stub, package, out):
    with open(stub, "rb") as f:
        program = f.read()
    if program.endswith(MAGIC):
        raise SystemExit(stub + " already carries a package")
    with open(package, "rb") as f:
        data = f.read()
    zipfile.ZipFile(package).testzip()
    with open(out, "wb") as f:
        f.write(program)
        f.write(data)
        f.write(struct.pack("<Q", len(data)))
        f.write(MAGIC)
    print("%s: program %d + package %d bytes" % (out, len(program), len(data)))


def check(setup):
    with open(setup, "rb") as f:
        f.seek(-16, 2)
        foot = f.read(16)
        total = f.tell()
    if foot[8:] != MAGIC:
        raise SystemExit("no package in " + setup)
    (n,) = struct.unpack("<Q", foot[:8])
    print("program %d bytes, package %d bytes" % (total - 16 - n, n))


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    cmd = sys.argv[1]
    if cmd == "zip" and len(sys.argv) == 4:
        make_zip(sys.argv[2], sys.argv[3])
    elif cmd == "setup" and len(sys.argv) == 5:
        make_setup(sys.argv[2], sys.argv[3], sys.argv[4])
    elif cmd == "check" and len(sys.argv) == 3:
        check(sys.argv[2])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
