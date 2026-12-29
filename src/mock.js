// 브라우저에서 index.html / toast.html / editor.html을 그냥 열었을 때 쓰는 가짜 백엔드.
// Tauri 안에서 실행되면 아무 일도 하지 않는다. (UI를 먼저 다듬기 위한 미리보기용)
(() => {
  if (window.__TAURI__) return;

  const HOUR = 3600e3;
  const DAY = 24 * HOUR;
  const now = Date.now();

  // 출처 앱 아이콘 (실제 앱처럼 실행 파일에서 꺼낸 32px PNG)
  const ICONS = {
    word: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAYAAABzenr0AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAHESURBVFhH7ZcxSEJRFIbdQqKHS2ENNZVE0BA2ZINYRGNUQ2BLQ4NLuLQItRRtEQiB0RgYETQ1ODk4OETQgwqHggiHBgcjIhoabvwX7uO+c62njyOE9MEPvvM45/yce55PA4F/PEjk63YiXxdtkk37GTRIYhXtZ0ATuEX7GdAEbtF+BjSBW7SfQeywIrw0nXs0CjerQDhZtMPJovCjgdVLMZrKSRO0cLOCAaNwK+qfz4hIuijGtu586e8YUIysl5zi1dqnjE2my05MwW7g/vldFl7avZHXs5krp1n6qOKKlSuv/AbOSi+y+P7Fk7w+LlQdA4XrmozBCMA9dgPbJw+uZmoi4O3jy2VKTYTVAEYPcO44cwATMATWDm7l6AGOgt0ApMAxAExFH7tCz7GiG6Jv8dwVa0UuA/rYASaBpwLgGIC+gBCrAbWIAGZUXDemLyDEakAtIsDnRnF9ASFWA2oRgb5o+neCHodYDfhRRxjw/TruXTgVweFlYU3tiFA860v094dB1+CM+FFDcyIYWWmvge7xlPCSFdszCjcr2s+gZ2JT/CYrmjGKtiLaz4AmcIv2M6AJ3KL9DELxrE2TGOX916zj+QZiM4xPYp/TQgAAAABJRU5ErkJggg==",
    ppt: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAYAAABzenr0AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAHMSURBVFhH7Za/S8NAFMf9EzrVocVBodZfqKtiqGI5KA7B/yAILsmQ1cmM4pLNDgqdFFws1cmhoFAQlzpoFxdBEBwMGYvTk1ebWl7urpekRRAffJZrct9PXl6TjI39V8TyLJbyLGZ7Fqt6FvM9iwECrhngg2tWwTVtcM0UPT92dYMrQSClT4BSSSziWUzvv1oenGDaFZ3uq1SexRwaxoMTysOh+0tLNTyCgLpEyyjoLaMAKjzvrNOQQfzcjoaWfWhoWYjDtTYBR8WFjgQnRAbOxPdg0k2jcqDNxBFAKr8tgKRCAp/tNpfXs3IofAgCtlDg4/6mg//U7K29HB8OW6AqFOhfe69f9aTo8QkFfCUBbP+IBEAogO1G3i5PpXMwMgEKXv1daTYksLeYgXppDh63l2IhFAg6gDSNYih45AJ0XURCAbUhlJFQQO1vKCOhQPhBFJWEAuFHcVQSCPReRrFfx7WVTFwBv3P1sjJyad3IpUHGbn4c9pezcQTUvg9P1qac8uokDOJ2a54GyFD7JAvqYnPaOd/IgYhaMU8DZEQLDwpb1r1vdENV8Fy1tosKhwYnl7P5IPAc+cBFqa6IjU8xQVdwDX/DY4YX/GfrC0p5B13T7gZtAAAAAElFTkSuQmCC",
    vscode: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAYAAABzenr0AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAPXSURBVFhHtdHfT1tlGAfwh9FSoBsDiotBSVtYu0RvNJpdmHih0Qsv/Q/MLjQmtnSB0sJoy6/SOhitCya66XSy8WODtbSj0DI6k7nolvXHaU+ZiReGKZnJIOnp2d1YHnOO1rTv2vcUHN/kc/e+z/M95wXYh7w6vPqWfnrjXtvUgy3Npc1HmslfPeSZfYuwXGaP8mCPonz0Nh67/ljUsbC90/7Vb5fJ8881r4xGP5LZ1niwrWGePvi4SMf89o52P4poBiJG6F9Dkj7Il9R+dXtH52HfIefsKWpHxACnbmAp+gBf1tHZR5vkrF1HZYssQN8qlqNf5KnIebtKc39knlxI0vl5KnJmRdHZQqrDp8Kr0BtBKTofTyUOVHkz38AX6yhQejN3dB5WRS7NR1he2xu+D9YwVoJcSAKVJ3MevBksVO3N8GoP+0HJ5daV+2AJo5RqywqvG1kz6a7xSAP1HvYX8GSwlJYJdiy/XN0XOl5jDW9CzwpKEUoK5xFReXSBRxo4OMGGYYLFcurG0z+rB6PvH+hZzoF5GaUctoauCH9KKC0WmM8hDQjvrTjDrsMZFssaY55C7w0Ec6isA+ZQ7oh16dPCJ0PEenIhSTwolhhPr8M4i1T2WwjdoWcozEvrL1muHy9c/l+BqzmkKbpwaCw9B2NppBq+i9C9jNC1JDpkXppr7Qk0Fw36N4hY13ElhzTkHTh4OjULp9NI5UogWFaxsStgIe8XRiwwl0Ma8g4ou4Mz4LiN8HlKUoOLkSpQ2zGbQ5qiC8qu4AycDKKo7yaCOyVJ6U7NtLpT5Z6gsgKt5kCz/GSABVMAi/RGEVwpSXJ3im1xMW+WKKBon8khzT/LTYssdAawJHMEwZl4CqMM0lSNMlyji/n4mQLTOaQBhWlxCYyLWI680/9T09Ddd6ucDAdOBqXUOZnpVjcjPgki1rRf5pAGhAVg9GMp9Z1+Z/5rGkeSb1Q7mT9gJIlSZM5kWjhfUYFao+9LMPixUJXBzzWYfO8V/k4hDUOJJtlwMg3DSZRSNZLkmtzMJ9pLHNKIgxUG3yR85kOBzOC71WC81kQuz0coUV1hCYF2iqMi51cUoYR8KBGEoQRK0f7AUZGzdxX5YGIKBhNIo73IUZEzdx2ZIz4FA3EsR3ORoyLn7Sk1jvgJcMSxFM33XFlt57Y2yFl7jtwePwH2OJI032VLaju//aRl4ve3yTn/KzJb7EOwxbJgi2Ge5kK2SNu5rSct3gffknefW2S22OvQH8tCfwxlAylUX8iKXv56nxcXpe/ea0fO/vnjC2c3/3px8uFDlWfDRR7J52++l/Lzcjy2EAAAAABJRU5ErkJggg==",
    edge: "data:image/png;base64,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",
    excel: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAYAAABzenr0AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAGqSURBVFhH7Zc/SMNAFMa7itLWf6U6WDKIIKWgIoWCYFwEsZM4CMXNIoKIiyB0ERw6OIl1E4TippuCk4vF0Tg5Ck6OCg6OT17gQvhe7DXxAlL84EfTy919X+/dkTSR+JdGVrPqWM0qdcpM6yAMDvoJoYGOAJO2oJ8QGuhAAx3oJ4QGOtBAB/oJoYEONNCBfkJjxxXSkWusRw+QrtlOumZTFPr35ml403ZD/CaAmDgMPYvjlNwped+xJDr+VoDcYZnuX55c9m9OvPa5xobXztexBWBOHy6J9fH16QbiNjZm8Sf2Nx6ATdmcVb87p+WzXfeaVThaiz8As3VV91ZB/XoOg/1iC8AoY9br+5u4H3uA6+eWFyCo9orkbI4yK1OUrRRd8L6OwACq7lwCtR+4LNiPMR6ANyEvOYvrzqgw6lT4MR4g6BiqQBePt2ICowH8R86/5OpUsLiPf4zRAFHoigCRH8ep7ZIIEBZ8/xDqnRyhn+jLj1KqaMUbYGBhgnRkVqfFxJ2CfkKDS3lqx1C5ICYNA/oJ4QDToJ8QDjAN+gllK0UHBxlE/9es6/UNu4lLIFrb/iwAAAAASUVORK5CYII=",
    chrome: "data:image/png;base64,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",
    explorer: "data:image/png;base64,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",
    memo: "data:image/png;base64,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",
  };
  const APPS = {
    chrome: { name: "Chrome", color: "#1a73e8", icon: ICONS.chrome },
    edge: { name: "Microsoft Edge", color: "#0c59a4", icon: ICONS.edge },
    memo: { name: "메모장", color: "#5f6368", icon: ICONS.memo },
    explorer: { name: "파일 탐색기", color: "#f2b01e", icon: ICONS.explorer },
    vscode: { name: "VS Code", color: "#0b7ad1", icon: ICONS.vscode },
    excel: { name: "Excel", color: "#107c41", icon: ICONS.excel },
    word: { name: "Word", color: "#185abd", icon: ICONS.word },
    ppt: { name: "PowerPoint", color: "#c43e1c", icon: ICONS.ppt },
  };

  // 가짜 스크린샷 썸네일 만들기
  function fakeShot(kind) {
    const c = document.createElement("canvas");
    c.width = 480;
    c.height = 280;
    const g = c.getContext("2d");
    g.fillStyle = "#ffffff";
    g.fillRect(0, 0, 480, 280);
    if (kind === "chart") {
      g.fillStyle = "#1f2937";
      g.font = "bold 22px sans-serif";
      g.fillText("2026년 3분기 매출 보고서", 24, 42);
      g.fillStyle = "#6b7280";
      g.font = "15px sans-serif";
      g.fillText("전년 동기 대비 18% 증가", 24, 68);
      const bars = [90, 130, 110, 170, 150, 210];
      bars.forEach((h, i) => {
        g.fillStyle = i === 5 ? "#6750a4" : "#c9bdf0";
        g.fillRect(40 + i * 70, 260 - h, 44, h);
      });
    } else if (kind.startsWith("photo")) {
      // 사진처럼 보이는 풍경 (하늘, 해, 산)
      const [sky1, sky2, sun, far, near] = {
        photo1: ["#7ec8f2", "#e0f4ff", "#ffd54f", "#7aa96b", "#4e7d45"],
        photo2: ["#ff9a76", "#ffe0b2", "#fff3e0", "#8d6e63", "#5d4037"],
        photo3: ["#283593", "#7986cb", "#fffde7", "#3949ab", "#1a237e"],
        photo4: ["#80cbc4", "#e0f2f1", "#ffffff", "#4db6ac", "#00796b"],
      }[kind];
      const sky = g.createLinearGradient(0, 0, 0, 280);
      sky.addColorStop(0, sky1);
      sky.addColorStop(1, sky2);
      g.fillStyle = sky;
      g.fillRect(0, 0, 480, 280);
      g.fillStyle = sun;
      g.beginPath();
      g.arc(360, 80, 34, 0, Math.PI * 2);
      g.fill();
      [[far, 150, [0, 60, 140, 230, 320, 410, 480]], [near, 200, [0, 90, 200, 300, 390, 480]]].forEach(([c, base, xs]) => {
        g.fillStyle = c;
        g.beginPath();
        g.moveTo(0, 280);
        xs.forEach((x, i) => g.lineTo(x, base - (i % 2 ? 70 : 10)));
        g.lineTo(480, 280);
        g.fill();
      });
    } else {
      g.fillStyle = "#f1f3f4";
      g.fillRect(0, 0, 480, 40);
      g.fillStyle = "#1a73e8";
      g.fillRect(20, 70, 200, 18);
      g.fillStyle = "#d1d5db";
      for (let i = 0; i < 6; i++) g.fillRect(20, 105 + i * 26, 300 + ((i * 47) % 120), 12);
      g.fillStyle = "#fde68a";
      g.fillRect(340, 70, 120, 120);
    }
    return c.toDataURL("image/png");
  }

  let nextId = 1;
  const items = [];
  function add(minsAgo, data) {
    items.push({
      id: nextId++,
      kind: "text",
      preview: "",
      thumb: null,
      width: null,
      height: null,
      pinned: false,
      used_at: now - minsAgo * 60e3,
      tags: [],
      source: null,
      link: null,
      ocr: null,
      ...data,
    });
  }

  add(1, {
    kind: "link",
    preview: "https://github.com/tauri-apps/tauri",
    source: APPS.chrome,
    link: { title: "Tauri — 더 작고 빠른 데스크톱 앱 만들기", url: "https://github.com/tauri-apps/tauri", domain: "github.com" },
    tags: ["개발"],
  });
  add(4, { preview: "내일 점심 11시 반에 정문 앞에서 봬요!", source: APPS.memo });
  add(12, {
    kind: "image",
    thumb: fakeShot("chart"),
    width: 1440,
    height: 840,
    source: APPS.excel,
    ocr: "2026년 3분기 매출 보고서\n전년 동기 대비 18% 증가",
    tags: ["보고서"],
  });
  add(25, {
    preview: 'const hotkey = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyV);',
    source: APPS.vscode,
  });
  add(48, { preview: "디자인 리뷰가 목요일 오후 3시로 옮겨졌습니다. 회의실은 3층 대회의실입니다.", source: APPS.word, pinned: true, tags: ["회의"] });
  add(95, {
    kind: "link",
    preview: "https://www.notion.so/team/Roadmap-2026",
    source: APPS.edge,
    link: { title: "2026 제품 로드맵", url: "https://www.notion.so/team/Roadmap-2026", domain: "notion.so" },
  });
  add(60 * 20, { preview: "서울특별시 강남구 테헤란로 152, 12층", source: APPS.memo, tags: ["주소"] });
  add(60 * 26, { kind: "image", thumb: fakeShot("page"), width: 1280, height: 720, source: APPS.chrome });
  add(60 * 30, { preview: "환불 요청 건은 영업일 기준 3~5일 안에 처리됩니다.", source: APPS.edge });
  // 사진 여러 장 (폴더에 한 번에 저장 미리보기용)
  ["photo1", "photo2", "photo3", "photo4"].forEach((p, i) =>
    add(60 * 32 + i, { kind: "image", thumb: fakeShot(p), width: 4032, height: 2268, source: APPS.explorer, tags: ["여행"] }),
  );
  for (let i = 0; i < 24; i++) {
    add(60 * 24 * (2 + i), {
      preview: ["회의록 초안 공유드립니다.", "npm run build", "견적서 v3 최종본", "https://example.com/docs"][i % 4],
      source: Object.values(APPS)[i % 8],
    });
  }

  let settings = {
    hotkey: "Ctrl+Shift+V",
    retention: "30d",
    toast: "off",
    toastSeconds: 4,
    linkPreview: true,
    sourceApp: true,
    autostart: false,
    alwaysOnTop: false,
    theme: "light",
    lang: "auto",
    clickAction: "paste",
    autoUpdate: true,
  };
  // 새로 고쳐도 설정이 남게 (언어를 바꾸면 창을 새로 부르므로)
  try {
    Object.assign(settings, JSON.parse(localStorage.getItem("mockSettings") || "{}"));
  } catch {}
  // 스크린샷용: index.html?theme=dark&demo=select|settings
  const params = new URLSearchParams(location.search);
  if (params.get("theme")) settings.theme = params.get("theme");

  const listeners = {};
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const find = (id) => items.find((i) => i.id === id);
  const sorted = () => [...items].sort((a, b) => b.pinned - a.pinned || b.used_at - a.used_at);

  function matches(item, query, filter) {
    if (filter === "pinned" && !item.pinned) return false;
    if (filter === "image" && item.kind !== "image") return false;
    if (filter === "link" && item.kind !== "link") return false;
    const hay = [item.preview, item.ocr, item.link?.title, item.source?.name, ...item.tags.map((t) => `#${t}`)].join(" ").toLowerCase();
    return query
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean)
      .every((w) => (w.startsWith("#") ? item.tags.some((t) => t.toLowerCase().startsWith(w.slice(1))) : hay.includes(w)));
  }

  const commands = {
    list_items: ({ query, filter, offset }) =>
      sorted()
        .filter((i) => matches(i, query, filter))
        .slice(offset, offset + 200),
    get_item: ({ id }) => find(id) ?? null,
    // 브라우저에는 돌아갈 창이 없으므로 붙여넣기는 늘 실패(복사만)로 흉내 낸다
    use_item: ({ id, paste }) => {
      find(id).used_at = Date.now();
      console.info(paste ? "[mock] 붙여넣기 시도 → 복사만:" : "[mock] 복사:", id);
      return false;
    },
    toggle_pin: ({ id }) => {
      find(id).pinned = !find(id).pinned;
    },
    delete_item: ({ id }) => {
      items.splice(items.indexOf(find(id)), 1);
    },
    set_tags: ({ id, tags }) => {
      find(id).tags = [...new Set(tags.map((t) => t.replace(/^#/, "")))];
    },
    all_tags: () => [...new Set(items.flatMap((i) => i.tags))],
    delete_tag: ({ tag }) => items.forEach((i) => (i.tags = i.tags.filter((t) => t !== tag))),
    ocr_item: async ({ id }) => {
      await sleep(700);
      find(id).ocr ||= "Google 검색\n이미지에서 인식한 글자 예시입니다.";
      return find(id).ocr;
    },
    get_image: ({ id }) => find(id).thumb,
    save_image: ({ id, name }) => {
      const a = Object.assign(document.createElement("a"), { href: find(id).thumb, download: name });
      a.click();
      return a.download;
    },
    save_png: ({ dataUrl, name }) => {
      Object.assign(document.createElement("a"), { href: dataUrl, download: name }).click();
      return name;
    },
    save_items: ({ files }) => {
      console.info("[mock] 폴더에 저장 (토스트: toast.html?demo=saved):", files);
      return files.length;
    },
    open_licenses: () => console.info("[mock] THIRD_PARTY_NOTICES.txt 열기"),
    open_saved_folder: () => console.info("[mock] 저장한 폴더 열기"),
    send_feedback: async ({ text }) => {
      await sleep(400);
      console.info("[mock] 의견 보냄:", text);
    },
    merge_paste: ({ ids, separator }) => console.info("[mock] 한 번에 붙여넣기 준비:", ids, JSON.stringify(separator)),
    start_queue: ({ ids }) => console.info("[mock] 순차 붙여넣기 시작:", ids),
    open_editor: ({ id }) => window.open(`editor.html?id=${id}`, "_blank", "width=1100,height=720"),
    open_url: ({ url }) => window.open(url, "_blank"),
    get_settings: () => ({ ...settings }),
    set_settings: ({ settings: next }) => {
      settings = { ...settings, ...next };
      try {
        localStorage.setItem("mockSettings", JSON.stringify(settings));
      } catch {}
    },
    hide_window: () => console.info("[mock] 팝업 숨김"),
    open_main: () => console.info("[mock] 팝업 열기"),
    copy_text: ({ text }) => console.info("[mock] 글자 복사:", text),
    clear_history: () => {
      const before = items.length;
      for (let i = items.length - 1; i >= 0; i--) if (!items[i].pinned) items.splice(i, 1);
      return before - items.length;
    },
    hide_toast: () => console.info("[mock] 토스트 숨김"),
    focus_toast: () => {},
    toast_ready: () => [],
    stop_queue: () => console.info("[mock] 순차 붙여넣기 중지"),
    save_edited_image: ({ keepOpen }) => console.info("[mock] 편집한 이미지 복사", keepOpen ? "(창 유지)" : ""),
    close_editor: () => console.info("[mock] 편집기 닫기"),
    check_update: async () => {
      await sleep(600);
      return "0.1.2";
    },
    install_update: async () => {
      await sleep(1000);
      console.info("[mock] 업데이트 설치 → 다시 시작");
    },
  };

  window.__TAURI__ = {
    app: { getVersion: async () => "0.1.1" },
    core: {
      async invoke(cmd, args = {}) {
        if (!commands[cmd]) throw new Error(`mock: ${cmd} 없음`);
        return structuredClone(await commands[cmd](args));
      },
    },
    event: {
      async listen(name, cb) {
        (listeners[name] ||= []).push(cb);
        return () => {};
      },
      emit(name, payload) {
        (listeners[name] || []).forEach((cb) => cb({ payload }));
      },
    },
  };
  window.__COPYMEM_MOCK__ = { items, APPS };

  // 스크린샷용 화면 만들기 (index.html?demo=select|settings|ocr|photos, editor.html?demo=ocr)
  const demo = params.get("demo");
  if (demo && !location.pathname.endsWith("toast.html")) {
    const picks = () => document.querySelectorAll("#list > li .pick");
    setTimeout(() => {
      if (demo === "settings") document.getElementById("settings-btn")?.click();
      if (demo === "select") [1, 0, 3].forEach((i) => picks()[i]?.click());
      if (demo === "ocr") {
        document.querySelector(".ocr-line")?.click();
        document.getElementById("ocr-btn")?.click(); // 편집기
        setTimeout(() => document.querySelector(".ocr-line")?.closest("li")?.scrollIntoView({ block: "start" }), 300);
      }
      if (demo === "photos") {
        $("#search").value = "#여행";
        $("#search").dispatchEvent(new Event("input"));
        setTimeout(() => [0, 1, 2, 3].forEach((i) => picks()[i]?.click()), 400);
      }
    }, 600);
  }
  function $(sel) {
    return document.querySelector(sel);
  }
})();
