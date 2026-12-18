"""Собирает локальный ZIP из готовой версии. Запускать после tools/release.ps1."""

from pathlib import Path
import hashlib
import sys
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["package"][
    "version"
]
exe = root / "target/release/listok.exe"
note = (root / "docs/Запуск.txt").read_text(encoding="utf-8")
if version not in note.splitlines()[0]:
    sys.exit("Обновите номер версии в docs/Запуск.txt")
if not exe.is_file():
    sys.exit("Сначала соберите приложение в режиме release.")
data = exe.read_bytes()
for folder in (Path.home(), root):
    for marker in (str(folder), folder.as_posix()):
        if marker.encode() in data or marker.encode("utf-16le") in data:
            sys.exit("В EXE остался путь с компьютера сборки. Запустите tools/release.ps1.")
if not data.startswith(b"MZ") or version.encode("utf-16le") not in data:
    sys.exit("Версия приложения не соответствует Cargo.toml.")
out = Path(sys.argv[1]) if len(sys.argv) > 1 else root
out.mkdir(exist_ok=True, parents=True)
dest = out / f"Листок-{version}-Windows-x64.zip"
entries = {
    "Листок.exe": data,
    "Как запустить.txt": note.replace("\n", "\r\n").encode("utf-8-sig"),
}
with zipfile.ZipFile(
    dest, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=9
) as package:
    for name, payload in entries.items():
        package.writestr(name, payload)
with zipfile.ZipFile(dest) as package:
    assert package.namelist() == list(entries)
    for name, expected in entries.items():
        assert package.read(name) == expected
print(dest)
print("EXE SHA-256", hashlib.sha256(data).hexdigest())
print("ZIP SHA-256", hashlib.sha256(dest.read_bytes()).hexdigest())
