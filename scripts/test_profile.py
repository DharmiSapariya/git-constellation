"""Exercise the Action renderer and its publish step in an isolated consumer checkout."""
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import yaml
from profile import generate, NAMES

ROOT = Path(__file__).resolve().parents[1]
binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)/"consumer checkout"
    root.mkdir()
    def run(*args, check=True, **kw):
        return subprocess.run(args,cwd=root,check=check,capture_output=True,**kw)
    run(binary,"init","--profile")
    workflow=root/".github/workflows/constellation.yml"
    original=workflow.read_bytes()
    run(binary,"init","--profile")
    workflow.write_text("conflict")
    assert run(binary,"init","--profile",check=False).returncode==1
    workflow.write_bytes(original)
    data=yaml.load(original,Loader=yaml.BaseLoader)
    assert set(data["on"])=={"workflow_dispatch","schedule"}
    assert data["permissions"]=={"contents":"read"}
    assert data["jobs"]["publish"]["permissions"]=={"contents":"write"}
    action=yaml.load((ROOT/"action.yml").read_text(),Loader=yaml.BaseLoader)
    assert set(action["inputs"])=={"account","snapshot","token","config","output"}
    assert set(action["outputs"])==set(NAMES)
    snapshot=root/"example data.json"
    shutil.copyfile(ROOT/"tests/fixtures/medium.json",snapshot)
    env={**os.environ,"SKY_ACCOUNT":"","SKY_SNAPSHOT":snapshot.name,"SKY_CONFIG":"constellation.toml","SKY_OUTPUT":"image directory"}
    def make(**overrides):
        return generate(root,binary,{**env,**overrides},"")
    paths=make()
    first={p:(root/p).read_bytes() for p in paths.values()}
    for kwargs in [{"SKY_ACCOUNT":"Ada"},{"SKY_SNAPSHOT":""},{"SKY_OUTPUT":"../outside"},{"SKY_CONFIG":"missing"}]:
        try:
            make(**kwargs)
        except (ValueError,subprocess.CalledProcessError):
            pass
        else:
            raise AssertionError(kwargs)
        assert all((root/p).read_bytes()==b for p,b in first.items())
    with ThreadPoolExecutor(2) as pool:
        list(pool.map(lambda _: make(),range(2)))
    assert all((root/p).read_bytes()==b for p,b in first.items())
    # Execute the same composite shell step and environment contract in a consumer
    # with no Cargo.toml. Optionally reuse a complete Cargo target for local speed.
    runner=Path(tmp)/"runner"
    runner.mkdir()
    if os.environ.get("PROFILE_TEST_TARGET"):
        (runner/"constellation-build").symlink_to(Path(os.environ["PROFILE_TEST_TARGET"]).resolve(),target_is_directory=True)
    output=root/"step outputs"
    env.update(GITHUB_WORKSPACE=str(root),GITHUB_ACTION_PATH=str(ROOT),RUNNER_TEMP=str(runner),GITHUB_OUTPUT=str(output),SKY_OUTPUT="constellation")
    run("bash","-ec",action["runs"]["steps"][0]["run"],env=env)
    assert set(output.read_text().splitlines())=={f"{n}=constellation/{n}.svg" for n in NAMES}
    for path in re.findall(r'(?:src|srcset)="([^"]+)"',(root/"PROFILE.md").read_text()):
        assert (root/path).is_file()
    # Run the emitted publishing shell against a disposable local bare remote.
    src=runner/"profile-images"
    shutil.copytree(root/"constellation",src)
    shutil.rmtree(root/"constellation")
    run("git","init","-b","main")
    run("git","config","user.name","Local")
    run("git","config","user.email","local@example.invalid")
    unrelated=root/"notes.txt"
    unrelated.write_text("initial")
    run("git","add","notes.txt")
    run("git","commit","-m","initial")
    remote=Path(tmp)/"bare.git"
    run("git","init","--bare",remote)
    run("git","remote","add","origin",remote)
    run("git","push","-u","origin","main")
    unrelated.write_text("unrelated staged change")
    run("git","add","notes.txt")
    shell=data["jobs"]["publish"]["steps"][-1]["run"]
    run("bash","-ec",shell,env=env)
    assert set(run("git","diff-tree","--no-commit-id","--name-only","-r","HEAD").stdout.decode().splitlines())=={f"constellation/{n}.svg" for n in NAMES}
    head=run("git","rev-parse","HEAD").stdout
    run("bash","-ec",shell,env=env)
    assert run("git","rev-parse","HEAD").stdout==head
    assert run("git","diff","--cached","--name-only").stdout.strip()==b"notes.txt"
    print("Passed Action generation, atomic recovery, concurrent runs, init, embed and selective publication")
