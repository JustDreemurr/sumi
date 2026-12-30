use crate::chain::Size2D;
use crate::render::{Readback, Renderer};
use chrono::Local;
use image::ImageEncoder;
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

#[derive(Default)]
pub(super) struct Screenshots {
    pending: VecDeque<(Readback, PathBuf, String)>,
    writer: Option<JoinHandle<Result<String, String>>>,
}

impl Screenshots {
    pub fn take(
        &mut self, renderer: &Renderer, directory: &str, template: &str,
        process: &str, title: &str,
    ) -> Result<(), String> {
        if self.pending.len() + usize::from(self.writer.is_some()) >= 3 {
            return Err("正在保存截图，请稍后再试".into());
        }
        let dir = if directory.trim().is_empty() {
            dirs::picture_dir().or_else(|| dirs::home_dir().map(|h| h.join("Pictures")))
                .ok_or("找不到系统图片目录，请指定截图目录")?.join("Screenshots")
        } else {
            PathBuf::from(directory)
        };
        let name = filename(template, process, title)?;
        let read = unsafe { renderer.begin_screenshot()? };
        self.pending.push_back((read, dir, name));
        Ok(())
    }

    /// Serialize PNG writes so that suffixes follow the order of key presses.
    /// The normal event loop never waits on an encoder or a GPU fence.
    pub fn poll(&mut self, renderer: &Renderer, closing: bool) -> Option<Result<String, String>> {
        loop {
            if let Some(writer) = &self.writer {
                if !closing && !writer.is_finished() {
                    return None;
                }
                return Some(self.writer.take().unwrap().join()
                    .unwrap_or_else(|_| Err("截图编码线程意外退出".into())));
            }
            let (read, _, _) = self.pending.front()?;
            let result = unsafe { renderer.poll_screenshot(read, closing) }?;
            let (_, dir, name) = self.pending.pop_front().unwrap();
            let (size, pixels) = match result {
                Ok(data) => data,
                Err(err) => return Some(Err(err)),
            };
            match thread::Builder::new().name("sumi-png".into())
                .spawn(move || write_png(&dir, &name, size, &pixels))
            {
                Ok(worker) => self.writer = Some(worker),
                Err(err) => return Some(Err(err.to_string())),
            }
        }
    }
}

fn filename(template: &str, process: &str, title: &str) -> Result<String, String> {
    let mut text = if template.trim().is_empty() { "%PN:20%" } else { template.trim() };
    let now = Local::now();
    let mut name = String::new();
    while !text.is_empty() {
        if let Some(rest) = text.strip_prefix(r"\%") {
            name.push('%');
            text = rest;
        } else if let Some(rest) = text.strip_prefix('%') {
            let (token, tail) = rest.split_once('%').ok_or("文件名模板中缺少 %")?;
            text = tail;
            let format = match token {
                "Y" => "%Y", "y" => "%y", "m" => "%m", "D" => "%d",
                "H" => "%H", "M" => "%M", "S" => "%S", "MS" => "%3f",
                _ => {
                    let (kind, limit) = if let Some((key, digits)) = token.split_once(':') {
                        let n = digits.parse::<usize>().ok().filter(|&n| n > 0)
                            .ok_or("文件名模板中的长度无效")?;
                        (key, n)
                    } else {
                        (token, usize::MAX)
                    };
                    let value = match kind {
                        "PN" => process,
                        "WT" => title,
                        _ => return Err("文件名模板包含未知占位符".into()),
                    };
                    let value = if value.trim().is_empty() { "Sumi" } else { value.trim() };
                    name.extend(value.chars().take(limit).map(|c| if forbidden(c) { '_' } else { c }));
                    continue;
                }
            };
            name.push_str(&now.format(format).to_string());
        } else {
            let ch = text.chars().next().unwrap();
            if forbidden(ch) {
                return Err("文件名不能包含路径或特殊字符".into());
            }
            name.push(ch);
            text = &text[ch.len_utf8()..];
        }
    }
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        return Err("截图文件名不能为空".into());
    }
    // Reserve bytes for extension and collision suffixes on common Linux filesystems.
    Ok(name.chars().scan(0usize, |n, ch| {
        *n += ch.len_utf8();
        (*n <= 220).then_some(ch)
    }).collect())
}

fn forbidden(ch: char) -> bool {
    ch.is_control() || r#"<>:"/\|?*"#.contains(ch)
}

fn write_png(dir: &Path, name: &str, size: Size2D, rgb: &[u8]) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("无法创建截图目录 · {e}"))?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| format!("无法写入截图目录 · {e}"))?;
    image::codecs::png::PngEncoder::new(file.as_file_mut())
        .write_image(rgb, size.width, size.height, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("PNG 编码失败 · {e}"))?;
    for n in 1u32.. {
        let filename = if n == 1 { format!("{name}.png") } else { format!("{name} ({n}).png") };
        match file.persist_noclobber(dir.join(&filename)) {
            Ok(_) => return Ok(filename),
            Err(err) if err.error.kind() == ErrorKind::AlreadyExists => file = err.file,
            Err(err) => return Err(format!("无法保存截图 · {}", err.error)),
        }
    }
    Err("截图文件名已用尽".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_unicode_aware_and_cannot_create_subdirectories() {
        assert_eq!(filename("%PN:2%-%WT%", "映窗测试", "A/B").unwrap(), "映窗-A_B");
        assert_eq!(filename("", "", "").unwrap(), "Sumi");
        assert_eq!(filename("%Y%%m%%D%-%H%%M%%S%-%MS%", "", "").unwrap().len(), 19);
        for bad in ["../escape", "%PN:0%", "%oops%", "..", "abc%"] {
            assert!(filename(bad, "", "").is_err());
        }
    }

    #[test]
    fn png_keeps_odd_width_row_order_and_does_not_overwrite() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("Screenshots");
        let size = Size2D::new(1, 2);
        let rgb = [255, 0, 0, 0, 0, 255];
        assert_eq!(write_png(&dir, "test", size, &rgb).unwrap(), "test.png");
        assert_eq!(write_png(&dir, "test", size, &[0; 6]).unwrap(), "test (2).png");
        assert_eq!(image::open(dir.join("test.png")).unwrap().into_rgb8().into_raw(), rgb);
    }
}
