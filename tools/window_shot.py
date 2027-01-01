"""Copy what DWM composes for one window, DirectComposition content included."""
import ctypes as c
import ctypes.wintypes as w
from PIL import Image

u = c.WinDLL("user32")
g = c.WinDLL("gdi32")
for f in (u.GetDC, g.CreateCompatibleDC, g.CreateCompatibleBitmap, g.SelectObject):
    f.restype = c.c_void_p
u.GetDC.argtypes = [w.HWND]
u.ReleaseDC.argtypes = [w.HWND, c.c_void_p]
u.PrintWindow.argtypes = [w.HWND, c.c_void_p, w.UINT]
u.GetClientRect.argtypes = [w.HWND, c.POINTER(w.RECT)]
g.CreateCompatibleDC.argtypes = g.DeleteDC.argtypes = g.DeleteObject.argtypes = [c.c_void_p]
g.CreateCompatibleBitmap.argtypes = [c.c_void_p, c.c_int, c.c_int]
g.SelectObject.argtypes = [c.c_void_p, c.c_void_p]
g.GetDIBits.argtypes = [c.c_void_p, c.c_void_p, w.UINT, w.UINT, c.c_void_p, c.c_void_p, w.UINT]


def grab(hwnd):
    r = w.RECT()
    assert u.GetClientRect(hwnd, c.byref(r))
    width, height = r.right, r.bottom
    screen = u.GetDC(None)
    dc = g.CreateCompatibleDC(screen)
    bitmap = g.CreateCompatibleBitmap(screen, width, height)
    old = g.SelectObject(dc, bitmap)
    ok = u.PrintWindow(hwnd, dc, 2)
    g.SelectObject(dc, old)
    head = (c.c_uint32 * 10)(40, width, 2**32 - height, 1 | 32 << 16)
    data = c.create_string_buffer(width * height * 4)
    lines = g.GetDIBits(dc, bitmap, 0, height, data, head, 0)
    g.DeleteObject(bitmap)
    g.DeleteDC(dc)
    u.ReleaseDC(None, screen)
    return Image.frombuffer("RGBA", (width, height), data, "raw", "BGRA", 0, 1), bool(ok) and lines == height


def save(hwnd, path):
    image, ok = grab(hwnd)
    image = image.convert("RGB")
    image.save(path)
    print("shot", path, ok, image.getextrema(), flush=True)


def stack(windows, path):
    """Windows from back to front, put together as they lie on the screen.

    A copy of a window has no transparency. What is known of its shape stands in
    for it: `solid` is the margin around a body that hides what lies behind it,
    and everywhere else the lighter one of the two is taken.
    """
    from PIL import ImageChops, ImageDraw
    out, corner = None, None
    for hwnd, solid in windows:
        r = w.RECT()
        if not u.GetWindowRect(hwnd, c.byref(r)) or r.right <= r.left:
            continue  # it has dispersed in the meantime
        try:
            image = grab(hwnd)[0].convert("RGB")
        except AssertionError:
            continue
        if out is None:
            out, corner = image, (r.left, r.top)
            continue
        at = (r.left - corner[0], r.top - corner[1])
        under = out.crop((*at, at[0] + image.width, at[1] + image.height))
        both = ImageChops.lighter(under, image)
        if solid is not None:
            mask = Image.new("L", image.size)
            box = (solid, solid, image.width - solid, image.height - solid)
            ImageDraw.Draw(mask).rounded_rectangle(box, 34, fill=255)
            both.paste(image, mask=mask)
        out.paste(both, at)
    out.save(path)
    print("stack", path, flush=True)
