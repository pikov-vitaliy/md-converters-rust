"""Install the built tarball offline under a temporary prefix. Windows x64 only."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

from package import DIST, EXE, NAME, check, manifest


def smoke():
    version = manifest()["version"]
    tgz = DIST / f"{NAME}-{version}.tgz"
    archive = DIST / f"{NAME}-{version}-windows-x64.zip"
    expected = {tgz.name, archive.name, "sbom.cdx.json"}
    entries = (DIST / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines()
    check(len(entries) == len(expected), "Wrong checksum count")
    for line in entries:
        digest, filename = line.split("  ", 1)
        check(filename in expected, "Unexpected checksum entry")
        expected.remove(filename)
        check(hashlib.sha256((DIST / filename).read_bytes()).hexdigest() == digest, filename)
    with zipfile.ZipFile(archive) as release:
        binary = release.read(EXE)
        checksum = hashlib.sha256(binary).hexdigest()
        check(release.read("SHA256SUMS.txt") == f"{checksum}  {EXE}\n".encode(), "EXE checksum")
    sbom = json.loads((DIST / "sbom.cdx.json").read_bytes())
    app = sbom["metadata"]["component"]
    check(app["name"] == NAME and app["version"] == version, "SBOM identity")
    check({"alg": "SHA-256", "content": checksum} in app["hashes"], "SBOM checksum")
    check((DIST / "portable" / EXE).read_bytes() == binary, "Wrong portable binary")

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
        check(json.loads((installed / "package.json").read_bytes()) == manifest(), "npm manifest")
        shims = [prefix / (NAME + end) for end in (".cmd", ".ps1")]
        check(all(p.is_file() for p in shims), "No Windows launcher")
        output = subprocess.check_output([str(shims[0]), "--version"], cwd=root, env=env)
        check(output.strip() == version.encode(), "Wrong installed version")
        subprocess.run([npm, "uninstall", *flags, NAME], check=True, cwd=root, env=env)
        check(not any(p.exists() for p in [installed, *shims]), "Incomplete uninstall")
    print(f"Verified Windows ZIP, npm offline install, version, uninstall and SHA-256 {checksum}")


if __name__ == "__main__":
    smoke()
