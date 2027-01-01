"""Regression checks on unscaled renderer output. No captures of the user desktop."""
from pathlib import Path
from PIL import Image, ImageChops
from statistics import median
from concurrent.futures import ThreadPoolExecutor
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
shots = root / "results/os1100"
exe = root / "out/shell/Aether Bar.exe" if len(sys.argv)==1 else Path(sys.argv[1]).resolve(strict=True)


def frame(*args):
    raw = subprocess.check_output([exe,"--stream-bar","--desktop-preview",*args],timeout=30)
    bounds=(1920,1200) if "--desktop-native-preview" in args else (1280,720)
    assert len(raw)==bounds[0]*bounds[1]*4
    return Image.frombytes("RGB",bounds,raw,"raw","BGRX")


def frames(*lists):
    """Several pictures at once. They are not timed, so they may share the GPU."""
    with ThreadPoolExecutor(3) as pool:
        return list(pool.map(lambda args:frame(*args),lists))


def dock(image,empty,alone=None):
    """Measure the rail against an identical frame without dock, at rest.

    Ignore the low-opacity outer drop shadow. Measure the rim at the centre
    lines. A difference of at least 15 levels is needed on one RGB channel.
    """
    w,h=image.size
    y0=h-({720:30,1200:37}[h])
    diff=ImageChops.difference(image,empty)
    mask=diff.load()
    # The rim is a sharp step. The drop shadow outside of it is a slow ramp, which
    # can also pass the threshold where it falls on bright smoke.
    level=[max(mask[x,y0]) for x in range(w)]
    lefts=[x for x in range(1,w//2) if level[x]>=15 and level[x]-level[x-1]>=10]
    rights=[x for x in range(w//2,w-1) if level[x]>=15 and level[x]-level[x+1]>=10]
    left,right=lefts[0],rights[-1]
    if alone:
        # The shadow of the dock also darkens the rims of the pills next to it.
        # Those rims stand at equal distances from the centre too, so every centred
        # pair is a candidate. The caller requires the size of the dock alone, and
        # that everything between its edges is the same picture.
        pairs=[(b-a,a,b) for a in lefts for b in rights if abs(a+b+1-w)<=4]
        assert pairs,(lefts[:4],rights[-4:])
        _,left,right=min(pairs,key=lambda p:abs(p[0]+1-alone[0]))
    # The smoke around the dock flows differently without it, so what lies outside
    # says nothing. Look from the middle outwards for the first sharp step behind
    # the icons, and take the median of the cross-sections between the end caps.
    tops,bottoms=[],[]
    near={720:17,1200:21}[h]
    for x in range(left+(right-left)//6,right-(right-left)//6,3):
        column=[max(mask[x,y]) for y in range(h)]
        fall=lambda ys,d:next((y for y in ys if column[y]>=15 and column[y]-column[y+d]>=10),None)
        top=fall(range(y0-near,h-105,-1),-1)
        bottom=fall(range(y0+near,h-1),1)
        if top and bottom:
            tops.append(top)
            bottoms.append(bottom)
    assert len(tops)>20
    top,bottom=round(median(tops)),round(median(bottoms))
    assert abs(left+right+1-w)<=4,(left,right,w)
    assert top<y0<bottom and bottom<h-4,(top,bottom,h)
    return right-left+1,bottom-top+1


def emit(name,im):
    w,h=im.size
    im.save(shots/(name+".png"))
    # This is a region of the raw preview at 1:1, without rescaling or filtering.
    im.crop((w//2-428,h-164,w//2+428,h)).save(shots/(name+"-dock.png"))


def tonal_steps(image,x0,y0,x1,y1):
    # Check for intermediate edge colors. This does not score perceived sharpness.
    colors=set()
    pixels=image.load()
    for y in range(y0,y1):
        for x in range(x0,x1):
            r,g,b=pixels[x,y]
            if 62<g<220:
                colors.add(g)
    return len(colors)


if __name__=="__main__":
    shots.mkdir(parents=True,exist_ok=True)
    for options in ([],["--desktop-native-preview"]):
        w,h=(1920,1200) if options else (1280,720)
        variants=set()
        for i,name in enumerate(("native","volume","silver")):
            base=[*options,"--dock-style="+str(i)]
            # The pills beside the dock move with its width, and are gone as well
            # in minimal mode.
            desk,empty,bare,minimal,touch=frames(
                (*base,"--rest"),
                (*base,"--rest","--without-dock"),
                (*base,"--rest","--without-dock","--dock-only"),
                (*base,"--rest","--dock-only"),
                (*base,"--touch","--dock-slot=4"))
            alone=dock(minimal,bare)
            bounds=dock(desk,empty,alone)
            assert all(abs(a-b)<=2 for a,b in zip(bounds,alone)),(bounds,alone)
            assert bounds[0]*bounds[1]<w*h*.034
            half=bounds[0]//2-24
            # Smoke flows around what stands in it, so around the dock it differs
            # without the pills. The body and its icons have to be the same.
            low,high=(12,45) if h==720 else (15,56)
            inner=(w//2-half,h-high,w//2+half,h-low)
            shift=ImageChops.difference(desk.crop(inner),minimal.crop(inner))
            assert max(top for _,top in shift.getextrema())<=24,shift.getextrema()
            assert desk.tobytes()[:w*365*3]!=minimal.tobytes()[:w*365*3]
            icons=tonal_steps(desk,w//2-bounds[0]//2+30,h-(52 if h==720 else 65),w//2+10,h-14)
            clock=tonal_steps(desk,60,100,235,171) if h==720 else tonal_steps(desk,76,125,305,211)
            assert min(icons,clock)>35
            variants.add(desk.crop((0,h-95,w,h)).tobytes())
            if h==1200:
                emit(name+"-rest",desk)
                emit(name+"-touch",touch)
            print("PASS",name,w,h,"dock bounds",bounds,"coverage of screen %.2f%%"%(bounds[0]*bounds[1]*100/(w*h)),
                  "midtones on clock and icons",clock,icons,flush=True)
        assert len(variants)==3
    for mode in range(4):
        # Without the pills, whose rims the shadow of the dock reaches.
        args=["--preset="+str(mode),"--dock-style="+str(mode%3),"--rest","--dock-only"]
        live,bare,still,plain=frames(
            args,[*args,"--without-dock"],
            [*args,"--static-desktop"],[*args,"--static-desktop","--without-dock"])
        assert live.tobytes()!=still.tobytes()
        gpu_bounds=dock(live,bare)
        cpu_bounds=dock(still,plain)
        # The lit rim has the colour of the cold smoke behind it, so an edge can be
        # read up to two pixels further in. The static picture is dark there.
        assert all(abs(a-b)<=4 for a,b in zip(gpu_bounds,cpu_bounds)),(gpu_bounds,cpu_bounds)
        print("PASS preset",mode,"GPU and static",gpu_bounds,cpu_bounds)
    # A panel ends above the strip. Below its lower edge only the smoke may change,
    # so the ink of the strip has to be the same in both pictures.
    for opt in ("--start-preview","--tray-preview","--today-preview"):
        full=frame("--rest")
        panel=frame("--rest",opt)
        assert panel.tobytes()!=full.tobytes()
        ink=[(x,y) for y in range(720-50,720-10) for x in range(1280) if min(full.getpixel((x,y)))>225]
        assert len(ink)>400,len(ink)
        same=sum(max(abs(a-b) for a,b in zip(full.getpixel(p),panel.getpixel(p)))<24 for p in ink)
        assert same>len(ink)*.97,(same,len(ink))
        print("PASS",opt,"leaves the strip clear",same,len(ink))
