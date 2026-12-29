# 오픈소스 라이선스 고지 (Third-party notices)

CoMem 자체는 GPL-3.0-or-later (`LICENSE`). 아래 오픈소스 소프트웨어를 함께 배포하거나 포함하며, 각 저작권은 원저작자에게 있다.
이 파일은 `scripts/third_party.py`로 다시 만든다 (Rust 라이브러리 목록은 자동, 이 머리말은 `scripts/third_party_header.md`).

## 함께 배포하는 파일

### PaddleOCR 모델 (PP-OCRv5) — Apache License 2.0

- 원본: https://github.com/PaddlePaddle/PaddleOCR
- Copyright (c) PaddlePaddle Authors. All Rights Reserved.
- 포함 파일: `resources/ocr/det.onnx` (PP-OCRv5 mobile 글자 위치 검출), `resources/ocr/rec.onnx` (한국어 글자 인식), `resources/ocr/dict.txt` (인식 글자 사전)
- **변경 사항:** ONNX Runtime에서 실행하도록 원래 PaddlePaddle 형식의 모델을 ONNX 형식으로 변환한 것을 쓴다.
- CoMem은 PaddlePaddle·PaddleOCR 프로젝트와 관계가 없으며 그 승인을 받은 제품이 아니다.
- 라이선스 전문: 아래 "Apache License 2.0 전문", 설치 폴더의 `resources/ocr/LICENSE.txt`

### ONNX Runtime — MIT License

- 원본: https://github.com/microsoft/onnxruntime (Rust 연결: `ort` 크레이트)
- Copyright (c) Microsoft Corporation.
- 글자 인식 모델을 실행하는 엔진. 실행 파일 안에 포함되어 있다.

### Microsoft Visual C++ 런타임 — Microsoft 재배포 조건

- `msvcp140.dll`, `msvcp140_1.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`
- Microsoft Visual Studio의 재배포 가능 파일(Redistributable)로, 앱과 함께 설치하는 것이 허용된다. 오픈소스가 아니다.

### SQLite — Public Domain

- 원본: https://sqlite.org (`rusqlite`의 bundled 기능으로 실행 파일 안에 포함)
- SQLite는 저작권을 주장하지 않는 공개 도메인 소프트웨어다.

### Tauri — MIT 또는 Apache License 2.0

- 원본: https://tauri.app
- Copyright (c) Tauri Programme within The Commons Conservancy.
- 아래 Rust 라이브러리 목록에 함께 포함된다.
