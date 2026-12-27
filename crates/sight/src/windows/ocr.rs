//! Text, with the reader that comes with Windows.

use crate::{Frame, Rect, TextLine};
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

fn engine() -> windows::core::Result<OcrEngine> {
    let en = Language::CreateLanguage(&HSTRING::from("en-US"))?;
    if OcrEngine::IsLanguageSupported(&en)? {
        OcrEngine::TryCreateFromLanguage(&en)
    } else {
        // Any language with Latin letters reads English well enough; words are matched to the game's own list after.
        OcrEngine::TryCreateFromUserProfileLanguages()
    }
}

/// The longest side of a picture it takes.
pub fn most() -> usize {
    OcrEngine::MaxImageDimension().unwrap_or(2600).max(1) as usize
}

/// The text in a picture, as it is.
pub fn text(img: &Frame) -> Result<Vec<TextLine>, String> {
    let work = || -> windows::core::Result<Vec<TextLine>> {
        let bmp = SoftwareBitmap::CreateWithAlpha(BitmapPixelFormat::Bgra8, img.w as i32, img.h as i32, BitmapAlphaMode::Premultiplied)?;
        let mut bgra = img.rgba.clone();
        for p in bgra.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bgra)?;
        bmp.CopyFromBuffer(&writer.DetachBuffer()?)?;
        let found = engine()?.RecognizeAsync(&bmp)?.get()?;
        let mut out = Vec::new();
        for line in found.Lines()? {
            let mut at: Option<Rect> = None;
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                let r = Rect::new(r.X as i32, r.Y as i32, r.Width.ceil() as i32, r.Height.ceil() as i32);
                at = Some(at.map_or(r, |a| a.union(&r)));
            }
            out.push(TextLine { text: line.Text()?.to_string(), at: at.unwrap_or_default() });
        }
        Ok(out)
    };
    work().map_err(|e| format!("Windows couldn't read the text: {}", e.message()))
}
