use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 고정되지 않은 항목의 보관 개수 (종류별). 텍스트는 작아서 넉넉히 쌓는다.
const MAX_TEXT: i64 = 20_000;
const MAX_IMAGE: i64 = 1_000;
/// 한 번에 프론트엔드로 보내는 항목 수 (스크롤하면 다음 묶음을 불러온다).
const PAGE_SIZE: i64 = 60;
/// 목록에 보여줄 텍스트 미리보기 길이.
const PREVIEW_CHARS: i64 = 300;

/// 목록/토스트에서 쓰는 열. 태그는 ",태그1,태그2," 형태로 저장한다.
/// 링크는 열기에 쓰도록 주소 전체를 따로 읽는다.
const VIEW_COLUMNS: &str = "id, kind, substr(text, 1, ?1), thumb, width, height, pinned, used_at, tags,
     source, link_title, CASE WHEN kind = 'link' THEN text END, ocr,
     (SELECT icon FROM app_icons WHERE name = items.source)";

/// 출처 앱 아이콘 배경색. 앱 이름마다 늘 같은 색이 나온다.
const APP_COLORS: [&str; 8] = [
    "#1a73e8", "#0b8043", "#c2185b", "#e37400", "#6750a4", "#00897b", "#5f6368", "#d93025",
];

pub struct Db {
    conn: Connection,
    image_dir: PathBuf,
}

#[derive(Serialize, Clone)]
pub struct ItemView {
    pub id: i64,
    pub kind: String,
    pub preview: String,
    pub thumb: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub pinned: bool,
    pub used_at: i64,
    pub tags: Vec<String>,
    pub source: Option<Source>,
    pub link: Option<Link>,
    /// 이미지에서 인식한 글자 (글자 인식을 한 번 하면 저장)
    pub ocr: Option<String>,
}

/// 복사한 순간의 전면 앱
#[derive(Serialize, Clone)]
pub struct Source {
    pub name: String,
    pub color: &'static str,
    /// 실행 파일에서 꺼낸 아이콘 (PNG data URL). 없으면 첫 글자 + color
    pub icon: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Link {
    /// 링크 미리보기가 켜져 있을 때만 가져온다
    pub title: Option<String>,
    pub url: String,
    pub domain: String,
}

pub enum Payload {
    Text(String),
    Image { png_path: PathBuf },
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn split_tags(stored: &str) -> Vec<String> {
    stored.split(',').filter(|t| !t.is_empty()).map(String::from).collect()
}

/// 사용자가 입력한 태그를 정리한다: 앞의 #, 쉼표, 공백 제거, 중복 제거.
pub fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t: String = t
            .trim()
            .trim_start_matches('#')
            .chars()
            .map(|c| if c.is_whitespace() { '-' } else { c })
            .filter(|c| *c != ',')
            .collect();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// 주소 하나만 복사했는지 (앞뒤 공백 제외, 중간에 공백 없음)
pub fn is_url(text: &str) -> bool {
    let t = text.trim();
    (t.starts_with("http://") || t.starts_with("https://"))
        && t.len() < 2048
        && !t.contains(char::is_whitespace)
}

fn domain_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.rsplit('@').next().unwrap_or(host).to_string()
}

fn source_of(name: String, icon: Option<String>) -> Source {
    let n = name.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
    Source { name, color: APP_COLORS[n % APP_COLORS.len()], icon }
}

fn view_from_row(r: &Row) -> rusqlite::Result<ItemView> {
    let link = r.get::<_, Option<String>>(11)?.map(|url| Link {
        title: r.get(10).ok().flatten(),
        domain: domain_of(url.trim()),
        url: url.trim().to_string(),
    });
    Ok(ItemView {
        id: r.get(0)?,
        kind: r.get(1)?,
        preview: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
        thumb: r.get(3)?,
        width: r.get(4)?,
        height: r.get(5)?,
        pinned: r.get::<_, i64>(6)? != 0,
        used_at: r.get(7)?,
        tags: split_tags(&r.get::<_, String>(8)?),
        source: r.get::<_, Option<String>>(9)?.map(|name| source_of(name, r.get(13).ok().flatten())),
        link,
        ocr: r.get(12)?,
    })
}

impl Db {
    pub fn open(data_dir: &Path) -> rusqlite::Result<Self> {
        let image_dir = data_dir.join("images");
        let _ = std::fs::create_dir_all(&image_dir);
        let conn = Connection::open(data_dir.join("copymem.db"))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS items (
                 id      INTEGER PRIMARY KEY AUTOINCREMENT,
                 kind    TEXT NOT NULL,          -- 'text' | 'link' | 'image'
                 hash    TEXT NOT NULL UNIQUE,
                 text    TEXT,
                 thumb   TEXT,                   -- data URL (이미지 썸네일)
                 width   INTEGER,
                 height  INTEGER,
                 pinned  INTEGER NOT NULL DEFAULT 0,
                 used_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_items_used ON items(used_at DESC);
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS app_icons (name TEXT PRIMARY KEY, icon TEXT); -- 출처 앱 아이콘 (못 꺼내면 NULL)",
        )?;
        // 이전 버전 DB에 없는 열 추가
        for (column, def) in [
            ("tags", "TEXT NOT NULL DEFAULT ''"),
            ("source", "TEXT"),     // 출처 앱 이름
            ("link_title", "TEXT"), // 링크 페이지 제목
            ("ocr", "TEXT"),        // 이미지에서 인식한 글자
        ] {
            let exists: bool = conn
                .prepare("SELECT 1 FROM pragma_table_info('items') WHERE name = ?1")?
                .exists([column])?;
            if !exists {
                conn.execute_batch(&format!("ALTER TABLE items ADD COLUMN {column} {def}"))?;
            }
        }
        // 링크 종류가 생기기 전에 텍스트로 저장된 주소들
        conn.execute_batch(
            "UPDATE items SET kind = 'link'
             WHERE kind = 'text' AND (text LIKE 'http://%' OR text LIKE 'https://%')
               AND instr(text, ' ') = 0 AND instr(text, char(10)) = 0 AND length(text) < 2048",
        )?;
        Ok(Self { conn, image_dir })
    }

    pub fn has_app_icon(&self, name: &str) -> bool {
        self.conn
            .query_row("SELECT 1 FROM app_icons WHERE name = ?1", [name], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    /// 출처로 기록됐지만 아직 아이콘을 꺼내 보지 않은 앱 이름들
    pub fn sources_without_icon(&self) -> rusqlite::Result<HashSet<String>> {
        self.conn
            .prepare(
                "SELECT DISTINCT source FROM items
                 WHERE source IS NOT NULL AND source NOT IN (SELECT name FROM app_icons)",
            )?
            .query_map([], |r| r.get(0))?
            .collect()
    }

    pub fn set_app_icon(&self, name: &str, icon: Option<&str>) -> rusqlite::Result<()> {
        self.conn
            .execute("INSERT OR REPLACE INTO app_icons (name, icon) VALUES (?1, ?2)", params![name, icon])
            .map(|_| ())
    }

    pub fn image_path(&self, id: i64) -> PathBuf {
        self.image_dir.join(format!("{id}.png"))
    }

    /// 같은 내용이 이미 있으면 맨 위로 올리고 그 id를 돌려준다.
    /// 출처 앱은 이번에 복사한 앱으로 바꾼다 (copymem 안에서 복사했으면 그대로 둔다).
    pub fn bump_if_exists(&self, hash: &str, source: Option<&str>) -> rusqlite::Result<Option<i64>> {
        let id: Option<i64> = self
            .conn
            .query_row("SELECT id FROM items WHERE hash = ?1", [hash], |r| r.get(0))
            .optional()?;
        if let Some(id) = id {
            self.conn.execute(
                "UPDATE items SET used_at = ?1, source = COALESCE(?2, source) WHERE id = ?3",
                params![now(), source, id],
            )?;
        }
        Ok(id)
    }

    pub fn insert_text(&self, hash: &str, text: &str, source: Option<&str>) -> rusqlite::Result<i64> {
        let kind = if is_url(text) { "link" } else { "text" };
        self.conn.execute(
            "INSERT INTO items (kind, hash, text, source, used_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind, hash, text, source, now()],
        )?;
        let id = self.conn.last_insert_rowid();
        self.trim()?;
        Ok(id)
    }

    /// 이미지 행을 만들고 id를 돌려준다. 원본 PNG는 호출한 쪽이 image_path(id)에 저장한다.
    pub fn insert_image(
        &self,
        hash: &str,
        thumb: &str,
        width: i64,
        height: i64,
        source: Option<&str>,
    ) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO items (kind, hash, thumb, width, height, source, used_at)
             VALUES ('image', ?1, ?2, ?3, ?4, ?5, ?6)",
            params![hash, thumb, width, height, source, now()],
        )?;
        let id = self.conn.last_insert_rowid();
        self.trim()?;
        Ok(id)
    }

    /// 오래된 비고정 항목 정리. 태그가 붙은 항목도 지키지 않는다 (고정만 보호).
    /// 링크는 텍스트와 같은 한도로 센다.
    fn trim(&self) -> rusqlite::Result<()> {
        for (kind, max) in [("text", MAX_TEXT), ("image", MAX_IMAGE)] {
            let mut stmt = self.conn.prepare(
                "SELECT id FROM items WHERE pinned = 0 AND (kind = ?1 OR (?1 = 'text' AND kind = 'link'))
                 ORDER BY used_at DESC LIMIT -1 OFFSET ?2",
            )?;
            let old: Vec<i64> = stmt
                .query_map(params![kind, max], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            for id in old {
                self.delete(id, kind)?;
            }
        }
        Ok(())
    }

    /// 보관 기간(설정)이 지난 비고정 항목 정리. 지운 개수를 돌려준다.
    pub fn prune_before(&self, cutoff_ms: i64) -> rusqlite::Result<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, kind FROM items WHERE pinned = 0 AND used_at < ?1")?;
        let old: Vec<(i64, String)> = stmt
            .query_map([cutoff_ms], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (id, kind) in &old {
            self.delete(*id, kind)?;
        }
        Ok(old.len())
    }

    fn delete(&self, id: i64, kind: &str) -> rusqlite::Result<()> {
        if kind == "image" {
            let _ = std::fs::remove_file(self.image_path(id));
        }
        self.conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn remove(&self, id: i64) -> rusqlite::Result<()> {
        let kind: Option<String> = self
            .conn
            .query_row("SELECT kind FROM items WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        if let Some(kind) = kind {
            self.delete(id, &kind)?;
        }
        Ok(())
    }

    pub fn toggle_pin(&self, id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("UPDATE items SET pinned = 1 - pinned WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_tags(&self, id: i64, tags: Vec<String>) -> rusqlite::Result<()> {
        let tags = normalize_tags(tags);
        let stored = if tags.is_empty() { String::new() } else { format!(",{},", tags.join(",")) };
        self.conn
            .execute("UPDATE items SET tags = ?1 WHERE id = ?2", params![stored, id])?;
        Ok(())
    }

    /// 태그 하나를 모든 항목에서 뗀다 (필터 줄 태그 칩의 X). 뗀 항목 수를 돌려준다.
    pub fn remove_tag(&self, tag: &str) -> rusqlite::Result<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, tags FROM items WHERE tags LIKE ?1 ESCAPE '\\'")?;
        let rows: Vec<(i64, String)> = stmt
            .query_map([format!("%,{},%", escape_like(tag))], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (id, stored) in &rows {
            let rest = split_tags(stored).into_iter().filter(|t| t != tag).collect();
            self.set_tags(*id, rest)?;
        }
        Ok(rows.len())
    }

    /// 지금까지 쓴 태그 전체, 많이 쓴 순서.
    pub fn all_tags(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT tags FROM items WHERE tags != ''")?;
        let mut count: HashMap<String, usize> = HashMap::new();
        for stored in stmt.query_map([], |r| r.get::<_, String>(0))? {
            for t in split_tags(&stored?) {
                *count.entry(t).or_default() += 1;
            }
        }
        let mut tags: Vec<_> = count.into_iter().collect();
        tags.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(tags.into_iter().map(|(t, _)| t).collect())
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<ItemView>> {
        self.conn
            .query_row(
                &format!("SELECT {VIEW_COLUMNS} FROM items WHERE id = ?2"),
                params![PREVIEW_CHARS, id],
                view_from_row,
            )
            .optional()
    }

    pub fn payload(&self, id: i64) -> rusqlite::Result<Option<Payload>> {
        self.conn
            .query_row(
                "SELECT kind, text FROM items WHERE id = ?1",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()
            .map(|row| {
                row.map(|(kind, text)| match kind.as_str() {
                    "image" => Payload::Image { png_path: self.image_path(id) },
                    _ => Payload::Text(text.unwrap_or_default()),
                })
            })
    }

    pub fn set_ocr(&self, id: i64, text: &str) -> rusqlite::Result<()> {
        self.conn.execute("UPDATE items SET ocr = ?1 WHERE id = ?2", params![text, id])?;
        Ok(())
    }

    pub fn set_link_title(&self, id: i64, title: &str) -> rusqlite::Result<()> {
        self.conn
            .execute("UPDATE items SET link_title = ?1 WHERE id = ?2", params![title, id])?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// filter: "all" | "text" | "image" | "link" | "pinned"
    /// query: 공백으로 나눈 낱말을 모두 포함하는 항목. "#태그"는 그 태그가 붙은 항목만.
    /// 낱말은 내용·태그·출처 앱 이름·링크 제목·인식한 글자에서 찾는다.
    pub fn list(&self, query: &str, filter: &str, offset: i64) -> rusqlite::Result<Vec<ItemView>> {
        let mut sql = format!("SELECT {VIEW_COLUMNS} FROM items WHERE 1=1");
        let mut args: Vec<Value> = vec![Value::Integer(PREVIEW_CHARS)];
        match filter {
            "text" => sql.push_str(" AND kind = 'text'"),
            "image" => sql.push_str(" AND kind = 'image'"),
            "link" => sql.push_str(" AND kind = 'link'"),
            "pinned" => sql.push_str(" AND pinned = 1"),
            _ => {}
        }
        for word in query.split_whitespace() {
            if let Some(tag) = word.strip_prefix('#').filter(|t| !t.is_empty()) {
                args.push(Value::Text(format!("%,{}%", escape_like(tag))));
                sql.push_str(&format!(" AND tags LIKE ?{} ESCAPE '\\'", args.len()));
            } else {
                args.push(Value::Text(format!("%{}%", escape_like(word))));
                let n = args.len();
                sql.push_str(&format!(
                    " AND (text LIKE ?{n} ESCAPE '\\' OR tags LIKE ?{n} ESCAPE '\\'
                       OR source LIKE ?{n} ESCAPE '\\' OR link_title LIKE ?{n} ESCAPE '\\'
                       OR ocr LIKE ?{n} ESCAPE '\\')"
                ));
            }
        }
        args.push(Value::Integer(PAGE_SIZE));
        args.push(Value::Integer(offset));
        // 고정한 항목이 맨 위, 그 안에서는 최근에 쓴 순서
        sql.push_str(&format!(
            " ORDER BY pinned DESC, used_at DESC LIMIT ?{} OFFSET ?{}",
            args.len() - 1,
            args.len()
        ));

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), view_from_row)?;
        rows.collect()
    }
}
