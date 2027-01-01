"""Encode frames from the real Rust renderer. No video or picture is used as an input."""
from pathlib import Path
import subprocess as sp
import shutil
encoder=shutil.which("ffmpeg")
if not encoder:
    from imageio_ffmpeg import get_ffmpeg_exe
    encoder=get_ffmpeg_exe()
dest=Path("results/v08")
dest.mkdir(parents=True,exist_ok=True)
for flag,size,fps,name in [("--stream-bar","800x520",60,"Aether-Bar")]:
    with sp.Popen(["target/release/aether-lab.exe",flag,"--compact"],stdout=sp.PIPE) as app:
        sp.run([encoder,"-loglevel","error","-y","-f","rawvideo","-pix_fmt","bgra","-s",size,
                "-framerate",str(fps),"-i","pipe:0","-an","-c:v","libx264","-preset","veryfast",
                "-crf","16","-pix_fmt","yuv420p","-movflags","+faststart",str(dest/(name+".mp4"))],
               stdin=app.stdout,check=True)
        assert app.wait(timeout=10)==0
