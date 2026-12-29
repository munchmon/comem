# 자동 업데이트

설치된 CoMem은 `tauri.conf.json`의 `plugins.updater.endpoints`에 적힌 `latest.json`을 읽어서
더 높은 버전이 있으면 받아서 설치하고 다시 시작한다 (공식 `tauri-plugin-updater`).

- 언제: 시작 30초 뒤, 그 뒤로 6시간마다. 설정 `자동 업데이트`를 끄면 건너뛴다 (개발 빌드는 항상 건너뜀)
- 직접: 설정 → `업데이트 확인` → 새 버전이 있으면 같은 버튼이 `설치`로 바뀐다
- Windows는 NSIS 설치 파일을 `passive` 모드(진행 막대만 표시)로 실행한다. 사용자별 설치라 관리자 권한이 필요 없다

## 서명 키

업데이트 파일은 minisign 키로 서명하고, 앱은 `tauri.conf.json`의 `plugins.updater.pubkey`로 검증한다.
공개 키만 저장소에 있다. **비밀 키와 그 비밀번호는 저장소에도 서버에도 올리지 않는다.**
키를 잃어버리거나 바꾸면 이미 설치된 앱은 더 이상 업데이트되지 않는다 (손으로 새로 설치해야 함).

혼자 쓸 앱을 빌드할 때는 키가 필요 없다 ([BUILD.ko.md](BUILD.ko.md)). 자기 버전을 배포하려면 자기 키를 만들고 `pubkey`와 `endpoints`를 바꾼다:

```powershell
npx tauri signer generate -w $HOME\.tauri\copymem-updater.key
```

## latest.json 형식

```json
{
  "version": "0.2.0",
  "pub_date": "2026-11-23T09:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<CoMem_0.2.0_x64-setup.exe.sig 파일 내용>",
      "url": "<설치 파일 주소>/CoMem_0.2.0_x64-setup.exe"
    }
  }
}
```

`notes`(변경 내용)는 넣어도 되지만 지금 UI는 쓰지 않는다. BOM 없는 UTF-8이어야 한다.

## 배포 절차

1. **버전 올리기** — `src-tauri/tauri.conf.json`의 `version` (`package.json`, `Cargo.toml`도 맞춰 둔다).
   서버의 `latest.json`보다 높아야 한다. 업데이터는 앞으로만 간다
2. **빌드·서명** — 키 비밀번호를 물어본다. 설치 파일, `.sig`, `latest.json`이
   `src-tauri\target\release\bundle\nsis\`에 생긴다

   ```powershell
   powershell -File scripts\release.ps1
   ```

3. **올리기** — 설치 파일 먼저, `latest.json`은 마지막에 (없는 파일을 가리키는 순간이 없게)
4. **확인** — 서버의 `latest.json`이 새 버전을 보여 주는지, 이전 버전 앱의 설정 → `업데이트 확인`에 새 버전이 뜨는지

잘못된 버전을 올렸으면 이전 `latest.json`을 다시 올려 퍼지는 것을 멈추고, 고친 것을 더 높은 버전으로 낸다.
