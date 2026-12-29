"""README 데모 녹화. 실제 앱(별도 데이터 폴더 com.copymem.demo)을 마우스·키보드로 조작하며 화면을 찍는다.

  npx tauri build --debug --no-bundle --config scripts/demo/demo.conf.json
  python scripts/demo/record.py ko out/ hero queue merge select edit ocr   # 결과: out/hero-ko.mp4, .webp …

- 필요한 것: ffmpeg, Edge, Pillow (pip install pillow)
- 마우스가 15초 동안 가만히 있으면 시작한다. 녹화하는 동안(장면마다 약 25초) 마우스와 키보드를 만지지 않는다. 화면 배율 100%, 1920x1080 기준
- 설치된 CoMem이 켜져 있으면 데모 내용이 진짜 기록에 섞이므로 시작하지 않는다
"""
import base64, ctypes, io, json, os, queue, re, shutil, sqlite3, subprocess, sys, tempfile, threading, time
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
EXE = HERE.parent.parent / "src-tauri/target/debug/copymem.exe"
DATA = Path(os.environ["APPDATA"]) / "com.copymem.demo"
CACHE = Path(os.environ["LOCALAPPDATA"]) / "com.copymem.demo"
EDGE = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
W, H = 1280, 860
u32 = ctypes.WinDLL("user32", use_last_error=True)
u32.SetProcessDPIAware()
u32.FindWindowW.restype = wintypes.HWND
for f in (u32.GetTopWindow, u32.GetWindow): f.restype = wintypes.HWND
u32.GetTopWindow.argtypes, u32.GetWindow.argtypes = [wintypes.HWND], [wintypes.HWND, wintypes.UINT]
for f in ("IsWindowVisible", "IsIconic"): getattr(u32, f).argtypes = [wintypes.HWND]
u32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.c_void_p]
u32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.c_void_p]
u32.GetClassNameW.argtypes = u32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
u32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND] + [ctypes.c_int] * 4 + [ctypes.c_uint]

IMG, MEMO = "@image", "@image-contact"
ORDER = [1, 3, 0, 2]  # queue 장면에서 고르는 순서 (목록에서의 위치): 이름, 전화, 이메일, 주소
CHART = {"ko": ("2026년 3분기 매출 보고서", "전년 동기 대비 18% 증가", "담당 김하늘 010-0000-1234"),
         "en": ("Sales Report Q3 2026", "Up 18% from last year", "Contact: Jamie Carter 555-0142")}
SCENES = {
    "ko": dict(
        hero=dict(scene=dict(kind="chat", title="메신저", placeholder="메시지 입력", messages=["회의는 목요일 3시, 3층 대회의실이에요", "사무실 주소도 보내 주실래요?"]),
                  items=["내일 점심 11시 반에 정문 앞에서 봐요", "haneul@example.com", "서울시 중구 세종대로 110", "010-0000-1234", "장바구니: 우유, 달걀, 빵"], search="세종",
                  say=["복사하면 자동으로 쌓이고", "단축키로 열어서", "검색하고", "클릭하면 바로 붙여넣기"]),
        queue=dict(scene=dict(kind="form", title="배송 정보", fields=["이름", "전화번호", "이메일", "주소"]),
                   items=["haneul@example.com", "김하늘", "서울시 중구 세종대로 110", "010-0000-1234", "회의는 목요일 오후 3시", "장바구니: 우유, 달걀, 빵"],
                   say=["붙여넣을 순서대로 고르고", "순서대로 붙여넣기를 누르면", "Ctrl+V 한 번에 하나씩", "끝!"]),
        merge=dict(scene=dict(kind="doc", title="회의 메모"), items=["다음 회의는 목요일 오후 3시", IMG, "3분기 매출 요약", "장바구니: 우유, 달걀, 빵"],
                   say=["글과 이미지를 함께 고르고", "한 번에 붙여넣기를 누른 다음", "Ctrl+V 한 번이면 끝!"]),
        select=dict(scene=dict(kind="none"), items=["haneul@example.com", "김하늘", "서울시 중구 세종대로 110", "010-0000-1234", "회의는 목요일 오후 3시"],
                    say=["여러 개 고르기", "Ctrl을 누르고 하나씩", "Shift를 누르고 한꺼번에"]),
        edit=dict(scene=dict(kind="none", low=True), items=[MEMO, "김하늘", "서울시 중구 세종대로 110"],
                  say=["연필을 누르면 바로 편집", "화살표로 짚고", "연락처는 모자이크", "Ctrl+C로 복사하고", "Esc로 닫으면 기록에 쌓여요"]),
        ocr=dict(scene=dict(kind="doc", title="메모"), items=[IMG, "김하늘", "서울시 중구 세종대로 110"],
                 say=["이미지 속 글자를", "PC 안에서 바로 읽어서", "글자만 복사", "어디든 붙여넣기"])),
    "en": dict(
        hero=dict(scene=dict(kind="chat", title="Messages", placeholder="Type a message", messages=["Meeting is Thursday at 3, room 301", "Could you send me the office address?"]),
                  items=["Lunch tomorrow at 11:30, main entrance", "jamie@example.com", "123 Maple Street, Springfield", "555-0142", "Groceries: milk, eggs, bread"], search="maple",
                  say=["Everything you copy is kept", "Open it with a hotkey", "Search", "Click to paste"]),
        queue=dict(scene=dict(kind="form", title="Shipping details", fields=["Name", "Phone", "Email", "Address"]),
                   items=["jamie@example.com", "Jamie Carter", "123 Maple Street, Springfield", "555-0142", "Meeting moved to Thursday 3 PM", "Groceries: milk, eggs, bread"],
                   say=["Pick items in the order you need", "Start pasting in order", "Each Ctrl+V pastes the next one", "Done!"]),
        merge=dict(scene=dict(kind="doc", title="Meeting notes"), items=["Next meeting: Thursday 3 PM", IMG, "Q3 sales summary", "Groceries: milk, eggs, bread"],
                   say=["Pick text and images together", "Combine them", "One Ctrl+V pastes it all"]),
        select=dict(scene=dict(kind="none"), items=["jamie@example.com", "Jamie Carter", "123 Maple Street, Springfield", "555-0142", "Meeting moved to Thursday 3 PM"],
                    say=["Select multiple items", "Hold Ctrl to add one by one", "Hold Shift to select a range"]),
        edit=dict(scene=dict(kind="none", low=True), items=[MEMO, "Jamie Carter", "123 Maple Street, Springfield"],
                  say=["Click the pencil to edit", "Point with an arrow", "Pixelate private details", "Ctrl+C to copy", "Esc to close. It's in your history"]),
        ocr=dict(scene=dict(kind="doc", title="Notes"), items=[IMG, "Jamie Carter", "123 Maple Street, Springfield"],
                 say=["Text inside an image", "Read right on your PC", "Copy just the text", "Paste it anywhere"])),
}


def chart(lang, contact):
    title, sub, who = CHART[lang]
    font = lambda name, size: ImageFont.truetype(rf"C:\Windows\Fonts\{name}.ttf", size)
    img = Image.new("RGB", (760, 440), "white")
    d = ImageDraw.Draw(img)
    d.text((40, 24), title, "#1f2a3a", font("malgunbd", 32))
    d.text((40, 72), sub, "#5b6475", font("malgun", 22))
    base = 385 if contact else 415
    for i, h in enumerate([95, 135, 115, 180, 160, 255]):
        d.rectangle([60 + i * 112, base - h, 130 + i * 112, base], "#005fb8" if i == 5 else "#b9d4ee")
    if contact: d.text((40, 397), who, "#1f2a3a", font("malgun", 22))
    return img


# ---------- 무대 페이지 ----------
events, report = queue.Queue(), queue.Queue()


class Stage(BaseHTTPRequestHandler):
    def log_message(self, *a): pass

    def do_GET(self):
        self.send_response(200)
        if self.path != "/events":
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            return self.wfile.write((HERE / "stage.html").read_bytes())
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        try:
            while True:
                self.wfile.write(f"data: {json.dumps(events.get())}\n\n".encode())
                self.wfile.flush()
        except ConnectionError: pass  # 무대 창을 닫음

    def do_POST(self):
        report.put(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        self.send_response(204)
        self.end_headers()


def stage(**s): events.put(s)


# ---------- 마우스·키보드 ----------
# 마우스가 없는 PC에서는 Windows가 커서를 숨긴다. 위치를 적어 두었다가 영상에 직접 그린다
track, clicks = [], []  # (시각, x, y), 시각


class Disturbed(Exception): pass


guard = None  # 녹화 중: 우리 것이 아닌 창이 무대 위에 있으면 그 창 제목을 돌려준다


def check():
    if guard and (title := guard()): raise Disturbed(f"다른 창이 끼어듦: {title}")


def foreign_window(own_exes, region):
    """무대(Edge)보다 앞에 있고 녹화 영역에 걸친 남의 창"""
    x, y = region
    h = u32.GetTopWindow(None)
    while h:
        r, pid, cls, cloaked = wintypes.RECT(), wintypes.DWORD(), ctypes.create_unicode_buffer(64), wintypes.DWORD()
        if u32.IsWindowVisible(h) and not u32.IsIconic(h):
            u32.GetWindowRect(h, ctypes.byref(r))
            ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(h), 14, ctypes.byref(cloaked), 4)
            u32.GetWindowThreadProcessId(h, ctypes.byref(pid))
            u32.GetClassNameW(h, cls, 64)
            if pid.value == own_exes["stage"]() and cls.value == "Chrome_WidgetWin_1": return None
            hit = r.right > x and r.left < x + W and r.bottom > y and r.top < y + H and r.right - r.left > 20 and r.bottom - r.top > 20
            if hit and not cloaked.value and pid.value not in own_exes["pids"]() and not cls.value.startswith("Shell_"):
                t = ctypes.create_unicode_buffer(100)
                u32.GetWindowTextW(h, t, 100)
                tooltip = not t.value and r.bottom - r.top < 60  # 버튼에 마우스를 올리면 뜨는 도움말 (웹뷰 프로세스의 창)
                if not tooltip: return t.value or cls.value
        h = u32.GetWindow(h, 2)
    return "무대가 보이지 않음"


def set_cursor(x, y):
    u32.SetCursorPos(round(x), round(y))
    track.append((time.time(), round(x), round(y)))


def move(x, y, sec=0.55):
    p = wintypes.POINT()
    u32.GetCursorPos(ctypes.byref(p))
    if track and (p.x, p.y) != track[-1][1:]:
        raise Disturbed("누가 마우스를 움직임")
    t0 = time.perf_counter()
    while (k := min(1, (time.perf_counter() - t0) / sec)) < 1:
        e = k * k * (3 - 2 * k)
        set_cursor(p.x + (x - p.x) * e, p.y + (y - p.y) * e)
        time.sleep(0.008)
    set_cursor(x, y)


def click(x, y, sec=0.55):
    move(x, y, sec)
    time.sleep(0.1)
    check()
    clicks.append(time.time())
    u32.mouse_event(2, 0, 0, 0, 0)
    time.sleep(0.05)
    u32.mouse_event(4, 0, 0, 0, 0)


def key(vk, flags=0):  # 스캔 코드가 없으면 웹 화면에서 e.code가 비어 단축키가 안 먹는다
    u32.keybd_event(vk, u32.MapVirtualKeyW(vk, 0), flags, 0)


def press(*vk):
    check()
    for k in vk: key(k); time.sleep(0.02)
    for k in reversed(vk): key(k, 2)


def drag(x1, y1, x2, y2, sec=0.8):
    move(x1, y1)
    time.sleep(0.1)
    clicks.append(time.time())
    u32.mouse_event(2, 0, 0, 0, 0)
    time.sleep(0.1)
    move(x2, y2, sec)
    time.sleep(0.1)
    u32.mouse_event(4, 0, 0, 0, 0)


class hold:  # with hold(0x11): Ctrl을 누르고 있는 동안
    def __init__(self, vk): self.vk = vk
    def __enter__(self): key(self.vk)
    def __exit__(self, *a): key(self.vk, 2)


def type_text(text):  # 한글 입력기와 상관없이 글자를 그대로 넣는다
    class KI(ctypes.Structure): _fields_ = [("vk", wintypes.WORD), ("scan", wintypes.WORD), ("flags", wintypes.DWORD), ("time", wintypes.DWORD), ("extra", ctypes.c_size_t)]
    class INPUT(ctypes.Structure): _fields_ = [("type", wintypes.DWORD), ("ki", KI), ("pad", ctypes.c_ubyte * 8)]
    for ch in text:
        for flags in (4, 6):
            u32.SendInput(1, ctypes.byref(INPUT(1, KI(0, ord(ch), flags, 0, 0))), ctypes.sizeof(INPUT))
        time.sleep(0.16)


def idle_seconds():
    class LI(ctypes.Structure): _fields_ = [("n", wintypes.UINT), ("t", wintypes.DWORD)]
    li = LI(8, 0)
    u32.GetLastInputInfo(ctypes.byref(li))
    return (ctypes.windll.kernel32.GetTickCount() - li.t) / 1000


# ---------- 준비 ----------
def seed(lang, name):
    for d in (DATA, CACHE): shutil.rmtree(d, ignore_errors=True)
    (DATA / "images").mkdir(parents=True)
    db = sqlite3.connect(DATA / "copymem.db")
    db.executescript("""CREATE TABLE items (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, hash TEXT NOT NULL UNIQUE, text TEXT,
        thumb TEXT, width INTEGER, height INTEGER, pinned INTEGER NOT NULL DEFAULT 0, used_at INTEGER NOT NULL);
        CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);""")
    now = int(time.time() * 1000)
    for i, text in enumerate(SCENES[lang][name]["items"]):
        at = now - (i + 1) * 47_000
        if text in (IMG, MEMO):
            img, buf = chart(lang, text == MEMO), io.BytesIO()
            img.save(buf, "PNG")
            thumb = "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode()
            id = db.execute("INSERT INTO items (kind, hash, thumb, width, height, used_at) VALUES ('image', ?, ?, ?, ?, ?)", (f"demo{i}", thumb, *img.size, at)).lastrowid
            (DATA / "images" / f"{id}.png").write_bytes(buf.getvalue())
        else:
            db.execute("INSERT INTO items (kind, hash, text, used_at) VALUES ('text', ?, ?, ?)", (f"demo{i}", text, at))
    # 무대를 클릭해도 팝업이 가려지지 않게 항상 위에 둔다. 편집 장면은 편집기가 팝업 위로 와야 하므로 끈다
    db.execute("INSERT INTO settings VALUES ('app', ?)", (json.dumps(dict(lang=lang, linkPreview=False, sourceApp=False, autoUpdate=False, toast="off", alwaysOnTop=name != "edit")),))
    db.commit()
    db.close()


def query(sql):
    db = sqlite3.connect(DATA / "copymem.db", timeout=5)
    try: return db.execute(sql).fetchall()
    finally: db.close()


def wait(fn, sec=15, step=0.1):
    end = time.time() + sec
    while time.time() < end:
        if v := fn(): return v
        time.sleep(step)
    raise TimeoutError("기다리던 창이나 결과가 나오지 않음")


window = lambda title: (h := u32.FindWindowW(None, title)) and u32.IsWindowVisible(h) and h
ps = lambda c: subprocess.run(["powershell", "-NoProfile", "-STA", "-Command", c], capture_output=True, timeout=20).stdout.decode(errors="replace").strip()


class Ctx: pass


def shoot(name, lang, out):
    """한 장면을 찍는다. 결과가 맞으면 인코딩에 필요한 것을 돌려준다"""
    track.clear(); clicks.clear()
    global events, guard
    guard = None
    events = queue.Queue()
    data = SCENES[lang][name]
    seed(lang, name)
    area = wintypes.RECT()
    u32.SystemParametersInfoW(48, 0, ctypes.byref(area), 0)
    c = Ctx()
    c.rx, c.ry = area.right - W, area.bottom - H
    c.px, c.py, c.ph = c.rx + W - 440 - 16, c.ry + 16, H - 16 - 150 - 16 - 12  # 팝업: 토스트(오른쪽 아래) 바로 위
    c.lang, c.data = lang, data
    c.say = lambda i, keys=(): stage(caption=data["say"][i], keys=list(keys))
    c.field = lambda i: (c.rx + 48 + 300, c.ry + 48 + 40 + 22 + 33 + 16 + 14 + 26 + 26 + i * 90)
    c.card = lambda top, dx=150, dy=50: (c.px + dx, c.py + top + dy)  # 목록에서 top 위치에 있는 카드
    server = ThreadingHTTPServer(("127.0.0.1", 0), Stage)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    profile = tempfile.mkdtemp(prefix="comem-demo-")
    # 글자를 고르면 뜨는 Edge의 작은 메뉴를 끈다
    (Path(profile) / "Default").mkdir()
    (Path(profile) / "Default" / "Preferences").write_text('{"edge_quick_search": {"show_mini_menu": false}}')
    raw = out / f"{name}-{lang}.raw.mp4"
    app = edge = rec = None
    try:
        app = subprocess.Popen([str(EXE)])
        edge = subprocess.Popen([EDGE, f"--user-data-dir={profile}", "--no-first-run", "--disable-sync", "--lang=" + lang, "--kiosk", f"http://127.0.0.1:{server.server_port}/", "--edge-kiosk-type=fullscreen"])
        stage(region=[c.rx, c.ry, W, H], scene=data["scene"], caption=data["say"][0] if name == "select" else "", keys=[])
        time.sleep(4)
        click(c.rx + 420, c.ry + H - 20, 0.2)  # 무대를 앞으로
        time.sleep(0.3)
        if name != "hero":  # hero는 팝업을 여는 것부터 보여 준다
            press(0x11, 0x10, 0x56)  # Ctrl+Shift+V
            popup = wait(lambda: window("CoMem"))
            u32.SetWindowPos(popup, None, c.px, c.py, 440, c.ph, 0x14)
            time.sleep(1.2)
        move(c.rx + 640, c.ry + 640, 0.2)
        guard = lambda: foreign_window(dict(stage=lambda: edge.pid, pids=lambda: {app.pid}), (c.rx, c.ry))
        check()
        rec = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "info", "-nostats", "-f", "gdigrab", "-draw_mouse", "0", "-framerate", "30", "-offset_x", str(c.rx), "-offset_y", str(c.ry), "-video_size", f"{W}x{H}", "-i", "desktop",
                                "-c:v", "libx264", "-preset", "ultrafast", "-qp", "0", str(raw)], stdin=subprocess.PIPE, stderr=subprocess.PIPE)
        time.sleep(1.3)
        ok = globals()["scene_" + name](c)
        check()
        log = rec.communicate(b"q", timeout=30)[1].decode(errors="replace")
        started = float(re.search(r"start: ([\d.]+)", log)[1])  # gdigrab의 시작 시각 (유닉스 시각)
        print(f"{name}-{lang}:", "맞음" if ok else "틀림", flush=True)
        if not ok: raw.replace(out / f"{name}-{lang}.fail.mp4")  # 왜 틀렸는지 볼 수 있게 남긴다
        if ok: return raw, out / f"{name}-{lang}", started, c.rx, c.ry, list(track), list(clicks)
    except (Disturbed, TimeoutError) as e:
        print(f"{name}-{lang}: 중단 ({e})", flush=True)
    finally:
        guard = None
        for vk in (0x10, 0x11): key(vk, 2)
        if rec and rec.poll() is None: rec.kill()
        for p in (app, edge):
            if p: subprocess.run(["taskkill", "/f", "/t", "/pid", str(p.pid)], capture_output=True)
        server.shutdown()
        time.sleep(1)
        if "started" not in locals(): raw.unlink(missing_ok=True)
        for d in (DATA, CACHE, profile): shutil.rmtree(d, ignore_errors=True)


def page():
    stage(report=True)
    v = report.get(timeout=5)
    print("  화면 내용:", v)
    return v


def main(lang, out, *names):
    if b"copymem.exe" in subprocess.run('tasklist /fi "imagename eq copymem.exe" /nh', capture_output=True).stdout.lower():
        raise SystemExit("CoMem이 켜져 있습니다. 트레이에서 종료한 뒤 다시 실행하세요")
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    wait(lambda: idle_seconds() > 15, 540, 0.5)
    old_clip = ps("[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes([string](Get-Clipboard -Raw)))")
    done = []
    try:
        for name in names:
            for _ in range(2):
                if shot := shoot(name, lang, out):
                    done.append(shot)
                    break
                wait(lambda: idle_seconds() > 15, 300, 0.5)  # 조용해지면 다시
    finally:
        ps(f"$t=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{old_clip}')); if($t){{Set-Clipboard $t}}else{{Set-Clipboard $null}}")
        print("화면 사용 끝", flush=True)
        for shot in done: encode(*shot)
    return len(done) == len(names)


# ---------- 장면 (맞게 끝났으면 True) ----------
# 카드 높이: 글 110, 이미지 240, 사이 10. 목록은 팝업 위에서 110부터
def scene_hero(c):
    c.say(0)
    move(c.rx + 200, c.ry + 48 + 40 + 28 + 26)
    for _ in range(3): u32.mouse_event(2, 0, 0, 0, 0); u32.mouse_event(4, 0, 0, 0, 0); time.sleep(0.05)
    clicks.append(time.time())
    time.sleep(0.5)
    c.say(0, ["Ctrl", "C"])
    press(0x11, 0x43)
    time.sleep(1.3)
    click(c.rx + 300, c.ry + 48 + 40 + 520 - 24 - 25)
    time.sleep(0.4)
    c.say(1, ["Ctrl", "Shift", "V"])
    press(0x11, 0x10, 0x56)
    popup = wait(lambda: window("CoMem"))
    time.sleep(1.5)
    c.say(2)
    type_text(c.data["search"])
    time.sleep(0.9)
    c.say(3)
    r = wintypes.RECT()
    u32.GetWindowRect(popup, ctypes.byref(r))
    click(r.left + 150, r.top + 160, 0.6)
    time.sleep(1.2)
    press(0x0D)
    time.sleep(1.6)
    return page() == [c.data["items"][2]]


def scene_queue(c):
    click(*c.field(0))
    time.sleep(0.4)
    c.say(0)
    click(*c.card(110 + ORDER[0] * 120, 39, 85), 0.7)  # ⊕
    for i in ORDER[1:]:
        time.sleep(0.25)
        click(*c.card(110 + i * 120), 0.45)
    time.sleep(0.5)
    c.say(1)
    click(c.px + 105, c.py + c.ph - 32, 0.6)
    time.sleep(1.1)
    for n in range(4):
        c.say(2, ["Ctrl", "V"])
        press(0x11, 0x56)
        time.sleep(0.95)
        if n < 3:
            c.say(2, ["Tab"])
            press(0x09)
            time.sleep(0.45)
    c.say(3)
    time.sleep(1.8)
    return page() == [c.data["items"][i] for i in ORDER]


def scene_merge(c):
    c.say(0)
    click(*c.card(480, 39, 85), 0.7)
    time.sleep(0.4)
    click(*c.card(230, 330, 60))
    time.sleep(0.4)
    click(*c.card(110))
    time.sleep(0.6)
    c.say(1)
    click(c.px + 270, c.py + c.ph - 32, 0.6)
    time.sleep(1.3)
    click(c.rx + 300, c.ry + 160)
    time.sleep(0.4)
    c.say(2, ["Ctrl", "V"])
    press(0x11, 0x56)
    time.sleep(2.6)
    text, images = page()
    return images == 1 and c.data["items"][2] in text and c.data["items"][0] in text


def scene_select(c):
    click(c.px + 200, c.py + 31, 0.5)  # 팝업에 포커스
    time.sleep(0.3)
    c.say(1, ["Ctrl"])
    with hold(0x11):
        time.sleep(0.9)
        for top in (110, 350): click(*c.card(top), 0.5); time.sleep(0.45)
        time.sleep(0.5)
    time.sleep(0.4)
    press(0x1B)
    time.sleep(0.4)
    c.say(2, ["Shift"])
    with hold(0x10):
        time.sleep(0.9)
        click(*c.card(110), 0.5)
        time.sleep(0.9)
        click(*c.card(470, dy=30), 0.7)
        time.sleep(1)
    time.sleep(1.2)
    return True  # 고른 상태는 영상에서 눈으로 확인


def scene_edit(c):
    c.say(0)
    before = query("SELECT COUNT(*) FROM items WHERE kind = 'image'")[0][0]
    click(*c.card(110, 179, 215), 0.7)
    title = {"ko": "이미지 편집 · CoMem", "en": "Edit image · CoMem"}[c.lang]
    ed = wait(lambda: window(title), step=0.005)
    u32.SetWindowPos(ed, None, c.rx + 16, c.ry + 16, W - 32, 660, 0x4)
    time.sleep(1.6)
    r, o = wintypes.RECT(), wintypes.POINT()
    u32.GetClientRect(ed, ctypes.byref(r))
    u32.ClientToScreen(ed, ctypes.byref(o))
    cx = o.x + r.right / 2
    at = lambda x, y: (cx - 380 + x, o.y + 59 + 24 + (r.bottom - 59 - 120) / 2 - 220 + y)  # 이미지 안의 위치
    tool = lambda dx: click(cx + dx, o.y + r.bottom - 45, 0.5)
    c.say(1)
    tool(-267)
    time.sleep(0.2)
    drag(*at(470, 150), *at(610, 165))
    time.sleep(0.4)
    c.say(2)
    tool(-81)
    time.sleep(0.2)
    drag(*at(32, 393), *at(400, 432))
    time.sleep(0.6)
    c.say(3, ["Ctrl", "C"])
    press(0x11, 0x43)
    time.sleep(1.5)
    c.say(4, ["Esc"])
    press(0x1B)
    time.sleep(2.2)
    images = query("SELECT COUNT(*) FROM items WHERE kind = 'image'")[0][0]
    print("  편집기 닫힘:", not window(title), "이미지:", before, "→", images)
    return not window(title) and images == before + 1


def scene_ocr(c):
    c.say(0)
    move(*c.card(110, 215, 215), 0.7)
    time.sleep(0.5)
    c.say(1)
    click(*c.card(110, 215, 215), 0.1)
    text = wait(lambda: query("SELECT ocr FROM items WHERE ocr IS NOT NULL"), 25)[0][0]
    print("  인식:", repr(text))
    time.sleep(0.9)
    click(*c.card(110, 150, 208), 0.5)
    time.sleep(0.8)
    c.say(2)
    click(*c.card(110, 335, 296), 0.6)
    time.sleep(1.1)
    click(c.rx + 300, c.ry + 160)
    time.sleep(0.3)
    c.say(3, ["Ctrl", "V"])
    press(0x11, 0x56)
    time.sleep(2)
    return page()[0].split() == " ".join(CHART[c.lang][:2]).split()


def cursor_images(folder):
    k = 4  # 크게 그린 뒤 줄여 가장자리를 매끄럽게
    arrow = Image.new("RGBA", (36 * k, 44 * k))
    pts = [(3, 3), (3, 31), (10, 25), (15, 37), (21, 34), (16, 23), (25, 23)]
    d = ImageDraw.Draw(arrow)
    d.polygon([(x * k, y * k) for x, y in pts], fill="white")
    d.line([(x * k, y * k) for x, y in pts + pts[:2]], fill="#111111", width=2 * k, joint="curve")
    ring = Image.new("RGBA", (64 * k, 64 * k))
    ImageDraw.Draw(ring).ellipse([4 * k, 4 * k, 60 * k, 60 * k], fill=(0, 95, 184, 70), outline=(0, 95, 184, 220), width=3 * k)
    for img, name in ((arrow, "arrow.png"), (ring, "ring.png")):
        img.resize((img.width // k, img.height // k), Image.LANCZOS).save(folder / name)


def encode(raw, base, started, rx, ry, track, clicks):
    # MP4: 소개 영상 재료, WebP: README에서 자동 재생
    skip = 1
    tmp = Path(tempfile.mkdtemp(prefix="comem-demo-enc-"))
    cursor_images(tmp)
    lines, last = [], -1
    for at, x, y in track:
        t = max(0, at - started)
        frame = int(t * 30)
        if frame == last and (at, x, y) != track[-1]: continue
        last = frame
        x, y = x - rx, y - ry
        lines.append(f"{t:.3f} overlay@arrow x {x - 3}, overlay@arrow y {y - 3}, overlay@ring x {x - 32}, overlay@ring y {y - 32};")
    (tmp / "cmd.txt").write_text("\n".join(lines))
    on = "+".join(f"between(t,{c - started:.3f},{c - started + 0.28:.3f})" for c in clicks if c > started) or "0"
    graph = (f"[0]sendcmd=f=cmd.txt[v];[v][1]overlay@ring=x=-99:y=-99:enable='{on}'[r];[r][2]overlay@arrow=x=-99:y=-99,"
             f"trim=start={skip},setpts=PTS-STARTPTS")
    base = base.resolve()
    run = lambda *a: subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *a], check=True, cwd=tmp)
    run("-i", str(raw.resolve()), "-i", "ring.png", "-i", "arrow.png", "-filter_complex", graph,
        "-c:v", "libx264", "-crf", "16", "-preset", "slow", "-pix_fmt", "yuv420p", "-movflags", "+faststart", f"{base}.mp4")
    run("-i", f"{base}.mp4", "-vf", "fps=15,scale=960:-1:flags=lanczos", "-c:v", "libwebp_anim", "-q:v", "80", "-loop", "0", f"{base}.webp")
    raw.unlink()
    shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(0 if main(*sys.argv[1:]) else 1)
