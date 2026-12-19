"""Validate a local native candidate without publishing or granting signing trust."""
import argparse
import os
import hashlib
import json
import platform
import plistlib
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "target" / "release"
OS = platform.system()
SUFFIX = ".exe" if OS == "Windows" else ""
VERSION = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(*args):
    return subprocess.run(args, capture_output=True, check=True, timeout=60).stdout


def one(pattern):
    files = list(BUILD.glob(pattern))
    check(len(files) == 1, f"Expected one {pattern}")
    return files[0]


def native(cli, app):
    check(run(cli, "--version").decode().strip() == f"ntk {VERSION}", "CLI version")
    for block in ["192.0.2.0/31", "2001:db8::1/128"]:
        check(block.encode() in run(cli, "--cidr", block), "CLI CIDR")
    for _ in range(2):
        run(app, "--smoke-test")
    print("Native CLI, webview, language switch, IPC and restart passed")


def require_signatures(files, bundle):
    """Fail closed before any release. Signing itself is external to this repository."""
    if OS == "Windows":
        expected = os.environ.get("NTK_SIGNER_THUMBPRINT", "").strip()
        check(expected, "Missing expected Authenticode signer thumbprint")
        for file in files:
            script = (
                "$s=Get-AuthenticodeSignature -LiteralPath $env:NTK_VERIFY_FILE; "
                "if($s.Status -ne 'Valid' -or !$s.TimeStamperCertificate -or "
                "$s.SignerCertificate.Thumbprint -ne $env:NTK_SIGNER_THUMBPRINT){exit 1}"
            )
            subprocess.run(["powershell.exe", "-NoProfile", "-Command", script],
                           check=True, timeout=60, env={**os.environ, "NTK_VERIFY_FILE": str(file)})
    elif OS == "Darwin":
        team = os.environ.get("NTK_APPLE_TEAM", "")
        check(team.isalnum(), "Missing expected Developer ID team")
        for item in [files[0], bundle]:
            run("codesign", "--verify", "--deep", "--strict", item)
            signature = subprocess.run(["codesign", "-dv", "--verbose=4", item],
                                       check=True, capture_output=True, timeout=60)
            check(f"TeamIdentifier={team}" in signature.stderr.decode().splitlines(), "Wrong team")
            run("spctl", "--assess", "--type", "execute", item)
        run("xcrun", "stapler", "validate", bundle)
    else:
        keyring = Path(os.environ.get("NTK_RELEASE_KEYRING", ""))
        check(keyring.is_file(), "Missing pinned release keyring")
        for file in files:
            run("gpgv", "--keyring", keyring.resolve(), str(file) + ".asc", file)


def candidate(signed):
    cli = BUILD / ("ntk" + SUFFIX)
    app = BUILD / ("ntk-desktop" + SUFFIX)
    files = [cli]
    bundle = None
    with tempfile.TemporaryDirectory() as temp:
        if OS == "Darwin":
            bundle = one("bundle/macos/*.app")
            info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
            check(info["CFBundleShortVersionString"] == VERSION, "App version")
            app = bundle / "Contents/MacOS" / info["CFBundleExecutable"]
            # Archive with native permissions and bundle metadata.
            archive = BUILD / f"Network-Toolkit-{VERSION}.app.zip"
            run("ditto", "-c", "-k", "--keepParent", bundle, archive)
            files.append(archive)
        elif OS == "Linux":
            deb = one(f"bundle/deb/*_{VERSION}_*.deb")
            check(run("dpkg-deb", "-f", deb, "Version").decode().strip() == VERSION, "deb version")
            run("dpkg-deb", "-x", deb, temp)
            app = Path(temp) / "usr/bin/ntk-desktop"
            files.append(deb)
        elif OS == "Windows":
            setup = one(f"bundle/nsis/*_{VERSION}_*-setup.exe")
            for exe in [app, setup, cli]:
                with exe.open("rb") as handle:
                    check(handle.read(2) == b"MZ", "PE header")
            seven = shutil.which("7z") or str(Path(os.environ["ProgramFiles"]) / "7-Zip/7z.exe")
            run(seven, "x", setup, "ntk-desktop.exe", "-o" + temp)
            extracted = Path(temp) / "ntk-desktop.exe"
            # Tauri writes the NSIS discriminator into the bundled executable,
            # then restores the unbundled file. No other unsigned differences pass.
            standalone = app.read_bytes()
            payload = extracted.read_bytes()
            if signed:
                require_signatures([extracted], None)
            else:
                patched = standalone.replace(b"__TAURI_BUNDLE_TYPE_VAR_UNK",
                                             b"__TAURI_BUNDLE_TYPE_VAR_NSS", 1)
                check(payload in (standalone, patched), "Installer payload mismatch")
            files.extend([app, setup])
            app = extracted
        else:
            raise RuntimeError("Unsupported platform")
        if signed:
            require_signatures(files, bundle)
        native(cli, app)
        if signed and OS == "Linux":
            files.extend([Path(str(file) + ".asc") for file in files])
        output = BUILD / ("verified" if signed else "candidate")
        output.mkdir(exist_ok=True)
        sums = []
        for artifact in files:
            check(artifact.stat().st_size > 0, "Empty artifact")
            copy = Path(shutil.copy2(artifact, output))
            digest = hashlib.sha256(artifact.read_bytes()).hexdigest()
            check(hashlib.sha256(copy.read_bytes()).hexdigest() == digest, "Copy mismatch")
            sums.append(f"{digest}  {artifact.name}")
        (output / "SHA256SUMS").write_text("\n".join(sums) + "\n", encoding="utf-8")
        print("\n".join(sums))
        print("Signature checks passed." if signed else "Candidate only. No signing approval.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--smoke-only", action="store_true")
    mode.add_argument("--require-signed", action="store_true")
    args = parser.parse_args()
    if args.smoke_only:
        native(BUILD / ("ntk" + SUFFIX), BUILD / ("ntk-desktop" + SUFFIX))
    else:
        candidate(args.require_signed)
