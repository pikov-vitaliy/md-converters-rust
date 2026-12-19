"""Verify Windows release files, run the converter and test a temporary npm install."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

from inventory import ROOT
from package import DIST, EXE, NAME, check, check_npm_readme, manifest


def checksums(directory: Path, filenames: set[str]):
    expected = set(filenames)
    entries = (directory / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines()
    check(len(entries) == len(expected), "Wrong checksum count")
    for line in entries:
        digest, filename = line.split("  ", 1)
        check(filename in expected, "Unexpected checksum entry")
        expected.remove(filename)
        check(hashlib.sha256((directory / filename).read_bytes()).hexdigest() == digest,
              f"Checksum mismatch: {filename}")


def inventory_check(sbom: dict, version: str, checksum: str):
    app = sbom["metadata"]["component"]
    check(app["name"] == NAME and app["version"] == version, "SBOM identity")
    check({"alg": "SHA-256", "content": checksum} in app["hashes"], "SBOM checksum")
    nodes = {component["bom-ref"] for component in [app, *sbom["components"]]}
    links = {item["ref"]: item["dependsOn"] for item in sbom["dependencies"]}
    check(len(nodes) == len(sbom["components"]) + 1, "Duplicate component")
    check(len(links) == len(sbom["dependencies"]) and set(links) == nodes, "SBOM graph")
    pending, seen = [app["bom-ref"]], set()
    while pending:
        ref = pending.pop()
        if ref not in seen:
            check(ref in links, "Unknown dependency")
            seen.add(ref)
            pending.extend(links[ref])
    check(seen == nodes, "Unreachable component")


def convert(executable: Path, root: Path):
    # Exercise the actual Windows binary and worker protocol, without an interactive desktop.
    source = root / "Тест №1.html"
    raw = "<html><body><h1>Пример</h1><p>Hello, world!</p></body></html>".encode()
    source.write_bytes(raw)
    email = root / "Message.eml"
    message = b"Subject: Meeting\r\nFrom: teacher@example.org\r\n\r\nMinutes"
    email.write_bytes(message)
    for lang, label in (("en", "From"), ("ru", "От")):
        env = dict(os.environ, MD_CONVERTERS_INTERNAL_DOCUMENT_PATH=str(source),
                   MD_CONVERTERS_LANGUAGE=lang, LOCALAPPDATA=str(root))
        result = subprocess.run([str(executable)], cwd=root, env=env, check=True,
                                capture_output=True, timeout=30)
        markdown = json.loads(result.stdout)["Ok"]["markdown"]
        check(markdown.strip() == "# Пример\n\nHello, world!", "Unexpected HTML conversion")
        check(source.read_bytes() == raw, "Input changed")
        env["MD_CONVERTERS_INTERNAL_DOCUMENT_PATH"] = str(email)
        localized = subprocess.run([str(executable)], cwd=root, env=env, check=True,
                                   capture_output=True, timeout=30)
        markdown = json.loads(localized.stdout)["Ok"]["markdown"]
        expected = f"# Meeting\n\n**{label}:** teacher@example.org\n\nMinutes"
        check(markdown.strip() == expected, f"Unexpected {lang} sender label or content")
        check(email.read_bytes() == message, "Email changed")
    print("EXE verified HTML, Unicode path and distinct English/Russian sender labels. Inputs intact.")


def smoke(directory: Path):
    version = manifest()["version"]
    tgz = directory / f"{NAME}-{version}.tgz"
    archive = directory / f"{NAME}-{version}-windows-x64.zip"
    setup = directory / f"{NAME}-{version}-setup-x64.exe"
    checksums(directory, {tgz.name, archive.name, setup.name, "sbom.cdx.json"})
    check(setup.read_bytes()[:2] == b"MZ", "Missing Windows installer")
    sbom = (directory / "sbom.cdx.json").read_bytes()
    with zipfile.ZipFile(archive) as release:
        binary = release.read(EXE)
        checksum = hashlib.sha256(binary).hexdigest()
        check(release.read("SHA256SUMS.txt") == f"{checksum}  {EXE}\n".encode(), "EXE checksum")
        check(release.read("sbom.cdx.json") == sbom, "ZIP inventory")
    inventory_check(json.loads(sbom), version, checksum)
    if directory == DIST:
        check((directory / "portable" / EXE).read_bytes() == binary, "Wrong portable binary")

    npm = shutil.which("npm.cmd")
    check(os.name == "nt" and npm is not None, "Use npm on Windows")
    with tempfile.TemporaryDirectory(prefix="md-converters-test-") as work:
        root = Path(work)
        prefix = root / "install"
        env = dict(os.environ, NPM_CONFIG_CACHE=str(root / "cache"),
                   NPM_CONFIG_USERCONFIG=str(root / "empty.npmrc"))
        flags = ["--offline", "--ignore-scripts", "--global", "--prefix", str(prefix),
                 "--no-audit", "--no-fund"]
        subprocess.run([npm, "install", *flags, str(tgz)], check=True, cwd=root, env=env)
        installed = prefix / "node_modules" / NAME
        check((installed / "native" / EXE).read_bytes() == binary, "npm executable differs")
        check((installed / "sbom.cdx.json").read_bytes() == sbom, "npm inventory")
        check(json.loads((installed / "package.json").read_bytes()) == manifest(), "npm manifest")
        readmes = {p.name: p.read_bytes() for p in installed.iterdir()
                   if p.is_file() and p.name.lower().split(".")[0] == "readme"}
        check_npm_readme(readmes)
        readme = readmes["README.md"]
        check(readme == (ROOT / "README.md").read_bytes(), "Installed README differs from the release source")
        print("Verified one installed README.md, English first and Russian second.")
        print(f"Installed README matches the release source. SHA-256 {hashlib.sha256(readme).hexdigest()}")
        shims = [prefix / (NAME + end) for end in (".cmd", ".ps1")]
        check(all(p.is_file() for p in shims), "No Windows launcher")
        output = subprocess.check_output([str(shims[0]), "--version"], cwd=root, env=env)
        check(output.strip() == version.encode(), "Wrong installed version")
        convert(installed / "native" / EXE, root)
        subprocess.run([npm, "uninstall", *flags, NAME], check=True, cwd=root, env=env)
        check(not any(p.exists() for p in [installed, *shims]), "Incomplete uninstall")
    print(f"Verified Windows ZIP, npm offline install, version, uninstall and SHA-256 {checksum}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=DIST,
                        help="Directory holding the four trusted release files")
    smoke(parser.parse_args().dist.resolve())
