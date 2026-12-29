const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $search = document.getElementById("search");
const $chips = document.getElementById("chips");
const $list = document.getElementById("list");
const $empty = document.getElementById("empty");
const $selbar = document.getElementById("selbar");
const $home = document.getElementById("home");
const $settings = document.getElementById("settings");

let items = [];
let cursor = 0; // 키보드로 가리키는 카드
let picked = []; // 여러 개 선택한 항목 id (선택한 순서)
let filter = "all";
let hasMore = true;
let loading = false;
let ocrBusy = new Set();
/** 인식한 글자를 펼쳐 보고 있는 카드 */
let ocrOpen = new Set();

// ---------- 공통 ----------

function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

async function call(cmd, args) {
  try {
    return await invoke(cmd, args);
  } catch (e) {
    console.error(cmd, e);
    return null;
  }
}

const WEEKDAYS = ["일", "월", "화", "수", "목", "금", "토"];
const pad = (n) => String(n).padStart(2, "0");

function startOfDay(ms) {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

// 카드 맨 위 날짜·시각: 오늘 14:05:12 / 어제 09:30:00 / 9월 17일 (목) 00:24:18
function when(ms) {
  const d = new Date(ms);
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  const days = Math.round((startOfDay(Date.now()) - startOfDay(ms)) / 86400000);
  if (days === 0) return `${t("오늘")} ${time}`;
  if (days === 1) return `${t("어제")} ${time}`;
  if (LANG !== "ko") {
    // 영어 Sep 17 (Thu), 일본어 9月17日(木)
    const sameYear = d.getFullYear() === new Date().getFullYear();
    const date = d.toLocaleDateString(LANG, { year: sameYear ? undefined : "numeric", month: LANG === "ja" ? "numeric" : "short", day: "numeric", weekday: "short" });
    return `${date} ${time}`;
  }
  const year = d.getFullYear() === new Date().getFullYear() ? "" : `${d.getFullYear()}년 `;
  return `${year}${d.getMonth() + 1}월 ${d.getDate()}일 (${WEEKDAYS[d.getDay()]}) ${time}`;
}

// 저장 파일 기본 이름: CoMem_20261030_102512.png (카드에 보이는 시각)
/** 저장 파일 기본 이름 (확장자 없음): CoMem_20260917_074616 */
function baseName(ms) {
  const d = new Date(ms);
  const date = `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}`;
  return `CoMem_${date}_${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
}
const fileName = (ms) => `${baseName(ms)}.png`;

function appIcon(source) {
  if (source.icon) {
    const img = el("img", "app-icon");
    img.src = source.icon;
    img.alt = "";
    return img;
  }
  const i = el("span", "app-icon", source.name.slice(0, 1));
  i.style.background = source.color;
  if (source.fg) i.style.color = source.fg;
  return i;
}

// ---------- 데이터 ----------

async function fetchPage(offset) {
  return (await call("list_items", { query: $search.value, filter, offset })) ?? [];
}

async function refresh() {
  items = await fetchPage(0);
  hasMore = items.length > 0;
  cursor = Math.min(cursor, Math.max(items.length - 1, 0));
  render();
  loadAllTags(); // 태그 칩 줄도 새로 (태그가 생기거나 없어졌을 수 있다)
}

async function loadMore() {
  if (!hasMore || loading) return;
  loading = true;
  const page = await fetchPage(items.length);
  loading = false;
  hasMore = page.length > 0;
  if (!hasMore) return;
  items = items.concat(page);
  render();
}

/** 지금까지 쓴 태그 (많이 쓴 순). 필터 줄의 태그 칩과 태그 입력 자동완성에 쓴다 */
let allTags = [];
async function loadAllTags() {
  allTags = (await call("all_tags")) ?? [];
  document
    .getElementById("tag-options")
    .replaceChildren(...allTags.map((t) => Object.assign(el("option"), { value: t })));
  renderChips();
}

// ---------- 동작 ----------

const byId = (id) => items.find((i) => i.id === id);

// 카드 클릭: 설정 clickAction이 "paste"(기본)면 마지막으로 쓰던 창에 붙여넣고, "copy"면 복사만.
// 붙여넣기여도 돌아갈 창이 확실하지 않으면 복사만 한다. Ctrl+C·복사 버튼은 늘 복사만.
async function useItem(item, paste = settings.clickAction !== "copy") {
  if (!item) return;
  const pasted = await call("use_item", { id: item.id, paste });
  flashCard(item.id, pasted ? t("붙여넣었습니다") : t("복사되었습니다"));
}

// 카드 가운데에 잠깐 알림을 띄운다
let flash = null; // { id, text }
let flashTimer = null;
function flashCard(id, text) {
  flash = { id, text };
  render();
  clearTimeout(flashTimer);
  flashTimer = setTimeout(() => {
    flash = null;
    render();
  }, 1200);
}

async function togglePin(item) {
  await call("toggle_pin", { id: item.id });
  await refresh();
  // 고정하면 순서가 바뀌므로 커서가 같은 항목을 따라가게 한다
  const i = items.findIndex((x) => x.id === item.id);
  if (i >= 0) {
    cursor = i;
    markCursor();
  }
}

async function deleteItem(item) {
  picked = picked.filter((id) => id !== item.id);
  await call("delete_item", { id: item.id });
  refresh();
}

// copymem이 올린 것으로 처리되어 기록에 새 항목이 생기지 않는다
async function copyText(text) {
  await call("copy_text", { text });
}

async function runOcr(item) {
  if (item.ocr) {
    copyText(item.ocr); // 이미 인식했으면 글자를 바로 복사
    return;
  }
  ocrBusy.add(item.id);
  render();
  const text = await call("ocr_item", { id: item.id });
  ocrBusy.delete(item.id);
  if (text != null) item.ocr = text;
  render();
}

let pickAnchor = null; // Shift+클릭 범위의 시작 (마지막으로 고르거나 푼 카드)

function togglePick(item) {
  picked = picked.includes(item.id) ? picked.filter((id) => id !== item.id) : [...picked, item.id];
  pickAnchor = item.id;
  render();
}

// Shift+클릭: 시작 카드부터 누른 카드까지 화면 순서대로 모두 고른다 (이미 고른 것은 그대로)
function pickRange(item) {
  const from = items.findIndex((x) => x.id === pickAnchor);
  const to = items.findIndex((x) => x.id === item.id);
  if (from < 0) return togglePick(item);
  const step = from <= to ? 1 : -1;
  for (let i = from; i !== to + step; i += step) {
    if (!picked.includes(items[i].id)) picked = [...picked, items[i].id];
  }
  pickAnchor = item.id;
  render();
}

// 선택한 카드를 한꺼번에 지운다 (따로 묻지 않는다)
async function deletePicked() {
  const ids = picked;
  picked = [];
  for (const id of ids) await call("delete_item", { id });
  refresh();
}

function clearPicks() {
  picked = [];
  pickAnchor = null;
  render();
}

// 익명 의견: 글만 보낸다. 보내면 칸을 비우고 버튼에 잠깐 고맙다는 말
function setupFeedback() {
  const $text = document.getElementById("feedback-text");
  const $send = document.getElementById("feedback-send");
  const idle = () => {
    $send.textContent = t("보내기");
    $send.disabled = !$text.value.trim();
  };
  $text.oninput = idle;
  $text.onkeydown = (e) => e.stopPropagation(); // 팝업 단축키(Space·Ctrl+D 등)가 먹지 않게
  $send.onclick = async () => {
    $send.disabled = true;
    $send.textContent = t("보내는 중…");
    try {
      await invoke("send_feedback", { text: $text.value.trim() });
      $text.value = "";
      $send.textContent = t("보냈습니다. 고마워요!");
    } catch {
      $send.textContent = t("보내지 못했습니다. 다시 시도");
      $send.disabled = false;
      return;
    }
    setTimeout(idle, 3000);
  };
}

// 선택한 항목을 고른 폴더에 하나씩 저장 (글 → txt, 이미지 → png).
// 저장되면 선택을 모두 풀고, 결과와 '폴더 열기'는 토스트로 알린다 (취소하면 선택 유지)
async function savePicked() {
  if (!picked.length) return;
  const files = picked.map((id) => ({ id, name: baseName(items.find((i) => i.id === id)?.used_at ?? Date.now()) }));
  const saved = await call("save_items", { files });
  if (saved == null) return;
  clearPicks();
}

async function mergePaste() {
  if (!picked.length) return;
  const separator = document.getElementById("separator").value;
  await call("merge_paste", { ids: picked, separator });
  picked = [];
  render();
}

async function startQueue() {
  if (!picked.length) return;
  await call("start_queue", { ids: picked });
  picked = [];
  render();
}

// ---------- 그리기 ----------

// 칩은 하나만 켜진다: 태그 칩을 고르면 전체·고정·이미지·링크가 꺼지고, 그 칩들을 고르면 태그가 풀린다.
function renderChips() {
  const query = $search.value.trim();
  const tagOn = allTags.find((t) => query === `#${t}`);
  const chip = (value, label, iconNode) => {
    const on = !tagOn && filter === value;
    const b = el("button", `chip${iconNode ? "" : " plain"}${on ? " active" : ""}`);
    if (iconNode) b.append(iconNode);
    b.append(label);
    b.onclick = () => {
      if (tagOn) $search.value = "";
      setFilter(value);
    };
    return b;
  };
  // 태그 칩: 누르면 그 태그가 붙은 카드만 (검색창에 #태그), 다시 누르면 해제.
  // 마우스를 올리면 오른쪽 위 X로 그 태그를 모든 카드에서 지운다.
  const tagChip = (tag) => {
    const on = tag === tagOn;
    const b = el("button", `chip plain${on ? " active" : ""}`, `#${tag}`);
    b.onclick = () => {
      $search.value = on ? "" : `#${tag}`;
      filter = "all";
      cursor = 0;
      refresh();
    };
    const del = el("span", "tag-del");
    del.title = t("태그 삭제");
    del.append(icon("x", 12));
    del.onclick = async (e) => {
      e.stopPropagation();
      if (on) $search.value = "";
      await call("delete_tag", { tag });
      refresh();
    };
    b.append(del);
    return b;
  };
  $chips.replaceChildren(
    chip("all", t("전체")),
    chip("pinned", t("고정"), icon("pin", 16)),
    chip("image", t("이미지"), icon("image", 16)),
    chip("link", t("링크"), icon("link", 16)),
    ...allTags.map(tagChip),
  );
}

// 칩 줄은 마우스로 좌우로 끌어서 넘기고, 휠도 가로로 넘긴다. 끌었으면 칩 클릭은 무시한다.
let chipDrag = null;
// Ctrl·Shift를 누른 채(여러 개 고르는 중) 휠을 굴려도 목록이 위아래로 움직이게.
// 그냥 두면 Ctrl+휠은 화면 확대, Shift+휠은 가로 스크롤로 먹혀서 목록이 안 움직인다.
function setupListWheel() {
  $list.addEventListener(
    "wheel",
    (e) => {
      if (!e.ctrlKey && !e.shiftKey) return;
      e.preventDefault();
      $list.scrollTop += e.deltaY || e.deltaX;
    },
    { passive: false },
  );
}

// Shift·Ctrl을 누르고 있는 동안 여러 개 고르는 방법을 알려 준다.
// 대문자 입력이나 Ctrl+C처럼 다른 키와 함께 누르면 뜨지 않게 잠깐 기다렸다가 보인다.
let hintMod = null; // "Shift" | "Control"
let hintTimer;
function renderPickHint() {
  const $hint = document.getElementById("pick-hint");
  $hint.firstElementChild.textContent =
    hintMod === "Control" ? t("클릭해서 하나씩 더 선택") : picked.length ? t("클릭한 곳까지 한꺼번에 선택") : t("클릭해서 여러 개 선택");
}
function hidePickHint() {
  clearTimeout(hintTimer);
  hintMod = null;
  document.getElementById("pick-hint").hidden = true;
}
function setupPickHint() {
  document.addEventListener("keydown", (e) => {
    if (e.repeat && e.key === hintMod) return;
    hidePickHint();
    if (!["Shift", "Control"].includes(e.key) || e.repeat || !$settings.hidden || !items.length) return;
    hintMod = e.key;
    hintTimer = setTimeout(() => {
      renderPickHint();
      document.getElementById("pick-hint").hidden = false;
    }, 250);
  });
  document.addEventListener("keyup", hidePickHint, true);
  window.addEventListener("blur", hidePickHint);
}

function setupChipScroll() {
  $chips.addEventListener("pointerdown", (e) => {
    chipDrag = { x: e.clientX, left: $chips.scrollLeft, moved: false };
  });
  window.addEventListener("pointermove", (e) => {
    if (!chipDrag) return;
    const dx = e.clientX - chipDrag.x;
    if (Math.abs(dx) > 4) chipDrag.moved = true;
    if (chipDrag.moved) $chips.scrollLeft = chipDrag.left - dx;
  });
  window.addEventListener("pointerup", () => setTimeout(() => (chipDrag = null)));
  $chips.addEventListener(
    "click",
    (e) => {
      if (chipDrag?.moved) e.stopPropagation();
    },
    true,
  );
  $chips.addEventListener(
    "wheel",
    (e) => {
      if (!e.deltaY) return;
      $chips.scrollLeft += e.deltaY;
      e.preventDefault();
    },
    { passive: false },
  );
}

// 사진 밑 인식 결과 한 줄. 누르면 전체 글자를 펼쳐서 확인하고, 글자만 복사할 수 있다.
// 펼친 부분을 눌러도 카드 붙여넣기가 되지 않게 클릭을 막는다.
function renderOcr(item) {
  const open = ocrOpen.has(item.id);
  const line = el("button", `ocr-line${open ? " open" : ""}`);
  line.title = open ? t("접기") : t("인식한 글자 보기");
  const chev = Object.assign(icon("chevronDown", 16), { className: "icon chev" });
  line.append(icon("scanText", 16), el("span", "", open ? t("인식한 글자") : item.ocr.replace(/\s+/g, " ")), chev);
  line.onclick = (e) => {
    e.stopPropagation();
    open ? ocrOpen.delete(item.id) : ocrOpen.add(item.id);
    render();
  };
  if (!open) return [line];

  const panel = el("div", "ocr-full");
  panel.onclick = (e) => e.stopPropagation();
  const copy = el("button", "tonal small");
  copy.append(icon("copy", 14), t("글자 복사"));
  copy.onclick = async () => {
    flashCard(item.id, t("복사되었습니다"));
    await copyText(item.ocr);
  };
  panel.append(el("div", "ocr-text", item.ocr), copy);
  return [line, panel];
}

function renderContent(item) {
  const box = el("div", "card-content");
  if (item.kind === "image") {
    const img = el("img");
    img.src = item.thumb;
    img.alt = "";
    box.append(img);
    if (item.ocr) box.append(...renderOcr(item));
  } else if (item.kind === "link" && item.link) {
    const link = el("div", "link");
    link.append(
      el("span", "favicon", item.link.domain.replace(/^www\./, "").slice(0, 1).toUpperCase()),
    );
    const text = el("div", "link-text");
    text.append(el("div", "link-title", item.link.title || item.link.domain), el("div", "link-url", item.link.url));
    link.append(text);
    box.append(link);
  } else {
    box.append(el("div", "text", item.preview));
  }
  return box;
}

function renderCard(item, i) {
  const li = el("li", "card");
  if (i === cursor) li.classList.add("cursor");
  const order = picked.indexOf(item.id);
  if (order >= 0) li.classList.add("picked");

  // 맨 위: 날짜·시각 | 출처 앱
  const top = el("div", "card-top");
  top.append(el("span", "when", when(item.used_at)));
  // 날짜 옆 핀도 눌러서 고정을 풀 수 있다 (그냥 아이콘이면 카드 클릭으로 붙여넣기가 되어 버림)
  if (item.pinned) top.append(iconButton("pin", t("고정 해제"), () => togglePin(item), "pin-mark"));
  if (item.source && settings.sourceApp !== false) {
    const src = el("span", "source");
    src.append(appIcon(item.source), item.source.name);
    top.append(src);
  }
  li.append(top, renderContent(item));

  // 태그
  if (item.tags.length) {
    const tags = el("div", "card-tags");
    tags.append(...item.tags.map((t) => tagChip(item, t, i)));
    li.append(tags);
  }

  // 아이콘 줄
  const actions = el("div", "card-actions");
  // 선택하면 동그라미 안에 선택한 순서 번호가 들어간다
  const pick = iconButton("plusCircle", order >= 0 ? t("선택 해제 (Space)") : t("여러 개 선택 (Space)"), () => togglePick(item), "pick");
  if (order >= 0) {
    pick.classList.add("on");
    pick.replaceChildren(el("span", "pick-badge", String(order + 1)));
  }
  actions.append(pick);

  if (item.kind === "image") {
    actions.append(
      iconButton("pencil", t("편집"), () =>
        invoke("open_editor", { id: item.id }).catch((e) => flashCard(item.id, t("편집기를 열지 못했습니다: {e}", { e }))),
      ),
    );
    const busy = ocrBusy.has(item.id);
    const ocr = iconButton(
      busy ? "redo" : "scanText",
      item.ocr ? t("인식한 글자 복사") : t("글자 인식 (OCR)"),
      () => runOcr(item),
    );
    if (busy) {
      ocr.disabled = true;
      ocr.querySelector(".icon").classList.add("spin");
    }
    actions.append(ocr);
    // 이름·위치를 골라 원본 저장 (취소하면 null), 저장되면 잠깐 체크 표시
    const save = iconButton("download", t("이미지 저장"), async () => {
      if ((await call("save_image", { id: item.id, name: fileName(item.used_at) })) == null) return;
      save.replaceChildren(icon("check"));
      setTimeout(() => save.replaceChildren(icon("download")), 1500);
    });
    actions.append(save);
  }
  if (item.kind === "link" && item.link) {
    actions.append(iconButton("external", t("브라우저에서 열기"), () => call("open_url", { url: item.link.url })));
  }
  actions.append(
    iconButton("tag", t("태그 (Ctrl+T)"), () => editTags(i)),
    iconButton("pin", item.pinned ? t("고정 해제") : t("고정@action"), () => togglePin(item), item.pinned ? "on" : ""),
    iconButton("copy", t("복사만 (Ctrl+C)"), () => useItem(item, false)),
    iconButton("trash", t("삭제 (Ctrl+D)"), () => deleteItem(item), "danger"),
  );
  li.append(actions);
  if (item.id === flash?.id) {
    const note = el("div", "card-flash");
    note.append(icon("check", 18), flash.text);
    li.append(note);
  }

  // 여러 개 선택 중이거나 Ctrl을 누르고 클릭하면 고르기, Shift+클릭은 범위 고르기
  li.onclick = (e) => {
    if (e.shiftKey) picked.length ? pickRange(item) : togglePick(item);
    else if (e.ctrlKey || e.metaKey || picked.length) togglePick(item);
    else useItem(item);
  };
  li.onmousedown = (e) => e.shiftKey && e.preventDefault(); // Shift+클릭이 글자를 드래그 선택하지 않게
  li.onmousemove = () => {
    if (cursor !== i) {
      cursor = i;
      markCursor(false);
    }
  };
  return li;
}

function render() {
  const scroll = $list.scrollTop;
  $list.replaceChildren(...items.map(renderCard));
  $list.scrollTop = scroll;

  $empty.hidden = items.length > 0;
  $empty.textContent = $search.value || filter !== "all" ? t("찾는 항목이 없습니다.") : t("아직 기록이 없습니다. 무언가를 복사해 보세요.");

  $selbar.hidden = picked.length === 0;
  renderPickHint();
  if (picked.length) {
    document.getElementById("sel-count").textContent = t("{n}개 선택", { n: picked.length });
  }
}

function markCursor(scroll = true) {
  const cards = $list.children;
  [...cards].forEach((c, i) => c.classList.toggle("cursor", i === cursor));
  if (scroll) cards[cursor]?.scrollIntoView({ block: "nearest" });
  if (cursor >= items.length - 10) loadMore();
}

function setFilter(next) {
  filter = next;
  cursor = 0;
  renderChips();
  $chips.querySelector(".active")?.scrollIntoView({ inline: "nearest", block: "nearest" });
  refresh();
}

// 칩을 누르면 그 자리에서 고치고, 마우스를 올리면 오른쪽 위 X로 지운다.
function tagChip(item, tag, i) {
  const chip = el("span", "tag", `#${tag}`);
  chip.title = t("눌러서 수정");
  chip.onclick = (e) => {
    e.stopPropagation();
    editTags(i, tag);
  };
  const del = el("button", "tag-del");
  del.title = t("삭제");
  del.append(icon("x", 12));
  del.onclick = async (e) => {
    e.stopPropagation();
    await call("set_tags", { id: item.id, tags: item.tags.filter((x) => x !== tag) });
    refresh();
  };
  chip.append(del);
  return chip;
}

// 태그 하나를 입력칸으로 바꾼다. tag가 ""이면 새 태그를 맨 뒤에 추가하고, Enter 뒤에도 다음 태그를 계속 받는다.
function editTags(i, tag = "") {
  const card = $list.children[i];
  const item = items[i];
  if (!card || !item) return;
  loadAllTags();
  const input = el("input", "tag-input");
  input.setAttribute("list", "tag-options");
  input.placeholder = t("태그 입력 후 Enter");
  input.value = tag;
  const row = el("div", "card-tags");
  row.append(...item.tags.map((t) => (t === tag ? input : tagChip(item, t, i))));
  if (!tag) row.append(input);
  const old = card.querySelector(".card-tags");
  old ? old.replaceWith(row) : card.querySelector(".card-actions").before(row);

  let done = false; // 다시 그리면서 생기는 blur로 두 번 저장하지 않게
  const commit = async (keepOpen) => {
    if (done) return;
    done = true;
    const values = input.value.split(/[\s,#]+/).filter(Boolean);
    const tags = tag ? item.tags.flatMap((t) => (t === tag ? values : [t])) : [...item.tags, ...values];
    await call("set_tags", { id: item.id, tags });
    await refresh();
    if (keepOpen && !tag && values.length) editTags(i);
    else if (keepOpen) $search.focus();
  };
  input.onclick = (e) => e.stopPropagation();
  input.onblur = () => commit(false);
  input.onkeydown = (e) => {
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      commit(true);
    } else if (e.key === "Escape") {
      e.preventDefault();
      done = true;
      $search.focus();
      render();
    }
  };
  input.focus();
  input.select();
}

// ---------- 설정 화면 ----------

let settings = {};

async function openSettings() {
  settings = (await call("get_settings")) ?? {};
  renderSettings();
  $home.hidden = true;
  $settings.hidden = false;
}

function closeSettings() {
  $settings.hidden = true;
  $home.hidden = false;
  render(); // 출처 앱 표시를 바꿨을 수 있다
  $search.focus();
}

/** 저장에 성공하면 true. 단축키 충돌 등으로 반영하지 못하면 실제 값으로 되돌리고 false */
async function saveSetting(patch) {
  settings = { ...settings, ...patch };
  renderSettings();
  try {
    await invoke("set_settings", { settings: patch });
    return true;
  } catch (e) {
    console.error("set_settings", e);
    settings = (await call("get_settings")) ?? settings;
    renderSettings();
    return false;
  }
}

// 항상 위에 고정: 켜 두면 팝업이 닫히지 않고, 항목을 누를 때마다 마지막으로 클릭한 창에 붙여넣는다
function renderOnTop() {
  const on = !!settings.alwaysOnTop;
  const b = iconButton(on ? "pin" : "onTop", on ? t("항상 위에 고정 끄기") : t("항상 위에 고정"), () => saveSetting({ alwaysOnTop: !on }), on ? "on" : "");
  b.id = "ontop-btn";
  document.getElementById("ontop-btn").replaceWith(b);
}

function renderSettings() {
  renderOnTop();
  document.documentElement.dataset.theme = settings.theme ?? "light";
  document.querySelectorAll("#accent button").forEach((b) => b.classList.toggle("on", b.dataset.value === (settings.theme ?? "light")));
  document.getElementById("hotkey").replaceChildren(
    ...(settings.hotkey ? settings.hotkey.split("+").flatMap((k, i) => (i ? [" + ", el("kbd", "", k)] : [el("kbd", "", k)])) : [t("없음")]),
  );
  document.querySelectorAll("#retention button").forEach((b) => b.classList.toggle("on", b.dataset.value === settings.retention));
  document.querySelectorAll("#lang button").forEach((b) => b.classList.toggle("on", b.dataset.value === (settings.lang ?? "auto")));
  document.querySelectorAll("#click-action button").forEach((b) => b.classList.toggle("on", b.dataset.value === (settings.clickAction ?? "paste")));
  const off = settings.toast === "off";
  document.getElementById("toast-on").checked = !off;
  document.getElementById("toast-pos").classList.toggle("off", off);
  document.querySelectorAll("#toast-pos button").forEach((b) => b.classList.toggle("on", b.dataset.value === settings.toast));
  document.getElementById("toast-seconds").classList.toggle("off", off);
  document
    .querySelectorAll("#toast-seconds button")
    .forEach((b) => b.classList.toggle("on", Number(b.dataset.value) === (settings.toastSeconds ?? 4)));
  document.querySelectorAll("[data-setting]").forEach((input) => (input.checked = !!settings[input.dataset.setting]));
}

function setupSettings() {
  document.getElementById("settings-btn").replaceWith(Object.assign(iconButton("settings", t("설정"), openSettings), { id: "settings-btn" }));
  // 팝업은 이 버튼으로만 닫힌다 (copymem은 트레이에서 계속 기록)
  document.getElementById("close-btn").replaceWith(iconButton("x", t("닫기"), () => call("hide_window")));
  document.getElementById("settings-close").replaceWith(iconButton("x", t("닫기"), () => call("hide_window")));
  document.getElementById("settings-back").replaceWith(iconButton("back", t("뒤로 (Esc)"), closeSettings));
  document.querySelectorAll("[data-icon]").forEach((s) => s.replaceWith(Object.assign(icon(s.dataset.icon, 22), { className: "icon row-icon" })));

  // 단축키 녹화: 버튼을 누른 뒤 원하는 조합을 누른다
  const $hotkey = document.getElementById("hotkey");
  const $hint = document.getElementById("hotkey-hint");
  const recording = () => $hotkey.classList.contains("recording");
  const setHint = (text, error = false) => {
    clearTimeout($hint.timer);
    $hint.textContent = text;
    $hint.classList.toggle("error", error);
    if (error) $hint.timer = setTimeout(() => setHint(t("눌러서 새 조합 입력")), 4000);
  };
  const modsOf = (e) => [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Cmd"].filter(Boolean);
  // 입력하는 동안 지금 누르고 있는 키를 버튼에 그대로 보여 준다 (Ctrl + Shift + …)
  const showKeys = (keys, waiting) => {
    if (!keys.length) return ($hotkey.textContent = t("키 조합을 누르세요…"));
    $hotkey.replaceChildren(...keys.flatMap((k, i) => (i ? [" + ", el("kbd", "", k)] : [el("kbd", "", k)])), waiting ? " + …" : "");
  };
  $hotkey.onclick = () => {
    $hotkey.classList.add("recording");
    showKeys([]);
    setHint(t("Esc: 취소 · Backspace: 없애기"));
  };
  $hotkey.onkeyup = (e) => recording() && showKeys(modsOf(e), true);
  $hotkey.onkeydown = (e) => {
    if (!recording()) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") {
      $hotkey.classList.remove("recording");
      setHint(t("눌러서 새 조합 입력"));
      renderSettings();
      return;
    }
    const mods = modsOf(e);
    if (!mods.length && ["Backspace", "Delete"].includes(e.key)) {
      // 단축키 없음: 팝업은 트레이 아이콘으로 연다
      $hotkey.classList.remove("recording");
      setHint(t("눌러서 새 조합 입력"));
      saveSetting({ hotkey: "" });
      return;
    }
    if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return showKeys(mods, true);
    const key = e.code.replace(/^Key|^Digit/, "");
    if (!mods.length) {
      // 단독 키는 받지 않는다
      showKeys([key]);
      return setHint(t("Ctrl·Alt·Shift 중 하나와 함께 눌러 주세요"), true);
    }
    showKeys([...mods, key]);
    $hotkey.classList.remove("recording");
    const combo = [...mods, key].join("+");
    // 다른 앱(또는 Windows)이 이미 쓰는 조합이면 등록이 안 된다. 말없이 되돌리지 않고 이유를 보여 준다
    saveSetting({ hotkey: combo }).then((ok) =>
      ok ? setHint(t("눌러서 새 조합 입력")) : setHint(t("{k}는 다른 앱이 쓰고 있어요. 다른 조합을 눌러 주세요", { k: combo }), true),
    );
  };
  $hotkey.onblur = () => {
    if (recording()) {
      $hotkey.classList.remove("recording");
      setHint(t("눌러서 새 조합 입력"));
      renderSettings();
    }
  };

  document.querySelectorAll("#retention button").forEach((b) => (b.onclick = () => saveSetting({ retention: b.dataset.value })));
  document.querySelectorAll("#accent button").forEach((b) => (b.onclick = () => saveSetting({ theme: b.dataset.value })));
  document.querySelectorAll("#click-action button").forEach((b) => (b.onclick = () => saveSetting({ clickAction: b.dataset.value })));
  // 언어를 바꾸면 창을 새로 불러 모든 문구를 다시 그린다 (설정 화면은 다시 연다)
  document.querySelectorAll("#lang button").forEach(
    (b) =>
      (b.onclick = async () => {
        await saveSetting({ lang: b.dataset.value });
        if (syncLang(b.dataset.value)) {
          sessionStorage.setItem("reopenSettings", "1");
          location.reload();
        }
      }),
  );

  // 기록 전체 삭제: 실수로 지우지 않게 한 번 더 눌러야 지운다 (3초 안에)
  const $clear = document.getElementById("clear-history");
  let armTimer = null;
  const disarm = (label = t("기록 전체 삭제")) => {
    clearTimeout(armTimer);
    $clear.classList.remove("armed");
    $clear.textContent = label;
  };
  $clear.onclick = async () => {
    if (!$clear.classList.contains("armed")) {
      $clear.classList.add("armed");
      $clear.textContent = t("한 번 더 누르면 삭제");
      armTimer = setTimeout(disarm, 3000);
      return;
    }
    const removed = await call("clear_history");
    disarm(t("{n}개 삭제했습니다", { n: removed ?? 0 }));
    armTimer = setTimeout(disarm, 2000);
  };
  document.querySelectorAll("#toast-pos button").forEach((b) => (b.onclick = () => saveSetting({ toast: b.dataset.value })));
  document
    .querySelectorAll("#toast-seconds button")
    .forEach((b) => (b.onclick = () => saveSetting({ toastSeconds: Number(b.dataset.value) })));
  // 끄기를 다시 풀면 직전 위치로 돌아간다
  document.getElementById("toast-on").onchange = (e) =>
    saveSetting(
      e.target.checked
        ? { toast: settings.lastToast || "bottom-right" }
        : { toast: "off", lastToast: settings.toast },
    );
  document.querySelectorAll("[data-setting]").forEach(
    (input) => (input.onchange = () => saveSetting({ [input.dataset.setting]: input.checked })),
  );
  setupUpdate();
}

// 업데이트 확인 → 새 버전이 있으면 같은 버튼이 "설치"로 바뀐다
function setupUpdate() {
  const $btn = document.getElementById("update-btn");
  const $status = document.getElementById("update-status");
  window.__TAURI__.app?.getVersion().then((v) => (document.getElementById("app-version").textContent = `CoMem ${v}`));
  let next = null;
  const done = (status, label) => {
    $status.textContent = status;
    $btn.textContent = label;
    $btn.disabled = false;
  };
  $btn.onclick = async () => {
    $btn.disabled = true;
    if (next) {
      $btn.textContent = t("설치 중…");
      try {
        await invoke("install_update"); // 성공하면 앱이 다시 시작된다
      } catch (e) {
        console.error(e);
        done(t("설치 실패"), t("다시 시도"));
      }
      return;
    }
    $btn.textContent = t("확인 중…");
    try {
      next = await invoke("check_update");
      next ? done(t("새 버전 {v}", { v: next }), t("설치")) : done(t("최신 버전입니다"), t("업데이트 확인"));
    } catch (e) {
      console.error(e);
      done(t("확인 실패"), t("업데이트 확인"));
    }
  };
}

// ---------- 입력 ----------

function setupInput() {
  document.getElementById("search-icon").replaceWith(icon("search", 20));

  let timer;
  $search.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      cursor = 0;
      refresh();
    }, 80);
  });

  $list.addEventListener("scroll", () => {
    if ($list.scrollTop + $list.clientHeight > $list.scrollHeight - 400) loadMore();
  });

  const merge = document.getElementById("merge-btn");
  merge.append(icon("layers", 18), t("한 번에 붙여넣기"));
  merge.onclick = mergePaste;
  const queue = document.getElementById("queue-btn");
  queue.append(icon("listOrdered", 18), t("순서대로 붙여넣기"));
  queue.title = t("Ctrl+V를 누를 때마다 다음 항목이 붙여넣어집니다");
  queue.onclick = startQueue;
  document.getElementById("sel-save").onclick = savePicked;
  setupFeedback();
  document.getElementById("licenses").onclick = () => call("open_licenses");
  document.getElementById("sel-clear").onclick = clearPicks;
  document.getElementById("sel-delete").onclick = deletePicked;

  document.addEventListener("keydown", (e) => {
    if (!$settings.hidden) {
      if (e.key === "Escape") closeSettings();
      return;
    }
    const ctrl = e.ctrlKey || e.metaKey;
    const searchEmpty = $search.value === "";

    if (e.key === " " && (ctrl || searchEmpty)) {
      e.preventDefault();
      if (items[cursor]) togglePick(items[cursor]);
      return;
    }

    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        cursor = Math.min(cursor + 1, items.length - 1);
        markCursor();
        break;
      case "ArrowUp":
        e.preventDefault();
        cursor = Math.max(cursor - 1, 0);
        markCursor();
        break;
      case "Escape":
        e.preventDefault();
        // 팝업은 닫지 않는다 (닫기 버튼으로만)
        if (picked.length) clearPicks();
        else if ($search.value) {
          $search.value = "";
          refresh();
        }
        break;
      case "Tab": {
        e.preventDefault();
        const order = ["all", "pinned", "image", "link"];
        const idx = (order.indexOf(filter) + (e.shiftKey ? -1 : 1) + order.length) % order.length;
        setFilter(order[idx]);
        break;
      }
      default: {
        const item = items[cursor];
        if (!ctrl || !item) return;
        // e.code로 봐야 한글 입력 상태에서도 동작한다 (e.key는 'ㅊ' 등이 됨)
        if (e.code === "KeyD") deleteItem(item);
        else if (e.code === "KeyT") editTags(cursor);
        // 검색창이나 인식한 글자에서 글자를 선택해 둔 경우는 그 글자를 평소처럼 복사한다
        else if (e.code === "KeyC" && $search.selectionStart === $search.selectionEnd && !window.getSelection().toString())
          useItem(item, false);
        else return;
        e.preventDefault();
      }
    }
  });
}

// ---------- 시작 ----------

setupSettings();
setupInput();
setupChipScroll();
setupListWheel();
setupPickHint();
renderChips();
// 카드에 출처 앱을 보일지 알아야 하므로 설정을 먼저 읽는다
// 설정(테마·출처 앱 표시·항상 위)을 읽어 화면에 반영한다.
// 앱이 막 켜질 때는 백엔드가 준비되기 전에 이 창이 먼저 뜰 수 있어서, 팝업을 열 때마다 다시 읽는다.
async function loadSettings() {
  const s = await call("get_settings");
  if (!s) return;
  settings = s;
  if (syncLang(settings.lang)) return location.reload();
  document.documentElement.dataset.theme = settings.theme ?? "light";
  renderOnTop();
}
if (sessionStorage.getItem("reopenSettings")) {
  sessionStorage.removeItem("reopenSettings");
  openSettings();
}
loadSettings().then(() => (document.hidden ? (stale = true) : refresh()));

// 팝업이 숨어 있는 동안은 목록을 들고 있지 않는다 (카드·썸네일이 메모리를 차지).
// 다시 보이면 새로 불러온다 (popup-shown, 또는 최소화에서 되돌릴 때)
let stale = false;
document.addEventListener("visibilitychange", () => {
  if (document.hidden) {
    stale = true;
    items = [];
    $list.replaceChildren();
  } else if (stale) {
    stale = false;
    refresh();
  }
});

listen("history-changed", () => {
  if (document.hidden) stale = true;
  else refresh();
});

listen("popup-shown", () => {
  loadSettings();
  closeSettings();
  $search.value = "";
  cursor = 0;
  picked = [];
  if (filter !== "all") setFilter("all");
  else refresh();
  $search.focus();
});

$search.focus();
