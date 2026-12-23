//! Subtitle files, which come with torrents
#![no_main]

#[allow(dead_code)]
#[path = "../../src/subtitles.rs"]
mod subtitles;

use subtitles::Format;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| {
    let text = subtitles::decode(bytes);
    for format in [Format::Srt, Format::Vtt, Format::Ass] {
        let doc = subtitles::parse(format, &text);
        // As the translator gives them back: the same units, or fewer, or empty
        let same: Vec<Vec<String>> = doc.cues.iter().map(|c| c.units.clone()).collect();
        let empty: Vec<Vec<String>> = doc.cues.iter().map(|_| Vec::new()).collect();
        for (translated, rtl, bilingual) in [
            (&same, false, false),
            (&same, true, true),
            (&empty, true, false),
        ] {
            doc.render(translated, rtl, bilingual);
        }
        doc.preview(5);
    }
});
