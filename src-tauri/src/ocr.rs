//! 이미지 글자 인식. 모두 PC 안에서만 돌고 이미지는 밖으로 나가지 않는다.
//! 1순위: PaddleOCR (PP-OCRv5 mobile 검출 + 한국어 인식, ONNX Runtime). 모델은 resources/ocr/.
//! PaddleOCR을 못 쓰면 Windows 내장 OCR(Windows.Media.Ocr)로 대신한다.

use std::path::Path;

/// models: det.onnx, rec.onnx, dict.txt 가 있는 폴더
pub fn recognize(models: &Path, png_path: &Path) -> Result<String, String> {
    let img = image::open(png_path)
        .map_err(|e| format!("이미지를 열 수 없습니다: {e}"))?
        .to_rgb8();
    paddle::recognize(models, &img).or_else(|e| {
        eprintln!("PaddleOCR을 쓰지 못해 Windows OCR로 대신합니다: {e}");
        windows_ocr(png_path).map_err(|we| format!("{e} / {we}"))
    })
}

mod paddle {
    use image::imageops::{self, FilterType};
    use image::RgbImage;
    use ort::session::Session;
    use ort::value::Tensor;
    use std::collections::VecDeque;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;

    // 아래 값들은 모델과 함께 온 inference.yml 설정을 따른다
    const DET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
    const DET_STD: [f32; 3] = [0.229, 0.224, 0.225];
    const DET_THRESH: f32 = 0.3; // 글자일 확률이 이보다 높은 점
    const BOX_THRESH: f32 = 0.6; // 상자 안 평균 확률이 이보다 낮으면 버림
    const UNCLIP_RATIO: f32 = 1.5; // 검출 영역은 글자보다 좁게 나오므로 이만큼 넓힌다
    const REC_HEIGHT: u32 = 48;
    const DROP_SCORE: f32 = 0.5; // 인식 확신이 이보다 낮은 줄은 버림

    struct Models {
        _env: ort::environment::Environment,
        det: Session,
        rec: Session,
        chars: Vec<String>,
    }

    /// 쓸 때 읽어 두고, 한동안 안 쓰면 놓는다 (모델 읽기에 0.1~0.3초).
    /// 계속 들고 있으면 큰 이미지를 인식할 때 늘어난 작업 메모리(수백 MB)까지 남는다.
    static MODELS: Mutex<Option<Models>> = Mutex::new(None);
    /// 마지막 인식 번호. 놓기 전에 그 사이 또 쓴 적이 있는지 본다
    static LAST_USE: AtomicU64 = AtomicU64::new(0);
    const KEEP: Duration = Duration::from_secs(60);

    fn load(dir: &Path) -> Result<Models, String> {
        let err = |e: ort::Error| e.to_string();
        let env = ort::init().with_name("copymem").build().map_err(err)?;
        let det = Session::builder(&env)
            .map_err(err)?
            .commit_from_file(dir.join("det.onnx"))
            .map_err(err)?;
        let rec = Session::builder(&env)
            .map_err(err)?
            .commit_from_file(dir.join("rec.onnx"))
            .map_err(err)?;
        let dict = std::fs::read_to_string(dir.join("dict.txt")).map_err(|e| format!("글자 목록을 읽을 수 없습니다: {e}"))?;
        let chars = dict.lines().map(String::from).collect();
        Ok(Models { _env: env, det, rec, chars })
    }

    pub fn recognize(dir: &Path, img: &RgbImage) -> Result<String, String> {
        let result = run(dir, img);
        let stamp = LAST_USE.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(KEEP);
            if LAST_USE.load(Ordering::SeqCst) == stamp {
                *MODELS.lock().unwrap() = None;
            }
        });
        result
    }

    fn run(dir: &Path, img: &RgbImage) -> Result<String, String> {
        let mut guard = MODELS.lock().unwrap();
        if guard.is_none() {
            *guard = Some(load(dir)?);
        }
        let m = guard.as_mut().unwrap();
        let mut found = Vec::new();
        for r in detect(&mut m.det, img)? {
            let crop = imageops::crop_imm(img, r.x, r.y, r.w, r.h).to_image();
            if let Some(text) = read_line(&mut m.rec, &m.chars, &crop)? {
                found.push((r, text));
            }
        }
        Ok(join_lines(found))
    }

    #[derive(Clone, Copy)]
    struct Rect {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    }

    /// BGR 순서, CHW 배열로 바꾼다. norm은 채널별 (값 0~1) → 입력값
    fn to_chw(img: &RgbImage, norm: impl Fn(usize, f32) -> f32) -> Vec<f32> {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let mut data = vec![0f32; 3 * w * h];
        for (x, y, p) in img.enumerate_pixels() {
            let bgr = [p[2], p[1], p[0]];
            for c in 0..3 {
                data[c * w * h + y as usize * w + x as usize] = norm(c, bgr[c] as f32 / 255.0);
            }
        }
        data
    }

    /// 글자 줄이 있는 곳의 상자들 (원본 이미지 좌표)
    fn detect(det: &mut Session, img: &RgbImage) -> Result<Vec<Rect>, String> {
        let err = |e: ort::Error| e.to_string();
        let (w0, h0) = img.dimensions();
        let long = w0.max(h0) as f32;
        // 작은 이미지는 키워서 작은 글자도 찾고, 아주 큰 이미지는 줄인다. 크기는 32의 배수여야 한다
        let scale = if long < 960.0 { 960.0 / long } else if long > 3200.0 { 3200.0 / long } else { 1.0 };
        let round32 = |v: f32| ((v / 32.0).round() as u32).max(1) * 32;
        let (w, h) = (round32(w0 as f32 * scale), round32(h0 as f32 * scale));
        let resized = imageops::resize(img, w, h, FilterType::Triangle);
        let data = to_chw(&resized, |c, v| (v - DET_MEAN[c]) / DET_STD[c]);
        let input = Tensor::from_array(([1usize, 3, h as usize, w as usize], data)).map_err(err)?;
        let outputs = det.run(ort::inputs![input]).map_err(err)?;
        let (shape, prob) = outputs[0].try_extract_tensor::<f32>().map_err(err)?;
        let (pw, ph) = (shape[3] as usize, shape[2] as usize);

        // 확률 지도에서 붙어 있는 점들을 하나의 상자로 묶는다
        // 한계: 기울어진 글자도 똑바른 상자로 자른다. 비스듬한 사진 글자가 많으면 회전 상자(minAreaRect)로
        let (sx, sy) = (w0 as f32 / pw as f32, h0 as f32 / ph as f32);
        let mut seen = vec![false; pw * ph];
        let mut rects = Vec::new();
        let mut queue = VecDeque::new();
        for start in 0..pw * ph {
            if seen[start] || prob[start] <= DET_THRESH {
                continue;
            }
            seen[start] = true;
            queue.push_back(start);
            let (mut x0, mut y0, mut x1, mut y1) = (pw, ph, 0, 0);
            let (mut sum, mut count) = (0f32, 0usize);
            while let Some(i) = queue.pop_front() {
                let (x, y) = (i % pw, i / pw);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                sum += prob[i];
                count += 1;
                let mut visit = |j: usize| {
                    if !seen[j] && prob[j] > DET_THRESH {
                        seen[j] = true;
                        queue.push_back(j);
                    }
                };
                if x > 0 { visit(i - 1); }
                if x + 1 < pw { visit(i + 1); }
                if y > 0 { visit(i - pw); }
                if y + 1 < ph { visit(i + pw); }
            }
            let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
            if bw < 3.0 || bh < 3.0 || sum / (count as f32) < BOX_THRESH {
                continue;
            }
            // DB 후처리의 unclip: 넓이×비율/둘레 만큼 바깥으로 넓힌다
            let d = bw * bh * UNCLIP_RATIO / (2.0 * (bw + bh));
            let left = ((x0 as f32 - d) * sx).max(0.0);
            let top = ((y0 as f32 - d) * sy).max(0.0);
            let right = ((x1 as f32 + 1.0 + d) * sx).min(w0 as f32);
            let bottom = ((y1 as f32 + 1.0 + d) * sy).min(h0 as f32);
            if right - left >= 2.0 && bottom - top >= 2.0 {
                rects.push(Rect {
                    x: left as u32,
                    y: top as u32,
                    w: (right - left) as u32,
                    h: (bottom - top) as u32,
                });
            }
        }
        Ok(rects)
    }

    /// 한 줄 이미지를 글자로. 확신이 낮으면 None
    fn read_line(rec: &mut Session, chars: &[String], crop: &RgbImage) -> Result<Option<String>, String> {
        let err = |e: ort::Error| e.to_string();
        let (cw, ch) = crop.dimensions();
        if cw == 0 || ch == 0 {
            return Ok(None);
        }
        let w = ((cw as f32 * REC_HEIGHT as f32 / ch as f32).ceil() as u32).clamp(8, 3200);
        let resized = imageops::resize(crop, w, REC_HEIGHT, FilterType::Triangle);
        let data = to_chw(&resized, |_, v| (v - 0.5) / 0.5);
        let input = Tensor::from_array(([1usize, 3, REC_HEIGHT as usize, w as usize], data)).map_err(err)?;
        let outputs = rec.run(ort::inputs![input]).map_err(err)?;
        let (shape, probs) = outputs[0].try_extract_tensor::<f32>().map_err(err)?;
        let (steps, classes) = (shape[1] as usize, shape[2] as usize);

        // CTC: 칸마다 가장 그럴듯한 글자를 고르고, 0(빈칸)과 바로 앞과 같은 글자는 건너뛴다.
        // 글자 목록 다음 번호는 공백이다.
        let (mut text, mut scores, mut prev) = (String::new(), Vec::new(), 0usize);
        for t in 0..steps {
            let row = &probs[t * classes..(t + 1) * classes];
            let (idx, &p) = row.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
            if idx != 0 && idx != prev {
                match chars.get(idx - 1) {
                    Some(c) => text.push_str(c),
                    None => text.push(' '),
                }
                scores.push(p);
            }
            prev = idx;
        }
        let score = scores.iter().sum::<f32>() / scores.len().max(1) as f32;
        let text = text.trim().to_string();
        Ok((!text.is_empty() && score >= DROP_SCORE).then_some(text))
    }

    /// 위에서 아래로, 같은 줄(세로로 절반 이상 겹침)은 왼쪽부터 띄어 써서 잇는다.
    /// 같은 높이라도 멀리 떨어진 글자(다른 칸·사이드바)는 다른 줄로 나눈다.
    fn join_lines(mut found: Vec<(Rect, String)>) -> String {
        found.sort_by_key(|(r, _)| r.y);
        let mut lines: Vec<(u32, u32, Vec<Rect>, Vec<String>)> = Vec::new(); // (top, bottom, 상자들, 글자들)
        for (r, text) in found {
            let (top, bottom) = (r.y, r.y + r.h);
            let same = lines.iter_mut().rev().find(|(t, b, _, _)| {
                let overlap = bottom.min(*b).saturating_sub(top.max(*t));
                overlap * 2 >= r.h.min(b - t)
            });
            match same {
                Some((t, b, rects, texts)) => {
                    (*t, *b) = ((*t).min(top), (*b).max(bottom));
                    rects.push(r);
                    texts.push(text);
                }
                None => lines.push((top, bottom, vec![r], vec![text])),
            }
        }
        let mut out = Vec::new();
        for (top, bottom, rects, texts) in lines {
            let mut words: Vec<(Rect, String)> = rects.into_iter().zip(texts).collect();
            words.sort_by_key(|(r, _)| r.x);
            let max_gap = (bottom - top) * 2;
            let mut line = String::new();
            let mut right = None;
            for (r, text) in words {
                match right {
                    Some(prev) if r.x > prev + max_gap => out.push(std::mem::take(&mut line)),
                    Some(_) => line.push(' '),
                    None => {}
                }
                line.push_str(&text);
                right = Some(r.x + r.w);
            }
            out.push(line);
        }
        out.join("\n")
    }
}

#[cfg(windows)]
fn windows_ocr(png_path: &Path) -> Result<String, String> {
    use image::imageops::FilterType;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;

    let fail = |e: windows::core::Error| format!("글자를 인식하지 못했습니다: {}", e.message());

    let mut img = image::open(png_path)
        .map_err(|e| format!("이미지를 열 수 없습니다: {e}"))?
        .to_rgba8();
    // 엔진이 받는 최대 크기(보통 10000px)보다 크면 줄인다
    let max = OcrEngine::MaxImageDimension().map_err(fail)?;
    if img.width() > max || img.height() > max {
        img = image::DynamicImage::ImageRgba8(img).resize(max, max, FilterType::Triangle).to_rgba8();
    }
    let (w, h) = img.dimensions();
    let mut bgra = img.into_raw();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2); // RGBA → BGRA
    }

    let buffer = CryptographicBuffer::CreateFromByteArray(&bgra).map_err(fail)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32)
        .map_err(fail)?;
    // Windows 언어 설정 순서대로 고른다 (한국어 PC면 한국어 엔진, 영어도 함께 읽음)
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|_| "Windows에 글자 인식 언어가 설치되어 있지 않습니다".to_string())?;
    let result = engine.RecognizeAsync(&bitmap).map_err(fail)?.get().map_err(fail)?;
    let lines: Vec<String> = result
        .Lines()
        .map_err(fail)?
        .into_iter()
        .filter_map(|line| line.Text().ok())
        .map(|t| t.to_string())
        .collect();
    Ok(lines.join("\n"))
}

#[cfg(not(windows))]
fn windows_ocr(_: &Path) -> Result<String, String> {
    Err("대신 쓸 OCR이 없습니다".into())
}

#[cfg(test)]
mod tests {
    /// 글자가 들어 있는 PNG로 확인한다 (PaddleOCR 결과와 Windows OCR 결과를 나란히 출력):
    /// COPYMEM_OCR_SAMPLE=<png 경로> cargo test ocr -- --ignored --nocapture
    #[test]
    #[ignore]
    fn recognizes_sample() {
        let path = std::env::var("COPYMEM_OCR_SAMPLE").expect("COPYMEM_OCR_SAMPLE에 PNG 경로를 넣어 주세요");
        let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/ocr");
        let img = image::open(&path).unwrap().to_rgb8();
        let started = std::time::Instant::now();
        let text = super::paddle::recognize(&models, &img).unwrap();
        println!("[PaddleOCR {:?}]\n{text}", started.elapsed());
        println!("[Windows OCR]\n{}", super::windows_ocr(path.as_ref()).unwrap_or_default());
        assert!(!text.trim().is_empty());
    }
}
