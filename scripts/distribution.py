"""Build, checksum and exercise a native constel ZIP on its target host."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = re.search(r'^version = "([^"]+)"', (ROOT/"Cargo.toml").read_text(), re.M)[1]
TARGETS = {("Darwin","arm64"):"aarch64-apple-darwin", ("Linux","x86_64"):"x86_64-unknown-linux-gnu",
           ("Windows","AMD64"):"x86_64-pc-windows-msvc"}
TARGET = TARGETS.get((platform.system(), platform.machine()))
EXE = "constel.exe" if os.name == "nt" else "constel"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def package(binary, out):
    if not TARGET:
        raise ValueError("unconfigured native platform")
    out.mkdir(parents=True, exist_ok=True)
    path = out/f"constel-{VERSION}-{TARGET}.zip"
    with zipfile.ZipFile(path,"w",zipfile.ZIP_DEFLATED) as z:
        z.write(binary, EXE)
        z.write(ROOT/"LICENSE","LICENSE")
        z.writestr("VERSION", f"{VERSION}\n{TARGET}\n")
        z.writestr("INSTALL.md", f"Extract the archive and place {EXE} in a directory on PATH. On Unix run chmod +x constel. Run constel init and then constel render --from-file examples/activity.json.\n")
    path.with_suffix(".zip.sha256").write_text(f"{digest(path)}  {path.name}\n")
    return path


def smoke(binary, root):
    def run(*args):
        return subprocess.check_output([binary,*args],cwd=root,text=True)
    assert run("--version").strip().endswith(" "+VERSION)
    run("init")
    snapshot = "examples/activity.json"
    run("render","--from-file",snapshot)
    assert "<svg" in (root/"constellation.svg").read_text()
    a=json.loads((root/snapshot).read_text())
    stats=json.loads(run("stats","--from-file",snapshot,"--json"))
    assert stats["repos_total"]==len(a["repos"])
    repo=a["repos"][0]["name"]
    assert repo in run("explain",repo,"--from-file",snapshot,"--json")
    run("card","--from-file",snapshot)
    assert (root/"constellation-card.png").read_bytes().startswith(b"\x89PNG")
    run("timelapse","--from-file",snapshot,"--frames","2","--scale","0.25")
    from PIL import Image
    with Image.open(root/"constellation-year.gif") as im:
        assert im.n_frames==2 and im.size==(300,158)
        for i in range(im.n_frames):
            im.seek(i)
            im.load()
            assert im.info["duration"]==200
    server=subprocess.Popen([binary,"preview","--from-file",snapshot,"--port","0"],cwd=root,stdout=subprocess.PIPE,text=True)
    try:
        url=server.stdout.readline().strip()
        assert url.startswith("http://127.0.0.1:")
        with urllib.request.urlopen(url+"sky.svg",timeout=5) as response:
            assert response.read()==(root/"constellation.svg").read_bytes()
    finally:
        server.terminate()
        server.wait(timeout=10)
    print(f"{TARGET}: {VERSION} passed installed user journey",flush=True)


def verify(path):
    if path.name!=f"constel-{VERSION}-{TARGET}.zip":
        raise ValueError("version or platform mismatch")
    if path.with_suffix(".zip.sha256").read_text().strip()!=f"{digest(path)}  {path.name}":
        raise ValueError("checksum mismatch")
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)
        with zipfile.ZipFile(path) as z:
            if set(z.namelist())!={EXE,"LICENSE","INSTALL.md","VERSION"} or z.read("VERSION").decode()!=f"{VERSION}\n{TARGET}\n":
                raise ValueError("incomplete distribution")
            z.extractall(root)
        binary=root/EXE
        binary.chmod(0o755)
        consumer=root/"clean consumer"
        consumer.mkdir()
        smoke(binary,consumer)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--binary",type=Path)
    parser.add_argument("--out",type=Path,default=Path("dist"))
    parser.add_argument("--verify",type=Path)
    opts=parser.parse_args()
    verify(opts.verify or package(opts.binary,opts.out))
