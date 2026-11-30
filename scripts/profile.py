"""Generate a complete, replaceable profile image directory on Linux or macOS."""
import ctypes
import os
from pathlib import Path
import subprocess
import sys
import tempfile

NAMES = ("dark", "light", "still")


def local(root, value):
    path = Path(value)
    if (not path.parts or path.is_absolute() or any(part.startswith(".") for part in path.parts)
            or any(ord(c) < 32 for c in value)):
        raise ValueError("expected a workspace-relative path without hidden components")
    p = root
    for part in path.parts:
        p = p / part
        if p.is_symlink():
            raise ValueError("symlink in workspace path")
    return p


def exchange(a, b):
    libc = ctypes.CDLL(None, use_errno=True)
    if sys.platform == "darwin":
        rc = libc.renamex_np(os.fsencode(a), os.fsencode(b), 2)
    else:
        rc = libc.renameat2(-100, os.fsencode(a), -100, os.fsencode(b), 2)
    if rc:
        raise OSError(ctypes.get_errno(), "atomic image directory exchange failed")


def generate(root, binary, env, token):
    account, snapshot = env["SKY_ACCOUNT"], env["SKY_SNAPSHOT"]
    if bool(account) == bool(snapshot):
        raise ValueError("select exactly one of account and snapshot")
    dest = local(root, env["SKY_OUTPUT"])
    config = ["--config", local(root, env["SKY_CONFIG"])] if env.get("SKY_CONFIG") else []
    dest.parent.mkdir(parents=True, exist_ok=True)
    # flock on a directory avoids stale lock files after interruption.
    import fcntl
    fd = os.open(dest.parent, os.O_RDONLY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        if dest.exists() and (not dest.is_dir() or any(
            p.name not in {n + ".svg" for n in NAMES} or p.is_symlink() or not p.is_file()
            for p in dest.iterdir()
        )):
            raise ValueError("output must be dedicated to the three generated images")
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
            stage = Path(tmp) / "images"
            stage.mkdir()
            frozen = Path(tmp) / "activity.json"
            if account:
                subprocess.run([binary,"fetch",account,"--out",frozen],env={**env,"GH_TOKEN":token},check=True,cwd=root)
            else:
                import shutil
                shutil.copyfile(local(root, snapshot), frozen)
            for name, theme in zip(NAMES, ("midnight","paper","midnight")):
                cmd = [binary,"render","--from-file",frozen,*config,"--theme",theme,"--out",stage/(name+".svg")]
                subprocess.run(cmd + (["--static"] if name == "still" else []), check=True, env=env, cwd=root)
            if dest.exists():
                exchange(stage, dest)
            else:
                stage.rename(dest)
    finally:
        os.close(fd)
    return {name:(dest/(name+".svg")).relative_to(root).as_posix() for name in NAMES}


def main():
    env = dict(os.environ)
    token = env.pop("SKY_TOKEN", "")
    for key in ("GH_TOKEN","GITHUB_TOKEN"):
        env.pop(key, None)
    action = Path(env["GITHUB_ACTION_PATH"]).resolve()
    target = Path(env["RUNNER_TEMP"]) / "constellation-build"
    subprocess.run(["cargo","build","--locked","--release","--manifest-path",action/"Cargo.toml","--target-dir",target], check=True, env=env, cwd=action)
    paths = generate(Path(env["GITHUB_WORKSPACE"]).resolve(), target/"release/constel", env, token)
    with open(env["GITHUB_OUTPUT"],"a",encoding="utf8") as out:
        for name, path in paths.items():
            print(f"{name}={path}",file=out)


if __name__ == "__main__":
    main()
