const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** 알림 하나가 떠 있는 시간. 설정 '복사 알림 표시 시간'(toastSeconds)을 따른다. */
let showMs = 4000;

const $copied = document.getElementById("copied");
const $queue = document.getElementById("queue");
const $merged = document.getElementById("merged");
const $saved = document.getElementById("saved");
const $preview = document.getElementById("preview");
const $tags = document.getElementById("tags");
const $input = document.getElementById("tag-input");
const $count = document.getElementById("count");
const $progress = document.getElementById("progress");

/**
 * 떠 있는 알림들, 오래된 것부터. left: 사라지기까지 남은 시간(ms).
 * 같은 항목이 다시 오면(같은 내용을 또 복사, 캡처 도구가 두 번 올리는 경우 등) 새로 쌓지 않고 그 알림을 새로 고친다.
 */
let notes = [];
/** 마우스를 올렸거나 태그를 입력하는 동안은 시간이 가지 않는다 */
let hovering = false;
let queueActive = false;
/** 한 번에 붙여넣기·폴더에 저장 안내. left: 사라지기까지 남은 시간(ms) */
let merged = null;
/** 칩을 눌러 고치는 중인 태그 (입력칸은 늘 보이고, 평소에는 새 태그를 받는다) */
let editing = null;

function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

// 창이 실제로 포커스를 가진 동안만 입력 중으로 본다 (다른 창을 누르면 다시 시간이 간다)
const typing = () => document.hasFocus() && document.activeElement === $input;
/** 지금 태그를 다는 대상: 가장 최근 알림 */
const current = () => notes[notes.length - 1]?.item;

function hide() {
  notes = [];
  merged = null;
  invoke("hide_toast");
}

// ---------- 시간 ----------

// 화면이 그려질 때마다(초당 약 60번) 남은 시간을 줄여 막대가 부드럽게 줄어든다
let lastTick = performance.now();
function tick(now) {
  requestAnimationFrame(tick);
  // 창이 숨어 있던 동안은 프레임이 멈추므로, 다시 뜬 첫 프레임에 시간이 한꺼번에 빠지지 않게 한다
  const dt = Math.min(now - lastTick, 100);
  lastTick = now;
  if (merged && !queueActive) {
    if (!hovering) merged.left -= dt;
    $progress.style.transform = `scaleX(${Math.max(0, merged.left / showMs)})`;
    if (merged.left <= 0) hide();
    return;
  }
  if (queueActive || hovering || typing() || !notes.length) return;
  notes.forEach((n) => (n.left -= dt));
  const alive = notes.filter((n) => n.left > 0);
  if (alive.length === notes.length) return drawBars();
  // 시간이 다 된 알림은 빠지고 개수가 줄어든다
  notes = alive;
  if (!notes.length) hide();
  else render();
}
requestAnimationFrame(tick);

/** 아래 막대: 가장 최근 알림이 사라지기까지 남은 시간 */
function drawBars() {
  const last = notes[notes.length - 1];
  $progress.style.transform = `scaleX(${last ? Math.max(0, last.left / showMs) : 1})`;
}

// ---------- 그리기 ----------

function previewOf(item, target) {
  if (item.kind === "image") {
    const img = el("img");
    img.src = item.thumb;
    target.append(img);
  } else if (item.kind === "link" && item.link) {
    target.append(el("div", "link-title", item.link.title || item.link.domain), el("div", "link-url", item.link.url));
  } else {
    target.append(el("div", "text", item.preview));
  }
}

/** 가장 최근 알림을 보여주고, 떠 있는 알림이 2개 이상이면 개수를 붙인다 */
function render() {
  $count.textContent = t("{n}개", { n: notes.length });
  $count.hidden = notes.length < 2;
  $queue.hidden = true;
  $merged.hidden = true;
  $saved.hidden = true;
  $progress.hidden = false;
  $copied.hidden = false;
  if (!typing()) {
    $preview.replaceChildren();
    previewOf(current(), $preview);
    renderTags();
  }
  drawBars();
}

// ---------- 복사 알림 ----------

async function showCopied(next) {
  if (queueActive) return; // 순차 붙여넣기 중에는 진행 상태를 계속 보여준다
  try {
    const s = await invoke("get_settings");
    showMs = (s?.toastSeconds ?? 4) * 1000;
    document.documentElement.dataset.theme = s?.theme ?? "light";
  } catch {}
  merged = null;
  const same = notes.find((n) => n.item.id === next.id);
  notes = notes.filter((n) => n !== same);
  notes.push({ item: next, left: showMs });
  if (!typing()) {
    editing = null;
    $input.value = "";
  }
  render();
  try {
    const all = await invoke("all_tags");
    document.getElementById("tag-options").replaceChildren(...all.map((t) => Object.assign(el("option"), { value: t })));
  } catch {}
}

// 칩을 누르면 입력칸으로 가져와 고치고, 마우스를 올리면 오른쪽 위 X로 지운다.
function tagChip(tag) {
  const chip = el("span", "tag", `#${tag}`);
  chip.title = t("눌러서 수정");
  chip.onclick = () => {
    invoke("focus_toast");
    startEdit(tag);
  };
  const del = el("button", "tag-del");
  del.title = t("삭제");
  del.append(icon("x", 12));
  del.onclick = (e) => {
    e.stopPropagation();
    setTags(current().tags.filter((x) => x !== tag));
  };
  chip.append(del);
  return chip;
}

function renderTags() {
  $tags.replaceChildren(...current().tags.filter((t) => t !== editing).map(tagChip));
}

async function setTags(tags) {
  const note = notes[notes.length - 1];
  await invoke("set_tags", { id: note.item.id, tags });
  note.item = (await invoke("get_item", { id: note.item.id })) ?? note.item;
  renderTags();
}

function startEdit(t) {
  editing = t;
  renderTags();
  $input.value = t;
  $input.focus();
  $input.select();
}

/** 입력칸의 태그를 반영한다. 공백·쉼표로 여러 개를 한 번에 넣을 수 있다. */
async function commitInput() {
  const values = $input.value.split(/[\s,#]+/).filter(Boolean);
  const was = editing;
  editing = null;
  $input.value = "";
  const tags = current().tags;
  if (!was && !values.length) return renderTags();
  await setTags(was ? tags.flatMap((t) => (t === was ? values : [t])) : [...tags, ...values]);
}

// ---------- 순차 붙여넣기 ----------

// state: { index: 다음에 붙여넣을 순서(0부터), total, next: 다음 항목 미리보기 } / 끝나면 null
function showQueue(state) {
  if (!state) {
    queueActive = false;
    hide();
    return;
  }
  queueActive = true;
  notes = [];
  merged = null;
  $merged.hidden = true;
  $saved.hidden = true;
  $count.hidden = true;
  $progress.hidden = true;
  $copied.hidden = true;
  $queue.hidden = false;
  document.getElementById("queue-count").textContent = `${state.index + 1} / ${state.total}`;
  document
    .getElementById("queue-steps")
    .replaceChildren(...Array.from({ length: state.total }, (_, i) => el("span", i < state.index ? "done" : "")));
  document.getElementById("queue-next").textContent = state.next;
}

// ---------- 한 번에 붙여넣기 ----------

const countText = (texts, images) =>
  [texts && t("글 {n}", { n: texts }), images && t("이미지 {n}", { n: images })].filter(Boolean).join(" · ");

/** 복사 알림 대신 안내 한 줄(한 번에 붙여넣기 / 폴더에 저장)을 띄운다 */
async function showNotice($section) {
  try {
    const s = await invoke("get_settings");
    showMs = (s?.toastSeconds ?? 4) * 1000;
    document.documentElement.dataset.theme = s?.theme ?? "light";
  } catch {}
  notes = [];
  merged = { left: showMs };
  $count.hidden = true;
  $copied.hidden = true;
  $queue.hidden = true;
  $merged.hidden = $section !== $merged;
  $saved.hidden = $section !== $saved;
  $progress.hidden = false;
}

/** 합친 내용이 클립보드에 준비됐다고 알린다. { texts: 글 개수, images: 이미지 개수 } */
async function showMerged({ texts, images }) {
  if (queueActive) return;
  await showNotice($merged);
  document.getElementById("merged-count").textContent = countText(texts, images);
}

/**
 * 여러 개를 폴더에 저장했다고 알린다. { folder: 폴더 이름, texts, images, links }
 * "회의자료에 [T]텍스트 2개, [그림]이미지 3개 저장했습니다" (개수가 0인 종류는 뺀다, 아이콘은 팝업과 같은 것)
 */
async function showSaved({ folder, texts, images, links }) {
  if (queueActive) return;
  await showNotice($saved);
  const kinds = [
    ["type", t("텍스트 {n}개", { n: texts }), texts],
    ["image", t("이미지 {n}개", { n: images }), images],
    ["link", t("링크 {n}개", { n: links }), links],
  ].filter(([, , n]) => n > 0);
  // 아이콘과 이름은 한 덩어리로 (중간에서 줄이 바뀌지 않게)
  const parts = kinds.flatMap(([name, label], i) => {
    const item = el("span", "saved-item");
    const mark = el("span", "saved-kind");
    mark.append(icon(name, 15));
    item.append(mark, label);
    return [...(i ? [", "] : []), item];
  });
  // 언어마다 어순이 달라서 "{name}에 {items} 저장했습니다"의 자리에 끼워 넣는다
  const nodes = t("{name}에 {items} 저장했습니다")
    .split(/(\{name\}|\{items\})/)
    .flatMap((s) => (s === "{name}" ? [el("b", "saved-folder", folder)] : s === "{items}" ? parts : s ? [s] : []));
  document.getElementById("saved-line").replaceChildren(...nodes);
}

// ---------- 연결 ----------

document.getElementById("open").replaceWith(
  iconButton("external", t("CoMem 열기"), () => {
    invoke("open_main");
    hide();
  }),
);
document.getElementById("close").replaceWith(iconButton("x", t("닫기 (Esc)"), hide));
const $openFolder = document.getElementById("saved-open");
$openFolder.append(icon("external", 14), t("폴더 열기"));
$openFolder.onclick = () => {
  invoke("open_saved_folder");
  hide();
};
const $stop = document.getElementById("queue-stop");
$stop.append(icon("stop", 14), t("중지"));
$stop.onclick = () => {
  invoke("stop_queue");
  showQueue(null);
};

// 알림 창은 평소 포커스를 받지 않는다. 입력칸을 직접 누를 때만 키보드를 받는다.
$input.addEventListener("mousedown", () => invoke("focus_toast"));
$input.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    commitInput(); // 입력칸에 그대로 남아 다음 태그를 받는다
  } else if (e.key === "Escape") {
    e.preventDefault();
    if (editing || $input.value) {
      editing = null;
      $input.value = "";
      renderTags();
    } else hide();
  }
});
$input.addEventListener("blur", async () => {
  if (editing || $input.value.trim()) await commitInput();
  if (notes.length) render(); // 입력하는 동안 새로 온 알림을 보여준다
});

document.body.addEventListener("mouseenter", () => (hovering = true));
document.body.addEventListener("mouseleave", () => (hovering = false));

// 창은 필요할 때 만들어지므로, 받을 준비가 되면 그동안 쌓인 알림을 받아 온다
const handlers = { toast: showCopied, queue: showQueue, merged: showMerged, saved: showSaved };
Promise.all(Object.entries(handlers).map(([name, fn]) => listen(name, (e) => fn(e.payload)))).then(async () => {
  for (const { event, payload } of (await invoke("toast_ready")) ?? []) await handlers[event]?.(payload);
});

// 브라우저 미리보기: toast.html?demo=text|image|link|stack|queue|merged|saved|saved-photos (stack: 여러 개 연달아)
const demo = new URLSearchParams(location.search).get("demo");
if (demo && window.__COPYMEM_MOCK__) {
  const { items } = window.__COPYMEM_MOCK__;
  hovering = true; // 미리보기에서는 사라지지 않게
  if (demo === "merged") showMerged({ texts: 2, images: 1 });
  else if (demo === "saved") showSaved({ folder: "회의자료", texts: 2, images: 3, links: 1 });
  else if (demo === "saved-photos") showSaved({ folder: "여행 사진", texts: 0, images: 4, links: 0 });
  else if (demo === "queue") showQueue({ index: 1, total: 3, next: t("서울특별시 강남구 테헤란로 152, 12층") });
  else if (demo === "stack") items.slice(0, 3).forEach(showCopied);
  else showCopied(items.find((i) => i.kind === demo) ?? items[0]);
}
