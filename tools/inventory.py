"""Build the Windows Cargo inventory and the redistribution notices, offline."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib
import uuid

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"
LOADER_VERSION = "1.0.3800.47"
LOADER_HASH = "89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8"


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read_toml(name: str) -> dict:
    return tomllib.loads((ROOT / name).read_text(encoding="utf-8"))


def run(*cmd) -> str:
    return subprocess.check_output(cmd, cwd=ROOT, encoding="utf-8").strip()


def metadata() -> dict:
    return json.loads(run("cargo", "metadata", "--locked", "--offline",
                          "--format-version", "1", "--filter-platform", TARGET))


def hashes(value: str) -> list:
    return [{"alg": "SHA-256", "content": value}]


def json_bytes(value) -> bytes:
    return (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode()


def source_archive(pkg: dict, expected: str) -> bytes:
    # Cargo keeps the original unmodified archive next to its registry index.
    directory = Path(pkg["manifest_path"]).parent
    if directory.parents[1].name != "src":
        raise ValueError(f"Expected a crates.io source for {pkg['name']}")
    path = directory.parents[2] / "cache" / directory.parent.name / (directory.name + ".crate")
    data = path.read_bytes()
    if digest(data) != expected:
        raise ValueError(f"Archive differs from Cargo.lock: {path.name}")
    return data


def check_mpl_sources(files: dict[str, bytes], notices: str) -> None:
    bundled = {name.removeprefix("licenses/sources/") for name in files
               if name.startswith("licenses/sources/")}
    documented = set(re.findall(r"https://static\.crates\.io/crates/[^/]+/([^/)]+\.crate)\)", notices))
    if not bundled or documented != bundled:
        raise ValueError("Check the MPL source list in THIRD-PARTY-NOTICES.md")


def inventory(meta: dict, exe: bytes) -> tuple[dict, dict[str, bytes]]:
    """Include the resolved Cargo graph for this target and the static WebView2 loader."""
    project = read_toml("Cargo.toml")["package"]
    name, version = project["name"], project["version"]
    compiler = read_toml("rust-toolchain.toml")["toolchain"]["channel"]
    if run("rustc", "--version").split()[1] != compiler:
        raise ValueError(f"Build and package using the pinned Rust compiler {compiler}")
    locked = {(p["name"], p["version"]): p["checksum"]
              for p in read_toml("Cargo.lock")["package"] if "source" in p}
    entries = json.loads((ROOT / "assets/components.json").read_bytes())
    indexed = {p["name"]: p["license"] for p in entries["packages"]}
    root_id = meta["resolve"]["root"]
    app_ref = f"pkg:generic/{name}@{version}"
    refs = {root_id: app_ref}
    components, files = [], {}
    loader_ref = f"pkg:nuget/Microsoft.Web.WebView2@{LOADER_VERSION}"
    bindings = None
    for pkg in meta["packages"]:
        if pkg["id"] == root_id:
            continue
        key = (pkg["name"], pkg["version"])
        title = " ".join(key)
        if not pkg["source"] or indexed.pop(title, None) != pkg["license"]:
            raise ValueError(f"Missing or outdated notices for {title}")
        checksum = locked[key]
        ref = f"pkg:cargo/{key[0]}@{key[1]}"
        refs[pkg["id"]] = ref
        # Older Cargo manifests use slash as an alternative-license operator.
        license_expr = re.sub(r"\s*/\s*", " OR ", pkg["license"])
        components.append({
            "type": "library", "name": pkg["name"], "version": pkg["version"],
            "bom-ref": ref, "purl": ref, "hashes": hashes(checksum),
            "licenses": [{"expression": license_expr}],
        })
        if "MPL-2.0" in license_expr:
            filename = f"licenses/sources/{key[0]}-{key[1]}.crate"
            files[filename] = source_archive(pkg, checksum)
        if pkg["name"] == "webview2-com-sys":
            bindings = ref
            loader = Path(pkg["manifest_path"]).parent / "x64/WebView2LoaderStatic.lib"
            if digest(loader.read_bytes()) != LOADER_HASH:
                raise ValueError("Check the loader license for this version")

    check_mpl_sources(files, (ROOT / "THIRD-PARTY-NOTICES.md").read_text(encoding="utf-8"))
    if not bindings or indexed != {f"Microsoft.Web.WebView2 Loader {LOADER_VERSION}": "BSD-3-Clause"}:
        raise ValueError("The license catalog does not match the Windows components")
    components.append({
        "type": "library", "name": "Microsoft.Web.WebView2 Loader",
        "version": LOADER_VERSION, "bom-ref": loader_ref, "purl": loader_ref,
        "description": "Statically linked x64 loader. Hash refers to WebView2LoaderStatic.lib.",
        "hashes": hashes(LOADER_HASH), "licenses": [{"license": {"id": "BSD-3-Clause"}}],
    })

    graph = {loader_ref: []}
    for node in meta["resolve"]["nodes"]:
        source = refs[node["id"]]
        dependencies = {refs[d["pkg"]] for d in node["deps"]}
        if source == bindings:
            dependencies.add(loader_ref)
        graph[source] = sorted(dependencies)
    if set(graph) != {app_ref, *(c["bom-ref"] for c in components)}:
        raise ValueError("Incomplete dependency graph")
    bom = {
        "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
        "serialNumber": "urn:uuid:" + str(uuid.uuid5(uuid.NAMESPACE_URL, app_ref + "#" + digest(exe))),
        "metadata": {
            "component": {
                "type": "application", "name": name, "version": version,
                "bom-ref": app_ref, "purl": app_ref, "hashes": hashes(digest(exe)),
                "licenses": [{"license": {"id": project["license"]}}],
                "properties": [
                    {"name": "md-converters:target", "value": TARGET},
                    {"name": "md-converters:rustc", "value": compiler},
                    {"name": "md-converters:scope", "value":
                        "Resolved Windows Cargo packages including build dependencies and the WebView2 loader. "
                        "Excludes toolchain internals, OS libraries and the separately installed WebView2 Runtime."},
                ],
            },
        },
        "components": sorted(components, key=lambda x: x["bom-ref"]),
        "dependencies": [{"ref": key, "dependsOn": deps} for key, deps in sorted(graph.items())],
    }
    notices = ["MD Converters Desktop", "Windows dependencies and license texts", ""]
    for entry in entries["packages"]:
        notices.extend([entry["name"], entry["source"], entry["license"]])
        for ref in entry["refs"]:
            if not entries["texts"][ref["text"]].strip():
                raise ValueError("Missing license text")
            notices.append(f"  {ref['file']}  [{ref['text'] + 1}]")
        notices.append("")
    for index, text in enumerate(entries["texts"], 1):
        notices.extend([f"===== [{index}] =====", text, ""])
    files["licenses/THIRD-PARTY.txt"] = "\n".join(notices).encode("utf-8")
    for notice in ("WebView2-LICENSE.txt", "WebView2-NOTICE.txt"):
        files["licenses/" + notice] = (ROOT / "tools/licenses" / notice).read_bytes()
    rust = Path(run("rustc", "--print", "sysroot"))
    files["licenses/COPYRIGHT-library.html"] = (rust / "share/doc/rust/COPYRIGHT-library.html").read_bytes()
    return bom, files
