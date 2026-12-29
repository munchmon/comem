# CoMem 익명 의견 받기.
#
# 앱의 설정 → 의견 보내기가 {"text": "..."} 하나만 POST 한다.
# **글과 받은 시각만 저장한다.** IP, 기기, 버전, 헤더는 저장하지도 출력하지도 않는다.
# 앞단 nginx도 이 주소는 access_log off, 요청 제한 기록은 info 등급이라 남지 않는다.
#
# 읽기:  docker exec copymem-feedback python /app/app.py list [개수]
import json
import os
import sqlite3
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

DB = os.environ.get("FB_DB", "/data/feedback.db")
PORT = int(os.environ.get("FB_PORT", "8095"))
MAX_CHARS = 5000


def db():
    conn = sqlite3.connect(DB)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS feedback (id INTEGER PRIMARY KEY, received_at TEXT NOT NULL, text TEXT NOT NULL)"
    )
    return conn


class Handler(BaseHTTPRequestHandler):
    # 기본 접속 기록(IP 포함)을 끈다
    def log_message(self, *args):
        pass

    def reply(self, code, body=b""):
        self.send_response(code)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.reply(200 if self.path == "/health" else 404, b"ok" if self.path == "/health" else b"")

    def do_POST(self):
        if self.path != "/copymem/feedback":
            return self.reply(404)
        try:
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 64 * 1024:
                return self.reply(413)
            text = str(json.loads(self.rfile.read(size))["text"]).strip()
        except Exception:
            return self.reply(400)
        if not text or len(text) > MAX_CHARS:
            return self.reply(400)
        with db() as conn:
            conn.execute(
                "INSERT INTO feedback (received_at, text) VALUES (?, ?)",
                (time.strftime("%Y-%m-%d %H:%M"), text),
            )
        self.reply(204)


def list_feedback(limit):
    rows = db().execute("SELECT id, received_at, text FROM feedback ORDER BY id DESC LIMIT ?", (limit,)).fetchall()
    for id_, at, text in reversed(rows):
        print(f"#{id_}  {at}\n{text}\n")


if __name__ == "__main__":
    if sys.argv[1:2] == ["list"]:
        list_feedback(int(sys.argv[2]) if len(sys.argv) > 2 else 50)
    else:
        db().close()
        ThreadingHTTPServer(("0.0.0.0", PORT), Handler).serve_forever()
