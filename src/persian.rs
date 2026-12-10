use unicode_bidi::BidiInfo;

/// Shapes Persian/Arabic characters to Unicode Presentation Forms and reorders
/// mixed RTL/LTR runs visually using byte-indexed BiDi levels so `egui` renders
/// connected Persian text with intact LTR words, URLs, IP addresses, and numbers.
pub fn fa(input: &str) -> String {
    if !contains_arabic_or_rtl(input) {
        return input.to_string();
    }

    input
        .split('\n')
        .map(shape_and_reorder_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn contains_arabic_or_rtl(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
    })
}

fn shape_and_reorder_line(line: &str) -> String {
    if line.is_empty() || !contains_arabic_or_rtl(line) {
        return line.to_string();
    }

    let shaped = shape_arabic_persian(line);
    // Force RTL base paragraph level when the line contains Persian/Arabic letters
    // so mixed lines starting with numbers/English (e.g. "23 خطا") still align RTL cleanly.
    let bidi = BidiInfo::new(&shaped, Some(unicode_bidi::Level::rtl()));
    let Some(para) = bidi.paragraphs.first() else {
        return shaped;
    };

    let (levels, runs) = bidi.visual_runs(para, para.range.clone());
    let mut out = String::with_capacity(shaped.len());

    for run in runs {
        // `levels` returned by `visual_runs` is indexed by byte offset in `shaped`, NOT run index!
        let level = levels.get(run.start).copied().unwrap_or(para.level);
        let slice = &shaped[run];
        if level.is_rtl() {
            for ch in slice.chars().rev() {
                out.push(mirror_char(ch));
            }
        } else {
            out.push_str(slice);
        }
    }

    out
}

fn mirror_char(ch: char) -> char {
    match ch {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => ch,
    }
}

#[derive(Clone, Copy)]
struct Forms {
    isolated: char,
    final_form: char,
    initial: Option<char>,
    medial: Option<char>,
}

fn letter_forms(ch: char) -> Option<Forms> {
    let f = match ch {
        '\u{0621}' => Forms { isolated: '\u{FE80}', final_form: '\u{FE80}', initial: None, medial: None }, // ء
        '\u{0622}' => Forms { isolated: '\u{FE81}', final_form: '\u{FE82}', initial: None, medial: None }, // آ
        '\u{0623}' => Forms { isolated: '\u{FE83}', final_form: '\u{FE84}', initial: None, medial: None }, // أ
        '\u{0624}' => Forms { isolated: '\u{FE85}', final_form: '\u{FE86}', initial: None, medial: None }, // ؤ
        '\u{0625}' => Forms { isolated: '\u{FE87}', final_form: '\u{FE88}', initial: None, medial: None }, // إ
        '\u{0626}' => Forms { isolated: '\u{FE89}', final_form: '\u{FE8A}', initial: Some('\u{FE8B}'), medial: Some('\u{FE8C}') }, // ئ
        '\u{0627}' => Forms { isolated: '\u{FE8D}', final_form: '\u{FE8E}', initial: None, medial: None }, // ا
        '\u{0628}' => Forms { isolated: '\u{FE8F}', final_form: '\u{FE90}', initial: Some('\u{FE91}'), medial: Some('\u{FE92}') }, // ب
        '\u{0629}' => Forms { isolated: '\u{FE93}', final_form: '\u{FE94}', initial: None, medial: None }, // ة
        '\u{062A}' => Forms { isolated: '\u{FE95}', final_form: '\u{FE96}', initial: Some('\u{FE97}'), medial: Some('\u{FE98}') }, // ت
        '\u{062B}' => Forms { isolated: '\u{FE99}', final_form: '\u{FE9A}', initial: Some('\u{FE9B}'), medial: Some('\u{FE9C}') }, // ث
        '\u{062C}' => Forms { isolated: '\u{FE9D}', final_form: '\u{FE9E}', initial: Some('\u{FE9F}'), medial: Some('\u{FEA0}') }, // ج
        '\u{062D}' => Forms { isolated: '\u{FEA1}', final_form: '\u{FEA2}', initial: Some('\u{FEA3}'), medial: Some('\u{FEA4}') }, // ح
        '\u{062E}' => Forms { isolated: '\u{FEA5}', final_form: '\u{FEA6}', initial: Some('\u{FEA7}'), medial: Some('\u{FEA8}') }, // خ
        '\u{062F}' => Forms { isolated: '\u{FEA9}', final_form: '\u{FEAA}', initial: None, medial: None }, // د
        '\u{0630}' => Forms { isolated: '\u{FEAB}', final_form: '\u{FEAC}', initial: None, medial: None }, // ذ
        '\u{0631}' => Forms { isolated: '\u{FEAD}', final_form: '\u{FEAE}', initial: None, medial: None }, // ر
        '\u{0632}' => Forms { isolated: '\u{FEAF}', final_form: '\u{FEB0}', initial: None, medial: None }, // ز
        '\u{0633}' => Forms { isolated: '\u{FEB1}', final_form: '\u{FEB2}', initial: Some('\u{FEB3}'), medial: Some('\u{FEB4}') }, // س
        '\u{0634}' => Forms { isolated: '\u{FEB5}', final_form: '\u{FEB6}', initial: Some('\u{FEB7}'), medial: Some('\u{FEB8}') }, // ش
        '\u{0635}' => Forms { isolated: '\u{FEB9}', final_form: '\u{FEBA}', initial: Some('\u{FEBB}'), medial: Some('\u{FEBC}') }, // ص
        '\u{0636}' => Forms { isolated: '\u{FEBD}', final_form: '\u{FEBE}', initial: Some('\u{FEBF}'), medial: Some('\u{FEC0}') }, // ض
        '\u{0637}' => Forms { isolated: '\u{FEC1}', final_form: '\u{FEC2}', initial: Some('\u{FEC3}'), medial: Some('\u{FEC4}') }, // ط
        '\u{0638}' => Forms { isolated: '\u{FEC5}', final_form: '\u{FEC6}', initial: Some('\u{FEC7}'), medial: Some('\u{FEC8}') }, // ظ
        '\u{0639}' => Forms { isolated: '\u{FEC9}', final_form: '\u{FECA}', initial: Some('\u{FECB}'), medial: Some('\u{FECC}') }, // ع
        '\u{063A}' => Forms { isolated: '\u{FECD}', final_form: '\u{FECE}', initial: Some('\u{FECF}'), medial: Some('\u{FED0}') }, // غ
        '\u{0641}' => Forms { isolated: '\u{FED1}', final_form: '\u{FED2}', initial: Some('\u{FED3}'), medial: Some('\u{FED4}') }, // ف
        '\u{0642}' => Forms { isolated: '\u{FED5}', final_form: '\u{FED6}', initial: Some('\u{FED7}'), medial: Some('\u{FED8}') }, // ق
        '\u{0643}' => Forms { isolated: '\u{FED9}', final_form: '\u{FEDA}', initial: Some('\u{FEDB}'), medial: Some('\u{FEDC}') }, // ك
        '\u{0644}' => Forms { isolated: '\u{FEDD}', final_form: '\u{FEDE}', initial: Some('\u{FEDF}'), medial: Some('\u{FEE0}') }, // ل
        '\u{0645}' => Forms { isolated: '\u{FEE1}', final_form: '\u{FEE2}', initial: Some('\u{FEE3}'), medial: Some('\u{FEE4}') }, // م
        '\u{0646}' => Forms { isolated: '\u{FEE5}', final_form: '\u{FEE6}', initial: Some('\u{FEE7}'), medial: Some('\u{FEE8}') }, // ن
        '\u{0647}' => Forms { isolated: '\u{FEE9}', final_form: '\u{FEEA}', initial: Some('\u{FEEB}'), medial: Some('\u{FEEC}') }, // ه
        '\u{0648}' => Forms { isolated: '\u{FEED}', final_form: '\u{FEEE}', initial: None, medial: None }, // و
        '\u{0649}' => Forms { isolated: '\u{FEEF}', final_form: '\u{FEF0}', initial: None, medial: None }, // ى
        '\u{064A}' => Forms { isolated: '\u{FEF1}', final_form: '\u{FEF2}', initial: Some('\u{FEF3}'), medial: Some('\u{FEF4}') }, // ي
        // Persian letters
        '\u{067E}' => Forms { isolated: '\u{FB56}', final_form: '\u{FB57}', initial: Some('\u{FB58}'), medial: Some('\u{FB59}') }, // پ
        '\u{0686}' => Forms { isolated: '\u{FB7A}', final_form: '\u{FB7B}', initial: Some('\u{FB7C}'), medial: Some('\u{FB7D}') }, // چ
        '\u{0698}' => Forms { isolated: '\u{FB8A}', final_form: '\u{FB8B}', initial: None, medial: None }, // ژ
        '\u{06A9}' => Forms { isolated: '\u{FB8E}', final_form: '\u{FB8F}', initial: Some('\u{FB90}'), medial: Some('\u{FB91}') }, // ک
        '\u{06AF}' => Forms { isolated: '\u{FB92}', final_form: '\u{FB93}', initial: Some('\u{FB94}'), medial: Some('\u{FB95}') }, // گ
        '\u{06CC}' => Forms { isolated: '\u{FBFC}', final_form: '\u{FBFD}', initial: Some('\u{FBFE}'), medial: Some('\u{FBFF}') }, // ی
        '\u{06C0}' => Forms { isolated: '\u{06C0}', final_form: '\u{FBA5}', initial: None, medial: None }, // ۀ (Samim.ttf lacks U+FBA4)
        _ => return None,
    };
    Some(f)
}

fn is_transparent(ch: char) -> bool {
    matches!(ch as u32, 0x064B..=0x065F | 0x0670)
}

fn connects_to_next(ch: char) -> bool {
    if ch == '\u{0640}' {
        return true;
    }
    letter_forms(ch).is_some_and(|f| f.initial.is_some())
}

fn connects_to_prev(ch: char) -> bool {
    if ch == '\u{0640}' {
        return true;
    }
    letter_forms(ch).is_some_and(|f| f.isolated != f.final_form)
}

fn lam_alef_ligature(alef: char, prev_connects: bool) -> Option<char> {
    match alef {
        '\u{0622}' => Some(if prev_connects { '\u{FEF6}' } else { '\u{FEF5}' }),
        '\u{0623}' => Some(if prev_connects { '\u{FEF8}' } else { '\u{FEF7}' }),
        '\u{0625}' => Some(if prev_connects { '\u{FEFA}' } else { '\u{FEF9}' }),
        '\u{0627}' => Some(if prev_connects { '\u{FEFC}' } else { '\u{FEFB}' }),
        _ => None,
    }
}

fn shape_arabic_persian(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if ch == '\u{200C}' {
            i += 1;
            continue;
        }

        if is_transparent(ch) {
            out.push(ch);
            i += 1;
            continue;
        }

        let Some(forms) = letter_forms(ch) else {
            out.push(ch);
            i += 1;
            continue;
        };

        let mut prev_idx = i;
        let mut prev_connects = false;
        while prev_idx > 0 {
            prev_idx -= 1;
            let pc = chars[prev_idx];
            if is_transparent(pc) {
                continue;
            }
            if pc == '\u{200C}' {
                prev_connects = false;
                break;
            }
            prev_connects = connects_to_next(pc);
            break;
        }

        if ch == '\u{0644}' {
            let mut next_idx = i + 1;
            while next_idx < chars.len() && is_transparent(chars[next_idx]) {
                next_idx += 1;
            }
            if next_idx < chars.len() {
                if let Some(lig) = lam_alef_ligature(chars[next_idx], prev_connects) {
                    out.push(lig);
                    i = next_idx + 1;
                    continue;
                }
            }
        }

        let mut next_idx = i + 1;
        let mut next_connects = false;
        while next_idx < chars.len() {
            let nc = chars[next_idx];
            if is_transparent(nc) {
                next_idx += 1;
                continue;
            }
            if nc == '\u{200C}' {
                next_connects = false;
                break;
            }
            next_connects = connects_to_prev(nc);
            break;
        }

        let shaped_ch = match (prev_connects, next_connects) {
            (true, true) => forms.medial.unwrap_or(forms.final_form),
            (true, false) => forms.final_form,
            (false, true) => forms.initial.unwrap_or(forms.isolated),
            (false, false) => forms.isolated,
        };

        out.push(shaped_ch);
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::fa;

    #[test]
    fn preserves_ltr_words_ips_and_numbers_inside_persian() {
        let s1 = fa("هسته xray.exe بلافاصله بسته شد (کد خروج: 23)");
        assert!(s1.contains("xray.exe"), "got: {s1}");
        assert!(s1.contains("23"), "got: {s1}");
        assert!(!s1.contains("exe.xray"), "got: {s1}");
        assert!(!s1.contains("32"), "got: {s1}");

        let s2 = fa("پراکسی سیستم ویندوز (127.0.0.1:10809)");
        assert!(s2.contains("(127.0.0.1:10809)"), "got: {s2}");

        let s3 = fa("دور زدن سایت‌های ایرانی (Bypass Iran)");
        assert!(s3.contains("(Bypass Iran)"), "got: {s3}");
    }

    #[test]
    fn keeps_pure_ascii_unchanged() {
        assert_eq!(fa("VLESS · cnam2.avngshop.ir:443"), "VLESS · cnam2.avngshop.ir:443");
    }
}
