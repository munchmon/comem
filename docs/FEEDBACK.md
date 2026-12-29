# 익명 의견 보내기

설정 맨 아래 `의견 보내기`에 쓴 글이 의견 받는 서버(`src-tauri/src/lib.rs`의 `FEEDBACK_URL`)로 간다.

## 무엇을 보내나

- **글만 보낸다.** 앱은 `{"text": "..."}` 하나만 POST 한다 (`send_feedback`)
- 이름·이메일·버전·기기 정보·설정·클립보드 기록은 보내지 않는다
- 비어 있거나 100글자가 넘으면 보내지 않는다 (서버는 예전 버전을 위해 5,000자까지 받는다)

## 받는 쪽 (`server/feedback/`)

- `app.py`: 파이썬 표준 라이브러리만 쓰는 작은 서버. **글과 받은 시각(분 단위)만** SQLite에 저장한다.
  접속 기록(IP 포함)을 끄고, IP·헤더·기기 정보를 저장하지도 출력하지도 않는다
- `docker-compose.yml`: 위 서버를 컨테이너로 띄우는 예. 호스트 포트는 열지 않고, 앞단 리버스 프록시가 같은 도커 네트워크에서 부른다
- `nginx-location.conf`: 앞단 nginx에 넣는 설정 예. 접속 기록을 끄고, 남용을 막는 요청 제한(1분에 6번)을 걸되 그 기록도 남기지 않는다

받은 의견 보기:

```sh
docker exec -e PYTHONIOENCODING=utf-8 copymem-feedback python /app/app.py list
```
