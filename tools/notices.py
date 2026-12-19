"""Regenerate the in-app license browser from the locked Windows dependency set.

Run after cargo fetch. Neither the executable nor its users need Python.
"""

from pathlib import Path
import json
import subprocess
import hashlib

root = Path(__file__).resolve().parents[1]
metadata = json.loads(
    subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--filter-platform",
            "x86_64-pc-windows-msvc",
        ],
        cwd=root,
    )
)
packages = sorted(
    (p for p in metadata["packages"] if p["source"]),
    key=lambda p: (p["name"], p["version"]),
)
manifests = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
webview = Path(__file__).with_name("webview2-rs-LICENSE")
# https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE
if hashlib.sha256(webview.read_bytes().replace(b"\r\n", b"\n")).hexdigest() != (
    "0dcf41516e608bbcb6cdc5229feb7b86fe4a643b85e7df251133c93408fdac73"
):
    raise RuntimeError("Review the webview2-rs license")

# Files absent from the crate archives. See THIRD-PARTY-NOTICES.md for provenance.
def extra_text(filename, expected):
    path = root / "tools/licenses" / filename
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise RuntimeError(f"License text changed: {filename}")
    return path.read_text(encoding="utf-8-sig")


texts = {}
entries = []
for pkg in packages:
    directory = Path(pkg["manifest_path"]).parent
    name = pkg["name"]
    sources = {}
    for f in sorted(directory.iterdir(), key=lambda x: x.name):
        if f.is_file() and f.name.upper().startswith(
            ("LICENSE", "LICENCE", "COPYRIGHT", "UNLICENSE", "COPYING", "NOTICE")
        ):
            sources[f.name] = f.read_text(encoding="utf-8-sig")
    if not sources:
        if name in {"webview2-com", "webview2-com-macros", "webview2-com-sys"}:
            if pkg["license"] != "MIT":
                raise RuntimeError(f"Review the license for {name}")
            sources["webview2-rs LICENSE"] = webview.read_text(encoding="utf-8")
        elif name == "clipboard-win":
            if pkg["license"] != "BSL-1.0" or pkg["version"] != "5.5.0":
                raise RuntimeError("Check upstream clipboard-win LICENSE")
            sources["clipboard-win LICENSE"] = extra_text(
                "clipboard-win-LICENSE.txt",
                "c9bff75738922193e67fa726fa225535870d2aa1059f91452c411736284ad566",
            )
        elif name == "alloc-stdlib":
            # The sibling crate includes the repository's license verbatim.
            license_file = manifests["alloc-no-stdlib"] / "LICENSE"
            if (
                pkg["version"] != "0.2.4"
                or pkg["license"] != "BSD-3-Clause"
                or hashlib.sha256(license_file.read_bytes()).hexdigest()
                != "c0c56f26d9c051cac4d200c34c84e7ae9aaa853e01a982a1df08b09931e518ae"
            ):
                raise RuntimeError("Review the alloc-stdlib license")
            sources["alloc-stdlib repository LICENSE"] = license_file.read_text(encoding="utf-8")
        elif name == "type1-encoding-parser":
            authors = [a.split("<")[0].strip() for a in pkg["authors"]]
            if pkg["version"] != "0.1.1" or pkg["license"] != "MIT" or authors != ["Jeff Muizelaar"]:
                raise RuntimeError(f"Review the license and attribution for {name}")
            sources["MIT (manifest attribution)"] = extra_text(
                "MIT-pdf-libraries.txt",
                "513f9be5cca764580c04c9c6b0a965cd90877932ae676742818018c213e69e0c",
            )
        else:
            raise RuntimeError(f"Check the license and attribution for {name}")
    # The PDF extractor's generated lookup table draws from several data sets.
    if name == "anymd-pdf-extract":
        if pkg["version"] != "0.12.4":
            raise RuntimeError("Review anymd-pdf-extract glyph sources and notices")
        sources["PDF glyph data notices"] = extra_text(
            "PDF-glyphs-NOTICE.txt",
            "fba1233be4798d4d00d0dc8be2c66df517585f87d4028d5684b52e4989e29658",
        )
    refs = []
    for filename, text in sources.items():
        ref = texts.setdefault(text.strip(), len(texts) + 1)
        refs.append({"file": filename, "text": ref - 1})
    key = f"{name} {pkg['version']}"
    entries.append(
        {
            "name": key,
            "license": pkg["license"],
            "source": f"https://crates.io/crates/{name}/{pkg['version']}",
            "refs": refs,
        }
    )
# The bindings and the Microsoft loader embedded in them have different terms.
loader = manifests["webview2-com-sys"] / "x64" / "WebView2LoaderStatic.lib"
if hashlib.sha256(loader.read_bytes()).hexdigest() != (
    "89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8"
):
    raise RuntimeError("Verify the WebView2 loader version and notices before packaging")
loader_notices = {
    "WebView2-LICENSE.txt": "0af8f1b807512aae39c2ac1aa4d0cae65cabecb6fd554b8439a5162a0d6eca55",
    "WebView2-NOTICE.txt": "106423785c5b7eba0a8e61d1837f2132e9c828e20ad530f565d981c1df60dd90",
}
refs = []
for filename, expected in loader_notices.items():
    ref = texts.setdefault(extra_text(filename, expected).strip(), len(texts) + 1)
    refs.append({"file": filename, "text": ref - 1})
entries.append({
    "name": "Microsoft.Web.WebView2 Loader 1.0.3800.47",
    "license": "BSD-3-Clause",
    "source": "https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47",
    "refs": refs,
})
entries.sort(key=lambda e: e["name"].casefold())
output = root / "assets/components.json"
output.write_text(
    json.dumps(
        {"packages": entries, "texts": list(texts)}, ensure_ascii=False, indent=2
    )
    + "\n",
    encoding="utf-8",
    newline="\n",
)
print(len(packages), "Cargo packages and WebView2 Loader,", len(texts), "texts,", output.stat().st_size, "bytes")
