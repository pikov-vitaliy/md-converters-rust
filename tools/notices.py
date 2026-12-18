"""Собирает локальный справочник библиотек после обновления Cargo.lock.
Не участвует в сборке и работе приложения. Запускать из каталога проекта.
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
assert (
    hashlib.sha256(webview.read_bytes().replace(b"\r\n", b"\n")).hexdigest()
    == "0dcf41516e608bbcb6cdc5229feb7b86fe4a643b85e7df251133c93408fdac73"
)
mit = webview.read_text(encoding="utf-8").split("Permission is hereby granted", 1)[1]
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
            assert pkg["license"] == "MIT"
            sources["webview2-rs LICENSE"] = webview.read_text(encoding="utf-8")
        elif name == "clipboard-win":
            assert pkg["license"] == "BSL-1.0"
            sources["Boost Software License 1.0"] = (
                manifests["error-code"] / "LICENSE"
            ).read_text(encoding="utf-8")
        elif name in {"adobe-cmap-parser", "type1-encoding-parser", "pdf-extract"}:
            assert pkg["license"] == "MIT"
            authors = ", ".join(a.split("<")[0].strip() for a in pkg["authors"])
            sources["MIT"] = (
                f"Author listed in Cargo.toml: {authors}\nMIT License\n\nPermission is hereby granted"
                + mit
            )
        else:
            raise RuntimeError(f"Проверьте условия и авторство пакета {name}")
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
output = root / "assets/components.json"
output.write_text(
    json.dumps(
        {"packages": entries, "texts": list(texts)}, ensure_ascii=False, indent=2
    )
    + "\n",
    encoding="utf-8",
    newline="\n",
)
print(len(packages), "packages,", len(texts), "texts,", output.stat().st_size, "bytes")
