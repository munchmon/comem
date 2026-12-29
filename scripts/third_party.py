"""THIRD_PARTY_NOTICES.md 를 다시 만든다 (의존성이 바뀌면 실행).

사용: python scripts/third_party.py
- 손으로 쓴 머리말(PaddleOCR, ONNX Runtime 등)은 scripts/third_party_header.md
- Rust 의존성 목록은 cargo metadata에서 (Windows 빌드에 실제로 들어가는 것만)
- 라이선스 전문(Apache-2.0, MIT)은 cargo 레지스트리의 serde 크레이트에서 복사
"""
import glob
import json
import os
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TAURI = os.path.join(ROOT, "src-tauri")


def rust_packages():
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=TAURI, capture_output=True, text=True, check=True, encoding="utf-8",
    ).stdout
    meta = json.loads(out)
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next(p["id"] for p in meta["packages"] if p["name"] == "copymem")
    seen, stack = set(), [root]
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            # 개발용(dev) 의존성은 빼고, 실제 빌드에 들어가는 것만
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    seen.discard(root)
    return sorted(
        {(pkgs[i]["name"], pkgs[i]["version"], pkgs[i]["license"] or "-", pkgs[i].get("repository") or "") for i in seen}
    )


def license_text(name):
    hits = glob.glob(os.path.expanduser(f"~/.cargo/registry/src/*/serde-1.*/{name}"))
    if not hits:
        raise SystemExit(f"{name} 를 cargo 레지스트리에서 찾지 못했습니다 (cargo build를 한 번 하세요)")
    return open(sorted(hits)[-1], encoding="utf-8").read().strip()


def main():
    header = open(os.path.join(ROOT, "scripts", "third_party_header.md"), encoding="utf-8").read().strip()
    rows = "\n".join(f"| {n} | {v} | {lic} |" for n, v, lic, _ in rust_packages())
    body = f"""{header}

## Rust 라이브러리 ({rows.count(chr(10)) + 1}개, Windows 빌드 기준)

각 라이브러리의 저작권 표시와 원문은 crates.io의 해당 버전 소스에 있다.
`MIT OR Apache-2.0`처럼 고를 수 있는 것은 그중 하나로 쓴다. MPL-2.0 라이브러리는 고치지 않고 그대로 쓴다.

| 이름 | 버전 | 라이선스 |
|---|---|---|
{rows}

## Apache License 2.0 전문

```
{license_text("LICENSE-APACHE")}
```

## MIT License 전문

```
{license_text("LICENSE-MIT")}
```
"""
    with open(os.path.join(ROOT, "THIRD_PARTY_NOTICES.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(body)
    print("THIRD_PARTY_NOTICES.md 갱신")


if __name__ == "__main__":
    main()
