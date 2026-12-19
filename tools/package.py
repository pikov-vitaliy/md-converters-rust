"""Build the Windows installer, portable ZIP and npm launcher package.

Run after tools/release.ps1 with Python 3.11+, npm and Inno Setup 7 on Windows x64.
This command does not publish or install anything.
"""

from __future__ import annotations

import argparse
import io
import json
import os
from pathlib import Path
import re
import shutil
import stat
import struct
import subprocess
import tarfile
import tempfile
import zipfile

from inventory import ROOT, digest, inventory, json_bytes, metadata, read_toml

NAME = "md-converters-rust"
EXE = NAME + ".exe"
LAUNCHER = "bin/" + NAME + ".cjs"
MAX_BYTES = 50 * 1024 * 1024
DIST = ROOT / "dist"


def check(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def verify_exe(path: Path, version: str) -> bytes:
    exe = path.read_bytes()
    check(4096 < len(exe) < MAX_BYTES and exe.startswith(b"MZ"), "Not a release executable")
    pe = struct.unpack_from("<I", exe, 60)[0]
    check(exe[pe:pe+6] == b"PE\0\0\x64\x86", "Expected an x64 PE file")
    check(struct.unpack_from("<H", exe, pe + 24 + 68)[0] == 2, "Expected a GUI subsystem")
    check(("MD Converters Desktop" + "\0").encode("utf-16le") in exe, "Missing product resource")
    check((version + "\0").encode("utf-16le") in exe, "Wrong EXE version")
    for value in (ROOT, Path.home(), path.parent):
        for sep in (str(value), value.as_posix()):
            for encoding in ("utf-8", "utf-16le"):
                check(sep.encode(encoding) not in exe, "Local path in the EXE. Use tools/release.ps1")
    return exe


def zip_bytes(files: dict[str, bytes]) -> bytes:
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, mode="w") as archive:
        for name, body in sorted(files.items()):
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            mode = 0o755 if name == EXE else 0o644
            info.external_attr = (stat.S_IFREG | mode) << 16
            archive.writestr(info, body, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    return stream.getvalue()


def write_tree(root: Path, files: dict[str, bytes]) -> None:
    base = root.resolve()
    for name, data in files.items():
        path = root / name
        check(path.resolve().is_relative_to(base), "Output outside the requested directory")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


def npm_bytes(files: dict[str, bytes], version: str) -> bytes:
    npm = shutil.which("npm.cmd")
    if not npm:
        raise RuntimeError("The package builder requires npm on Windows")
    with tempfile.TemporaryDirectory(prefix="md-converters-") as directory:
        folder = Path(directory)
        write_tree(folder, files)
        # No hooks or downloads. Only the complete release is publishable.
        subprocess.run(
            [npm, "pack", "--offline", "--ignore-scripts", "--json"],
            cwd=folder, check=True, stdout=subprocess.PIPE,
        )
        return (folder / f"{NAME}-{version}.tgz").read_bytes()


def verify_zip(data: bytes, expected: dict[str, bytes]) -> None:
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        check(sorted(archive.namelist()) == sorted(expected), "Unexpected ZIP entries")
        for name, contents in expected.items():
            entry = archive.getinfo(name)
            check(stat.S_ISREG(entry.external_attr >> 16), "Unexpected ZIP entry type")
            check(entry.file_size == len(contents), f"Unexpected ZIP size for {name}")
            check(archive.read(name) == contents, f"ZIP mismatch for {name}")


def verify_npm(data: bytes, expected: dict[str, bytes]) -> None:
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        members = archive.getmembers()
        names = sorted("package/" + n for n in expected)
        check(sorted(m.name for m in members) == names, "Unexpected npm entries")
        for m in members:
            check(m.isfile(), "Only regular files are allowed in the package")
            name = m.name.removeprefix("package/")
            check(m.size == len(expected[name]), f"Unexpected npm size for {name}")
            if name == LAUNCHER:
                # Windows npm uses .cmd and .ps1 shims based on the shebang.
                check(expected[name].startswith(b"#!/usr/bin/env node\n"), "Invalid npm launcher")
            with archive.extractfile(m) as stream:
                check(stream.read() == expected[name], f"npm mismatch for {name}")


def check_npm_readme(files: dict[str, bytes]) -> None:
    # npm selected README.ru.md when both language files were at the package root.
    candidates = [n for n in files if re.fullmatch(r"readme(?:\..*)?", n, re.IGNORECASE)]
    check(candidates == ["README.md"], "Expected exactly one root README.md")
    text = files["README.md"].decode("utf-8").replace("\r\n", "\n")
    check(text.count("\n## English\n") == text.count("\n## Русский\n") == 1,
          "Expected one heading per language")
    preface, en, rest = text.partition("\n## English\n")
    english, ru, russian = rest.partition("\n## Русский\n")
    check(bool(en and ru and english.strip() and russian.strip()), "Expected English before Russian")
    check(preface.startswith("# md-converters-rust ") and "[Русский](#русский)" in preface,
          "Missing package title or Russian navigation")
    first = preface.replace("[Русский](#русский)", "") + english
    check(not re.search(r"[А-Яа-яЁё]", first) and "Markdown" in english and "Windows" in english,
          "Expected an English introduction")
    translation = russian.replace("[English](#english) · **Русский**", "")
    check("[English](#english)" in russian and bool(re.search(r"[А-Яа-яЁё]", translation)),
          "Missing Russian translation or English navigation")
    check(all(f"npm.cmd install --global {NAME}" in section for section in (english, russian)),
          "Both languages must document installation by name")
    local = rf".\node_modules\.bin\{NAME}.cmd"
    check(all(local in section and f"\n{NAME}.cmd\n" in section for section in (english, russian)),
          "Both languages must show how to launch local and global installs")


def manifest() -> dict:
    pkg = json.loads((ROOT / "package.json").read_bytes())
    cargo = read_toml("Cargo.toml")["package"]
    check(pkg.pop("private", False) is True, "Source tree must be private to npm")
    pkg.pop("scripts", None)
    check(pkg["name"] == cargo["name"] == NAME, "Wrong package name")
    check(pkg["version"] == cargo["version"] and
          re.fullmatch(r"\d+\.\d+\.\d+", pkg["version"]), "Version mismatch")
    description = pkg.get("description", "")
    check("Markdown" in description and "Windows" in description and
          not re.search(r"[А-Яа-яЁё]", description), "Missing English npm description")
    check({"pdf-to-markdown", "docx-to-markdown", "markdown", "windows"} <= set(pkg.get("keywords", [])),
          "Missing npm search keywords")
    check(pkg["license"] == cargo["license"] == "MIT", "License mismatch")
    check([pkg["author"], *pkg["contributors"]] == cargo["authors"], "Author mismatch")
    check(pkg["os"] == ["win32"] and pkg["cpu"] == ["x64"], "Check the supported platform")
    check(pkg["bin"] == {NAME: LAUNCHER}, "Unexpected command name")
    check(pkg["engines"] == {"node": ">=22"}, "Node.js requirement differs from the launcher")
    check(not any(pkg.get(k) for k in ("dependencies", "devDependencies", "optionalDependencies",
                                       "peerDependencies", "bundleDependencies", "bundledDependencies")),
          "No npm dependencies are required")
    return pkg


def check_signing(path: Path, signed: bool) -> None:
    data = path.read_bytes()
    check(4096 < len(data) < MAX_BYTES and data.startswith(b"MZ"), "Invalid Windows artifact")
    pe = struct.unpack_from("<I", data, 60)[0]
    check(pe + 24 + 152 <= len(data) and data[pe:pe+6] == b"PE\0\0\x64\x86",
          "Expected an x64 executable")
    check(struct.unpack_from("<H", data, pe + 24)[0] == 0x20B, "Expected PE32+")
    # IMAGE_DIRECTORY_ENTRY_SECURITY in the PE32+ data directory.
    security = struct.unpack_from("<II", data, pe + 24 + 112 + 8 * 4)
    if not signed:
        check(security == (0, 0), "Unsigned release cannot include a signed executable")
        return
    check(all(security), "Signed release requires embedded signatures")
    subprocess.run([powershell(), "-NoProfile", "-NonInteractive", "-File",
                    str(ROOT / "tools/sign.ps1"), "-FilePath", str(path), "-VerifyOnly"], check=True)


def powershell() -> str:
    return str(Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe")


def setup_bytes(portable: dict[str, bytes], version: str, signed: bool, verify: bool) -> bytes:
    stem = f"{NAME}-{version}-setup-x64"
    if verify:
        # Inno Setup embeds build times. Check the original file against the
        # release checksum list in main() rather than signing a second time.
        path = DIST / f"{stem}.exe"
        check_signing(path, signed)
        return path.read_bytes()
    compiler = os.environ.get("MD_CONVERTERS_ISCC") or shutil.which("ISCC.exe")
    if not compiler or not Path(compiler).is_absolute() or not Path(compiler).is_file():
        raise RuntimeError("Set MD_CONVERTERS_ISCC to the full path of Inno Setup 7 ISCC.exe")
    # Never pick up old or untracked files from dist/portable.
    with tempfile.TemporaryDirectory(prefix="md-setup-") as work:
        staging = Path(work)
        payload = staging / "payload"
        write_tree(payload, portable)
        args = [compiler, "/Q", "/NI", f"/DAppVersion={version}", f"/DPayloadDir={payload}",
                f"/O{staging}", f"/F{stem}"]
        if signed:
            signer = ROOT / "tools/sign.ps1"
            check("$" not in str(signer) + powershell(), "Unsupported sign command path")
            args += ["/DSignBuild=1",
                     f"/Smdsign=$q{powershell()}$q -NoProfile -NonInteractive "
                     f"-File $q{signer}$q -FilePath $f"]
        subprocess.run([*args, str(ROOT / "tools/installer.iss")], check=True)
        setup = staging / f"{stem}.exe"
        check_signing(setup, signed)
        return setup.read_bytes()


def build(*, signed: bool = False, verify: bool = False) -> tuple[dict[str, bytes], dict[str, bytes]]:
    pkg = manifest()
    version = pkg["version"]
    meta = metadata()
    exe_path = Path(meta["target_directory"]) / "release" / EXE
    check_signing(exe_path, signed)
    exe = verify_exe(exe_path, version)
    bom, licenses = inventory(meta, exe)
    common = {f: (ROOT / f).read_bytes() for f in ("LICENSE", "AUTHORS.md", "THIRD-PARTY-NOTICES.md")}
    common.update(licenses)
    common["sbom.cdx.json"] = json_bytes(bom)
    portable = {
        **common, EXE: exe,
        "START-HERE.txt": (ROOT / "docs/START-HERE.txt").read_bytes(),
        "START-HERE.ru.txt": (ROOT / "docs/START-HERE.ru.txt").read_bytes(),
        "SHA256SUMS.txt": f"{digest(exe)}  {EXE}\n".encode(),
    }
    npm_files = {
        **common, "native/" + EXE: exe,
        "package.json": json_bytes(pkg),
        LAUNCHER: (ROOT / LAUNCHER).read_bytes(),
        "README.md": (ROOT / "README.md").read_bytes(),
    }

    check_npm_readme(npm_files)
    portable_zip = zip_bytes(portable)
    verify_zip(portable_zip, portable)
    tgz = npm_bytes(npm_files, version)
    verify_npm(tgz, npm_files)
    check(len(tgz) < MAX_BYTES and len(portable_zip) < MAX_BYTES, "Review the distribution size")

    assets = {
        f"{NAME}-{version}-setup-x64.exe": setup_bytes(portable, version, signed, verify),
        f"{NAME}-{version}-windows-x64.zip": portable_zip,
        f"{NAME}-{version}.tgz": tgz,
        "sbom.cdx.json": common["sbom.cdx.json"],
    }
    assets["SHA256SUMS.txt"] = "".join(
        f"{digest(body)}  {name}\n" for name, body in sorted(assets.items())
    ).encode()
    return assets, portable


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", action="store_true", help="Repack and compare to dist without writing")
    parser.add_argument("--signed", action="store_true", help="Require a trusted, timestamped release")
    args = parser.parse_args()
    check(os.name == "nt", "Build the release on Windows")
    check(DIST.resolve() == ROOT / "dist", "Use a local dist directory")
    assets, portable = build(signed=args.signed, verify=args.verify)
    output = {**assets, **{"portable/" + key: body for key, body in portable.items()}}
    if args.verify:
        for name, data in output.items():
            check((DIST / name).read_bytes() == data, f"Repack differs for {name}")
        print("Verified both archives, the portable folder and the installer checksum.")
    else:
        write_tree(DIST, output)
    for name, data in assets.items():
        print(f"{name}  {len(data):,} bytes  {digest(data)}")
    print(f"portable/{EXE}  {digest(portable[EXE])}")


if __name__ == "__main__":
    main()
