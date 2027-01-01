"""Take the icon out of a program and write it as an .ico file.

The mark is drawn once, in src/emblem.rs. The build script puts it into the
programs, and the installer gets the same pictures from there."""
import ctypes as c
import struct
import sys
from pathlib import Path


def save(program, target):
    k = c.WinDLL("kernel32", use_last_error=True)
    k.LoadLibraryExW.restype = k.FindResourceW.restype = c.c_void_p
    k.LoadResource.restype = k.LockResource.restype = c.c_void_p
    k.LoadLibraryExW.argtypes = [c.c_wchar_p, c.c_void_p, c.c_uint32]
    k.FindResourceW.argtypes = [c.c_void_p] * 3
    k.LoadResource.argtypes = k.SizeofResource.argtypes = [c.c_void_p] * 2
    k.LockResource.argtypes = k.FreeLibrary.argtypes = [c.c_void_p]
    module = k.LoadLibraryExW(str(program), None, 0x22)
    assert module, c.get_last_error()

    def read(kind, number):
        found = k.FindResourceW(module, number, kind)
        assert found, (kind, number)
        size = k.SizeofResource(module, found)
        return c.string_at(k.LockResource(k.LoadResource(module, found)), size)

    try:
        group = read(14, 1)
        count = struct.unpack_from("<H", group, 4)[0]
        entries = [struct.unpack_from("<8sIH", group, 6 + 14 * i) for i in range(count)]
        pictures = [read(3, number) for _, _, number in entries]
    finally:
        k.FreeLibrary(module)
    out = group[:6]
    at = 6 + 16 * count
    for (head, _, _), data in zip(entries, pictures):
        out += head + struct.pack("<II", len(data), at)
        at += len(data)
    Path(target).write_bytes(out + b"".join(pictures))
    return count


if __name__ == "__main__":
    print(save(*sys.argv[1:]), "sizes")
