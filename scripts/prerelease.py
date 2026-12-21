"""Check the pre-release version and stage verified, unsigned packages for a draft."""
import hashlib
import json
import re
import shutil
import sys
import tarfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def version():
    def read(path):
        return (ROOT / path).read_text(encoding="utf-8")

    found = {path: json.loads(read(path))["version"]
             for path in ["package.json", "package-lock.json", "src-tauri/tauri.conf.json"]}
    for path in ["core/Cargo.toml", "cli/Cargo.toml", "src-tauri/Cargo.toml"]:
        found[path] = tomllib.loads(read(path))["package"]["version"]
    for package in tomllib.loads(read("Cargo.lock"))["package"]:
        if package["name"] in ("ntk", "ntk-core", "ntk-desktop"):
            found["Cargo.lock " + package["name"]] = package["version"]
    found["src/App.vue"] = re.search(r"<small>v([^<]+)</small>", read("src/App.vue"))[1]
    if len(set(found.values())) != 1:
        raise SystemExit(f"Versions differ: {found}")
    value = found["package.json"]
    if not re.fullmatch(r"\d+\.\d+\.\d+-[0-9A-Za-z.]+", value):
        raise SystemExit(f"{value} has no pre-release suffix. Final versions must be signed.")
    if value not in read(".github/prerelease-notes.md"):
        raise SystemExit("Release notes do not mention " + value)
    return value


def stage(incoming, output):
    """Release assets share one namespace, so name each file by platform."""
    v = version()
    output.mkdir()
    wanted = {
        "Windows": {"*-setup.exe": f"Network-Toolkit-{v}-windows-x64-setup.exe",
                    "ntk.exe": f"ntk-{v}-windows-x64.exe"},
        "macOS": {"*.app.zip": f"Network-Toolkit-{v}-macos-arm64.app.zip",
                  "ntk": f"ntk-{v}-macos-arm64.tar.gz"},
        "Linux": {"*.deb": f"Network-Toolkit-{v}-linux-amd64.deb",
                  "ntk": f"ntk-{v}-linux-x64.tar.gz"},
    }
    for system, names in wanted.items():
        folder = incoming / f"candidate-{system}"
        for line in (folder / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
            digest, name = line.split("  ", 1)
            if hashlib.sha256((folder / name).read_bytes()).hexdigest() != digest:
                raise SystemExit(f"Digest mismatch: {system} {name}")
        for pattern, name in names.items():
            files = list(folder.glob(pattern))
            if len(files) != 1:
                raise SystemExit(f"Expected one {system} {pattern}")
            if name.endswith(".tar.gz"):
                # Artifact transfer drops the executable bit. Restore it in the archive.
                def executable(info):
                    info.mode, info.uid, info.gid, info.uname, info.gname = 0o755, 0, 0, "", ""
                    return info
                with tarfile.open(output / name, "w:gz") as archive:
                    archive.add(files[0], "ntk", filter=executable)
            else:
                shutil.copyfile(files[0], output / name)
    sums = [f"{hashlib.sha256(file.read_bytes()).hexdigest()}  {file.name}"
            for file in sorted(output.iterdir())]
    (output / "SHA256SUMS").write_text("\n".join(sums) + "\n", encoding="utf-8")
    print("\n".join(sums))


if __name__ == "__main__":
    if sys.argv[1:] == ["version"]:
        print("version=" + version())
    elif len(sys.argv) == 4 and sys.argv[1] == "stage":
        stage(Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        raise SystemExit("usage: prerelease.py version | stage INCOMING OUTPUT")
