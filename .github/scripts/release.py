"""Prepare an NSH release and verify its assets before publishing to GitHub."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

TARGETS = {
    "macos-universal": "macos-15",
    "windows-x86_64": "windows-latest",
    "windows-aarch64": "windows-11-arm",
    "linux-x86_64": "ubuntu-24.04",
    "linux-aarch64": "ubuntu-24.04-arm",
}
APP = Path("nsh.json")
ASSETS = Path("release-assets")


def plan():
    target = os.environ.get("TARGET") or "all"
    tag = os.environ.get("RELEASE_TAG", "")
    if tag and target != "all":
        sys.exit("Select all targets to publish a complete update feed.")
    version = tag.removeprefix("v") if tag else json.loads(APP.read_text())["version"]
    number = r"(?:0|[1-9][0-9]*)"
    if (tag and tag != f"v{version}") or not re.fullmatch(
        rf"{number}\.{number}\.{number}(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?", version
    ):
        sys.exit("Expected vMAJOR.MINOR.PATCH, optionally followed by -rc.1 etc.")
    jobs = [
        {"target": name, "os": runner, "arch": name.split("-")[1]}
        for name, runner in TARGETS.items() if target in ("all", name)
    ]
    if not jobs:
        sys.exit("Unknown release target")
    print(f"version={version}")
    print(f"tag={tag}")
    print("matrix=" + json.dumps({"include": jobs}))


def stamp(version, repo):
    # Stamp only the CI checkout. The tagged tree and all dependency pins stay intact.
    app = json.loads(APP.read_text())
    app["version"] = version
    app["updater"]["github"] = repo
    APP.write_text(json.dumps(app, indent=2) + "\n")
    for path in map(Path, ("Cargo.toml", "Cargo.lock")):
        text, count = re.subn(
            r'(?m)^(name = "project-launcher"\nversion = )"[^"]+"$',
            rf'\g<1>"{version}"', path.read_text(encoding="utf-8"),
        )
        if count != 1:
            sys.exit(f"Expected exactly one project-launcher package in {path}")
        path.write_text(text, encoding="utf-8")


def check(version, repo):
    app_id = json.loads(APP.read_text())["id"]
    configs = list(Path("dist").glob("**/nsh/assets/nsh-updater.json"))
    if not configs:
        sys.exit("Missing NSH updater configuration in the packaged app")
    for path in configs:
        config = json.loads(path.read_text())
        if (config["id"], config["version"], config["github"]) != (app_id, version, repo):
            sys.exit(f"Wrong application, version or update repository in {path}")


def manifest(version, repo):
    prefix = f"Project-Launcher-{version}-"
    archives = {}
    installers = []
    for name in TARGETS:
        if name == "macos-universal":
            installers.append(prefix + name + ".dmg")
            for arch in ("aarch64", "x86_64"):
                archives[f"macos-{arch}"] = prefix + f"macos-{arch}.tar.gz"
        elif name.startswith("windows-"):
            installers.append(prefix + name + "-setup.exe")
            archives[name] = prefix + name + ".zip"
        else:
            installers.append(prefix + name + ".AppImage")
            archives[name] = prefix + name + ".tar.gz"
    assets = set(installers) | set(archives.values())
    if {p.name for p in ASSETS.iterdir()} != assets:
        sys.exit("Expected exactly the five installers and six update archives")
    for filename in assets:
        path = ASSETS / filename
        if not path.is_file() or not path.stat().st_size:
            sys.exit(f"Missing or empty release asset: {filename}")

    base = f"https://github.com/{repo}/releases/download/v{version}"
    subprocess.run([
        "nsh", "update-manifest", "--entry", ".", "--base-url", base,
        "--notes", "notes.md", "--out", ASSETS,
        *(ASSETS / filename for filename in archives.values()),
    ], check=True)
    feed = json.loads((ASSETS / "latest.json").read_text())
    if (feed["id"] != json.loads(APP.read_text())["id"] or feed["version"] != version
            or feed["platforms"].keys() != archives.keys()):
        sys.exit("Manifest does not match the app, tag or target list")

    sums = {}
    for name in sorted(assets | {"latest.json"}):
        with (ASSETS / name).open("rb") as stream:
            sums[name] = hashlib.file_digest(stream, "sha256").hexdigest()
    for platform, name in archives.items():
        entry = feed["platforms"][platform]
        if (entry["url"] != f"{base}/{name}" or entry["sha256"] != sums[name]
                or entry["size"] != (ASSETS / name).stat().st_size):
            sys.exit(f"Incorrect manifest entry: {platform}")
    (ASSETS / "SHA256SUMS.txt").write_text(
        "".join(f"{digest}  {name}\n" for name, digest in sums.items())
    )


if __name__ == "__main__":
    if sys.argv[1] == "plan":
        plan()
    else:
        {"stamp": stamp, "check": check, "manifest": manifest}[sys.argv[1]](
            os.environ["VERSION"], os.environ["GITHUB_REPOSITORY"]
        )
