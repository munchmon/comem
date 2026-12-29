const { invoke } = window.__TAURI__.core;

const base = document.getElementById("base");
const overlay = document.getElementById("overlay");
const wrap = document.getElementById("canvas-wrap");
const stage = document.getElementById("stage");
const bctx = base.getContext("2d", { willReadFrequently: true });
const octx = overlay.getContext("2d");

const itemId = Number(new URLSearchParams(location.search).get("id"));

const TOOLS = [
  { id: "pen", icon: "pencil", label: t("펜"), key: "p" },
  { id: "highlighter", icon: "highlighter", label: t("형광펜"), key: "h" },
  { id: "arrow", icon: "arrow", label: t("화살표"), key: "a" },
  { id: "rect", icon: "square", label: t("사각형"), key: "r" },
  { id: "ellipse", icon: "circle", label: t("원 (Shift: 정원)"), key: "o" },
  { id: "text", icon: "type", label: t("글자"), key: "t" },
  { id: "mosaic", icon: "mosaic", label: t("모자이크"), key: "m" },
  { id: "crop", icon: "crop", label: t("자르기"), key: "c" },
];
const COLORS = ["#e53935", "#fb8c00", "#fdd835", "#43a047", "#1e88e5", "#212121", "#ffffff"];
const SIZES = [3, 6, 12]; // 화면 기준 굵기(px)

let tool = "pen";
let color = COLORS[0];
let size = SIZES[1];
let undoStack = [];
let future = [];
let drag = null; // { x, y, points } 이미지 좌표
let cropRect = null;

// ---------- 캔버스 ----------

/** 화면 1px이 이미지 몇 px인지 */
const ratio = () => base.width / base.clientWidth;

function toImage(e) {
  const r = overlay.getBoundingClientRect();
  return { x: (e.clientX - r.left) * ratio(), y: (e.clientY - r.top) * ratio() };
}

// 창 크기에 맞춰 이미지를 보이는 크기로 맞춘다 (원본 해상도는 그대로)
function fit() {
  const maxW = stage.clientWidth - 48;
  const maxH = stage.clientHeight - 120;
  const scale = Math.min(1, maxW / base.width, maxH / base.height);
  const w = Math.round(base.width * scale);
  const h = Math.round(base.height * scale);
  base.style.width = overlay.style.width = `${w}px`;
  base.style.height = overlay.style.height = `${h}px`;
}

function resizeTo(w, h) {
  base.width = overlay.width = w;
  base.height = overlay.height = h;
  fit();
}

function snapshot() {
  return { w: base.width, h: base.height, data: bctx.getImageData(0, 0, base.width, base.height) };
}

function restore(s) {
  resizeTo(s.w, s.h);
  bctx.putImageData(s.data, 0, 0);
}

function commit() {
  undoStack.push(snapshot());
  if (undoStack.length > 40) undoStack.shift();
  future = [];
  updateHistoryButtons();
}

function undo() {
  if (undoStack.length < 2) return;
  future.push(undoStack.pop());
  restore(undoStack[undoStack.length - 1]);
  updateHistoryButtons();
}

function redo() {
  const s = future.pop();
  if (!s) return;
  undoStack.push(s);
  restore(s);
  updateHistoryButtons();
}

// ---------- 그리기 ----------

const lineWidth = () => size * ratio();

function strokeStyle(ctx) {
  ctx.strokeStyle = ctx.fillStyle = color;
  ctx.lineWidth = tool === "highlighter" ? lineWidth() * 3 : lineWidth();
  ctx.lineCap = ctx.lineJoin = "round";
}

function drawArrow(ctx, a, b) {
  const angle = Math.atan2(b.y - a.y, b.x - a.x);
  const head = Math.max(12, lineWidth() * 4);
  ctx.beginPath();
  ctx.moveTo(a.x, a.y);
  ctx.lineTo(b.x - Math.cos(angle) * head * 0.6, b.y - Math.sin(angle) * head * 0.6);
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(b.x, b.y);
  ctx.lineTo(b.x - head * Math.cos(angle - 0.45), b.y - head * Math.sin(angle - 0.45));
  ctx.lineTo(b.x - head * Math.cos(angle + 0.45), b.y - head * Math.sin(angle + 0.45));
  ctx.closePath();
  ctx.fill();
}

const rectOf = (a, b) => ({
  x: Math.min(a.x, b.x),
  y: Math.min(a.y, b.y),
  w: Math.abs(b.x - a.x),
  h: Math.abs(b.y - a.y),
});

// 끌어 만든 상자에 꼭 맞는 타원. Shift를 누르고 있으면 정원
function drawEllipse(ctx, a, b) {
  let w = b.x - a.x;
  let h = b.y - a.y;
  if (drag.shift) {
    const s = Math.max(Math.abs(w), Math.abs(h));
    w = Math.sign(w || 1) * s;
    h = Math.sign(h || 1) * s;
  }
  ctx.beginPath();
  ctx.ellipse(a.x + w / 2, a.y + h / 2, Math.abs(w) / 2, Math.abs(h) / 2, 0, 0, Math.PI * 2);
  ctx.stroke();
}

function preview(p) {
  octx.clearRect(0, 0, overlay.width, overlay.height);
  strokeStyle(octx);
  if (tool === "pen" || tool === "highlighter") {
    octx.beginPath();
    drag.points.forEach((q, i) => (i ? octx.lineTo(q.x, q.y) : octx.moveTo(q.x, q.y)));
    octx.stroke();
  } else if (tool === "arrow") {
    drawArrow(octx, drag, p);
  } else if (tool === "rect") {
    const r = rectOf(drag, p);
    octx.strokeRect(r.x, r.y, r.w, r.h);
  } else if (tool === "ellipse") {
    drawEllipse(octx, drag, p);
  } else if (tool === "mosaic" || tool === "crop") {
    const r = rectOf(drag, p);
    octx.fillStyle = "rgba(0,0,0,0.45)";
    octx.fillRect(0, 0, overlay.width, overlay.height);
    octx.clearRect(r.x, r.y, r.w, r.h);
    octx.setLineDash([8 * ratio(), 6 * ratio()]);
    octx.strokeStyle = "#ffffff";
    octx.lineWidth = 2 * ratio();
    octx.strokeRect(r.x, r.y, r.w, r.h);
    octx.setLineDash([]);
  }
}

function pixelate(r) {
  if (r.w < 2 || r.h < 2) return;
  const block = Math.max(6, 12 * ratio());
  const tmp = document.createElement("canvas");
  tmp.width = Math.max(1, Math.round(r.w / block));
  tmp.height = Math.max(1, Math.round(r.h / block));
  tmp.getContext("2d").drawImage(base, r.x, r.y, r.w, r.h, 0, 0, tmp.width, tmp.height);
  bctx.imageSmoothingEnabled = false;
  bctx.drawImage(tmp, 0, 0, tmp.width, tmp.height, r.x, r.y, r.w, r.h);
  bctx.imageSmoothingEnabled = true;
}

function finish(p) {
  if (tool === "pen" || tool === "highlighter") {
    bctx.save();
    bctx.globalAlpha = tool === "highlighter" ? 0.4 : 1;
    bctx.drawImage(overlay, 0, 0);
    bctx.restore();
  } else if (tool === "arrow") {
    strokeStyle(bctx);
    drawArrow(bctx, drag, p);
  } else if (tool === "rect") {
    strokeStyle(bctx);
    const r = rectOf(drag, p);
    bctx.strokeRect(r.x, r.y, r.w, r.h);
  } else if (tool === "ellipse") {
    strokeStyle(bctx);
    drawEllipse(bctx, drag, p);
  } else if (tool === "mosaic") {
    pixelate(rectOf(drag, p));
  } else if (tool === "crop") {
    cropRect = rectOf(drag, p);
    if (cropRect.w > 4 && cropRect.h > 4) document.getElementById("crop-bar").hidden = false;
    return; // 확인 전까지 미리보기 유지
  }
  octx.clearRect(0, 0, overlay.width, overlay.height);
  commit();
}

function applyCrop() {
  if (!cropRect) return;
  const r = cropRect;
  const data = bctx.getImageData(Math.round(r.x), Math.round(r.y), Math.round(r.w), Math.round(r.h));
  resizeTo(data.width, data.height);
  bctx.putImageData(data, 0, 0);
  cancelCrop();
  commit();
}

function cancelCrop() {
  cropRect = null;
  document.getElementById("crop-bar").hidden = true;
  octx.clearRect(0, 0, overlay.width, overlay.height);
}

// 글자 도구: 클릭한 자리에 입력칸을 띄우고 Enter로 확정
function placeText(e) {
  const at = toImage(e);
  const r = wrap.getBoundingClientRect();
  const input = document.createElement("input");
  input.className = "text-entry";
  const screenPx = size * 4 + 8;
  input.style.cssText = `left:${e.clientX - r.left}px; top:${e.clientY - r.top - screenPx * 0.6}px; font-size:${screenPx}px; color:${color}`;
  wrap.append(input);
  input.focus();
  let finished = false;
  const done = (keep) => {
    if (finished) return; // remove()가 blur를 다시 부르므로 한 번만 처리
    finished = true;
    const text = input.value.trim();
    input.remove();
    if (!keep || !text) return;
    bctx.fillStyle = color;
    bctx.font = `700 ${screenPx * ratio()}px system-ui, "Malgun Gothic", "Apple SD Gothic Neo", sans-serif`;
    bctx.textBaseline = "middle";
    bctx.fillText(text, at.x, at.y);
    commit();
  };
  input.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") done(true);
    if (ev.key === "Escape") done(false);
  };
  input.onblur = () => done(true);
}

overlay.addEventListener("pointerdown", (e) => {
  if (tool === "text") {
    e.preventDefault(); // 기본 동작이 입력칸 포커스를 빼앗지 않게
    placeText(e);
    return;
  }
  if (tool === "crop") cancelCrop();
  overlay.setPointerCapture(e.pointerId);
  const p = toImage(e);
  drag = { ...p, points: [p] };
});
overlay.addEventListener("pointermove", (e) => {
  if (!drag) return;
  const p = toImage(e);
  drag.points.push(p);
  drag.shift = e.shiftKey;
  preview(p);
});
overlay.addEventListener("pointerup", (e) => {
  if (!drag) return;
  drag.shift = e.shiftKey;
  finish(toImage(e));
  drag = null;
});

// ---------- 도구 막대 ----------

function renderToolbar() {
  document.getElementById("tools").replaceChildren(
    ...TOOLS.map((t) =>
      iconButton(t.icon, `${t.label} (${t.key.toUpperCase()})`, () => setTool(t.id), tool === t.id ? "on" : ""),
    ),
  );
  document.getElementById("colors").replaceChildren(
    ...COLORS.map((c) => {
      const b = document.createElement("button");
      b.className = `swatch${c === color ? " on" : ""}`;
      b.style.background = c;
      b.title = c;
      b.onclick = () => {
        color = c;
        renderToolbar();
      };
      return b;
    }),
  );
  document.getElementById("sizes").replaceChildren(
    ...SIZES.map((s, i) => {
      const b = document.createElement("button");
      b.className = `size${s === size ? " on" : ""}`;
      b.title = [t("가늘게"), t("보통"), t("굵게")][i];
      const dot = document.createElement("i");
      dot.style.width = dot.style.height = `${4 + i * 4}px`;
      b.append(dot);
      b.onclick = () => {
        size = s;
        renderToolbar();
      };
      return b;
    }),
  );
}

function setTool(id) {
  if (tool === "crop" && id !== "crop") cancelCrop();
  tool = id;
  overlay.style.cursor = id === "text" ? "text" : "crosshair";
  renderToolbar();
}

function updateHistoryButtons() {
  document.querySelector('[data-btn="undo"]').disabled = undoStack.length < 2;
  document.querySelector('[data-btn="redo"]').disabled = future.length === 0;
}

// ---------- 글자 인식 / 저장 ----------

async function runOcr() {
  const panel = document.getElementById("ocr-panel");
  const text = document.getElementById("ocr-text");
  panel.hidden = false;
  text.value = t("글자를 인식하는 중…");
  fit();
  try {
    text.value = (await invoke("ocr_item", { id: itemId })) || t("인식된 글자가 없습니다.");
  } catch (e) {
    text.value = t("글자를 인식하지 못했습니다: {e}", { e });
  }
}

async function done() {
  await invoke("save_edited_image", { id: itemId, dataUrl: base.toDataURL("image/png") });
  window.close();
}

function notice(text, error = false) {
  const n = document.getElementById("notice");
  clearTimeout(n.timer);
  n.textContent = text;
  n.classList.toggle("error", error);
  n.hidden = false;
  n.timer = setTimeout(() => (n.hidden = true), error ? 4000 : 1500);
}

// Ctrl+C: 지금 그린 결과를 클립보드에 올린다 (창은 그대로)
async function copyImage() {
  try {
    await invoke("save_edited_image", { id: itemId, dataUrl: base.toDataURL("image/png"), keepOpen: true });
    notice(t("복사되었습니다"));
  } catch (e) {
    notice(t("복사하지 못했습니다: {e}", { e }), true);
  }
}

function closeOcr() {
  document.getElementById("ocr-panel").hidden = true;
  fit();
}

// Esc: 자르기 → 글자 인식 패널 → 편집기 순서로 하나씩 닫는다
function escape() {
  if (drag) return;
  if (cropRect) cancelCrop();
  else if (!document.getElementById("ocr-panel").hidden) closeOcr();
  else invoke("close_editor");
}

// 지금 편집한 그림을 파일로 저장 (창은 그대로). 저장되면 잠깐 체크 표시
async function saveFile() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, "0");
  const name = `CoMem_${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}.png`;
  const path = await invoke("save_png", { dataUrl: base.toDataURL("image/png"), name });
  if (path == null) return;
  const b = document.getElementById("save-btn");
  b.firstChild.replaceWith(icon("check", 18));
  setTimeout(() => b.firstChild.replaceWith(icon("download", 18)), 1500);
}

function setupButtons() {
  // data-btn 속성을 유지해서 활성/비활성 갱신에 쓴다
  for (const [name, iconName, title, fn] of [
    ["undo", "undo", t("실행 취소 (Ctrl+Z)"), undo],
    ["redo", "redo", t("다시 실행 (Ctrl+Shift+Z)"), redo],
    ["ocr-close", "x", t("닫기"), closeOcr],
  ]) {
    const b = iconButton(iconName, title, fn);
    b.dataset.btn = name;
    document.querySelector(`[data-btn="${name}"]`).replaceWith(b);
  }

  const ocr = document.getElementById("ocr-btn");
  ocr.append(icon("scanText", 18), t("글자 인식"));
  ocr.onclick = runOcr;
  const file = document.getElementById("save-btn");
  file.append(icon("download", 18), t("저장"));
  file.title = t("파일로 저장 (Ctrl+Shift+S)");
  file.onclick = saveFile;
  const save = document.getElementById("done-btn");
  save.append(icon("check", 18), t("복사하고 닫기"));
  save.title = t("Ctrl+C: 복사만 · Esc: 닫기");
  save.onclick = done;
  const copy = document.getElementById("ocr-copy");
  copy.append(icon("copy", 18), t("글자 복사"));
  copy.onclick = () => navigator.clipboard.writeText(document.getElementById("ocr-text").value);
  document.getElementById("crop-apply").onclick = applyCrop;
  document.getElementById("crop-cancel").onclick = cancelCrop;
}

document.addEventListener("keydown", (e) => {
  const ctrl = e.ctrlKey || e.metaKey;
  const k = e.key.toLowerCase();
  if (e.key === "Escape" && !e.isComposing) {
    e.preventDefault();
    if (!e.repeat) escape();
    return;
  }
  if (e.target.tagName === "TEXTAREA") return;
  if (ctrl && k === "z") {
    e.preventDefault();
    e.shiftKey ? redo() : undo();
  } else if (ctrl && k === "y") {
    e.preventDefault();
    redo();
  } else if (ctrl && !e.shiftKey && !e.altKey && e.code === "KeyC") {
    e.preventDefault();
    if (!e.repeat) copyImage();
  } else if (ctrl && k === "s") {
    e.preventDefault();
    e.shiftKey ? saveFile() : done();
  } else if (e.key === "Enter" && cropRect) {
    applyCrop();
  } else if (!ctrl) {
    const t = TOOLS.find((t) => t.key === k);
    if (t) setTool(t.id);
  }
});

// ---------- 시작 ----------

async function load() {
  invoke("get_settings").then((s) => (document.documentElement.dataset.theme = s?.theme ?? "light"));
  const src = await invoke("get_image", { id: itemId });
  const img = new Image();
  img.onload = () => {
    resizeTo(img.naturalWidth, img.naturalHeight);
    bctx.drawImage(img, 0, 0);
    commit();
  };
  img.src = src;
}

setupButtons();
renderToolbar();
updateHistoryButtons();
window.addEventListener("resize", fit);
load();
