//! Bộ máy gõ tiếng Việt: Telex và VNI, xuất Unicode dựng sẵn.
//!
//! Cách làm: giữ lại các phím thô (raw) của từ đang gõ, mỗi lần có phím mới thì
//! tính lại toàn bộ từ từ đầu, rồi so với chữ đang hiển thị để biết cần xoá bao
//! nhiêu ký tự và gõ thêm gì. Cách này đơn giản và không bị lệch trạng thái.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMethod {
    Telex,
    Vni,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub method: InputMethod,
    /// Từ không hợp chính tả tiếng Việt thì trả lại phím gốc (gõ tiếng Anh dễ hơn).
    pub spell_check: bool,
    /// Bỏ dấu kiểu mới: hoà, thuý thay vì hòa, thúy.
    pub modern_tone: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { method: InputMethod::Telex, spell_check: true, modern_tone: false }
    }
}

/// Kết quả xử lý một phím.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Để phím đi qua bình thường.
    Pass,
    /// Nuốt phím, xoá `backspaces` ký tự rồi gõ `text`.
    Replace { backspaces: usize, text: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    None,
    Hat,   // â ê ô
    Breve, // ă
    Horn,  // ơ ư
}

#[derive(Clone, Copy, Debug)]
struct Letter {
    base: char,
    upper: bool,
    mark: Mark,
    stroke: bool,  // đ
    from_w: bool, // ư sinh ra từ phím w đứng riêng (Telex)
}

impl Letter {
    fn plain(c: char) -> Self {
        Letter {
            base: c.to_ascii_lowercase(),
            upper: c.is_ascii_uppercase(),
            mark: Mark::None,
            stroke: false,
            from_w: false,
        }
    }
    fn is_vowel(&self) -> bool {
        is_vowel(self.base)
    }
}

fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// Bảng nguyên âm: (gốc, dấu mũ/móc, các dạng theo thanh: không, sắc, huyền, hỏi, ngã, nặng).
const VOWELS: [(char, Mark, &str); 12] = [
    ('a', Mark::None, "aáàảãạ"),
    ('a', Mark::Breve, "ăắằẳẵặ"),
    ('a', Mark::Hat, "âấầẩẫậ"),
    ('e', Mark::None, "eéèẻẽẹ"),
    ('e', Mark::Hat, "êếềểễệ"),
    ('i', Mark::None, "iíìỉĩị"),
    ('o', Mark::None, "oóòỏõọ"),
    ('o', Mark::Hat, "ôốồổỗộ"),
    ('o', Mark::Horn, "ơớờởỡợ"),
    ('u', Mark::None, "uúùủũụ"),
    ('u', Mark::Horn, "ưứừửữự"),
    ('y', Mark::None, "yýỳỷỹỵ"),
];

fn compose(base: char, mark: Mark, tone: u8) -> Option<char> {
    VOWELS
        .iter()
        .find(|(b, m, _)| *b == base && *m == mark)
        .and_then(|(_, _, s)| s.chars().nth(tone as usize))
}

fn decompose(c: char) -> Option<(char, Mark, u8)> {
    for (b, m, s) in VOWELS.iter() {
        if let Some(t) = s.chars().position(|x| x == c) {
            return Some((*b, *m, t as u8));
        }
    }
    None
}

const INITIALS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh",
    "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];

const FINALS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// Các cụm nguyên âm hợp lệ. Có thêm vài cụm "đang gõ dở" (ie, uo, ye...) để
/// không bị trả về phím gốc khi người dùng bỏ dấu thanh trước dấu mũ.
const CLUSTERS: &[&str] = &[
    "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y", //
    "ai", "ao", "au", "ay", "âu", "ây", "eo", "êu", "ia", "iê", "iu", "oa", "oă", "oe", "oi", "ôi",
    "ơi", "oo", "ua", "uâ", "ue", "uê", "ui", "uô", "uơ", "uy", "ưa", "ưi", "ươ", "ưu", "yê", //
    "iêu", "oai", "oao", "oay", "oeo", "uây", "uôi", "uya", "uyê", "uyu", "ươi", "ươu", "yêu", //
    "ie", "uo", "ye", "ieu", "uye", "uoi", "yeu", "uou", "ưo", "ưoi", "ưou",
];

/// Cụm nguyên âm không được có phụ âm cuối.
const OPEN_CLUSTERS: &[&str] = &[
    "ai", "ao", "au", "ay", "âu", "ây", "eo", "êu", "ia", "iu", "oi", "ôi", "ơi", "ua", "ui", "ưa",
    "ưi", "ưu", "iêu", "oai", "oao", "oay", "oeo", "uây", "uôi", "uya", "uyu", "ươi", "ươu", "yêu",
];

#[derive(Default, Clone)]
struct Word {
    letters: Vec<Letter>,
    tone: u8, // 0 không, 1 sắc, 2 huyền, 3 hỏi, 4 ngã, 5 nặng
    /// Người dùng đã gõ lặp phím để huỷ một biến đổi: tôn trọng ý đó, không khôi phục.
    undone: bool,
}

impl Word {
    /// Vị trí cụm nguyên âm cuối cùng [start, end). Bỏ qua "u" của "qu" và "i" của "gi".
    /// (Từ tiếng Việt đúng chỉ có một cụm; lấy cụm cuối để phím dấu không
    /// "nhảy" ngược về đầu một từ tiếng Anh như "windows".)
    fn vowel_span(&self) -> Option<(usize, usize)> {
        let l = &self.letters;
        let n = l.len();
        let first = l.iter().position(|x| x.is_vowel())?;
        let mut i = l.iter().rposition(|x| x.is_vowel())?;
        while i > 0 && l[i - 1].is_vowel() {
            i -= 1;
        }
        if i == first && i > 0 && i + 1 < n && l[i + 1].is_vowel() {
            let prev = l[i - 1].base;
            if (prev == 'q' && l[i].base == 'u') || (prev == 'g' && i == 1 && l[i].base == 'i') {
                i += 1;
            }
        }
        let mut j = i;
        while j < n && l[j].is_vowel() {
            j += 1;
        }
        Some((i, j))
    }

    fn tone_pos(&self, modern: bool) -> Option<usize> {
        let (s, e) = self.vowel_span()?;
        let l = &self.letters;
        let len = e - s;
        if len == 1 {
            return Some(s);
        }
        if let Some(p) = (s..e).rev().find(|&k| l[k].mark != Mark::None) {
            return Some(p);
        }
        if len >= 3 || e < l.len() {
            return Some(s + 1);
        }
        let pair = (l[s].base, l[s + 1].base);
        if modern && matches!(pair, ('o', 'a') | ('o', 'e') | ('u', 'y')) {
            return Some(s + 1);
        }
        Some(s)
    }

    fn set_tone(&mut self, t: u8) -> bool {
        if self.vowel_span().is_none() {
            return false;
        }
        if self.tone == t {
            self.tone = 0; // gõ lại phím dấu: bỏ dấu và gõ ra chữ thường
            self.undone = true;
            return false;
        }
        self.tone = t;
        true
    }

    fn clear_tone(&mut self) -> bool {
        if self.tone != 0 {
            self.tone = 0;
            true
        } else {
            false
        }
    }

    fn apply_mark(&mut self, bases: &[char], mark: Mark) -> bool {
        let Some((s, e)) = self.vowel_span() else { return false };
        let Some(idx) = (s..e).rev().find(|&k| bases.contains(&self.letters[k].base)) else {
            return false;
        };
        let l = &mut self.letters[idx];
        if l.mark == mark {
            l.mark = Mark::None;
            self.undone = true;
            return false;
        }
        l.mark = mark;
        true
    }

    /// "uo" -> "ươ". Some(kết quả) nếu có cặp uo.
    /// Riêng "thuo", "huo", "khuo" chưa có chữ phía sau thì -> "uơ" (thuở, huơ, khuơ);
    /// gõ thêm chữ thì `push_plain` đổi tiếp thành "ươ" (thương, hươu).
    fn horn_uo(&mut self, s: usize, e: usize) -> Option<bool> {
        for k in s..e.saturating_sub(1) {
            if self.letters[k].base == 'u' && self.letters[k + 1].base == 'o' {
                let (u, o) = (self.letters[k].mark, self.letters[k + 1].mark);
                let open = u == Mark::None
                    && k + 2 == self.letters.len()
                    && matches!(self.plain(0, k).as_str(), "th" | "h" | "kh");
                let both = o == Mark::Horn && (u == Mark::Horn || open);
                let m = if both { Mark::None } else { Mark::Horn };
                self.letters[k].mark = if open { Mark::None } else { m };
                self.letters[k + 1].mark = m;
                self.undone |= both;
                return Some(!both);
            }
        }
        None
    }

    /// Thêm một chữ thường. "uơ" có chữ theo sau thì thành "ươ": "thuơ" + "ng" -> "thương".
    fn push_plain(&mut self, c: char) {
        let l = Letter::plain(c);
        if let (Some((s, e)), 'c' | 'i' | 'm' | 'n' | 'p' | 't' | 'u') = (self.vowel_span(), l.base) {
            if e == self.letters.len() && e - s == 2 {
                let (u, o) = (self.letters[s], self.letters[s + 1]);
                if u.base == 'u' && u.mark == Mark::None && o.base == 'o' && o.mark == Mark::Horn {
                    self.letters[s].mark = Mark::Horn;
                }
            }
        }
        self.letters.push(l);
    }

    fn apply_horn(&mut self, telex_w: Option<char>) -> bool {
        let Some((s, e)) = self.vowel_span() else {
            // Telex: "w" đứng riêng thành "ư"
            if let Some(c) = telex_w {
                self.letters.push(Letter {
                    base: 'u',
                    upper: c.is_ascii_uppercase(),
                    mark: Mark::Horn,
                    stroke: false,
                    from_w: true,
                });
                return true;
            }
            return false;
        };
        if let Some(r) = self.horn_uo(s, e) {
            return r;
        }
        let targets: &[char] = if telex_w.is_some() { &['a', 'o', 'u'] } else { &['o', 'u'] };
        let target = |b: char| if b == 'a' { Mark::Breve } else { Mark::Horn };
        let cands: Vec<usize> = (s..e).rev().filter(|&k| targets.contains(&self.letters[k].base)).collect();
        if cands.is_empty() {
            return false;
        }
        // Gõ lặp phím dấu: huỷ dấu đã có.
        if let Some(&idx) = cands.iter().find(|&&k| self.letters[k].mark == target(self.letters[k].base)) {
            self.undone = true;
            if self.letters[idx].from_w {
                self.letters.remove(idx);
            } else {
                self.letters[idx].mark = Mark::None;
            }
            return false;
        }
        // Gõ dấu tự do: chọn chữ cho ra từ đúng chính tả, ví dụ "sua" + w -> "sưa"
        // (không phải "suă"), nên "suawr" -> "sửa" mà không cần gõ "suwar".
        let pick = cands
            .iter()
            .copied()
            .find(|&k| {
                let mut t = self.clone();
                t.letters[k].mark = target(t.letters[k].base);
                t.is_valid()
            })
            .unwrap_or(cands[0]);
        self.letters[pick].mark = target(self.letters[pick].base);
        true
    }

    fn apply_stroke(&mut self) -> bool {
        match self.letters.first_mut() {
            Some(f) if f.base == 'd' => {
                f.stroke = !f.stroke;
                self.undone |= !f.stroke;
                f.stroke
            }
            _ => false,
        }
    }

    fn apply_telex(&mut self, c: char) -> bool {
        let k = c.to_ascii_lowercase();
        match k {
            's' => self.set_tone(1),
            'f' => self.set_tone(2),
            'r' => self.set_tone(3),
            'x' => self.set_tone(4),
            'j' => self.set_tone(5),
            'z' => self.clear_tone(),
            'a' | 'e' | 'o' => self.apply_mark(&[k], Mark::Hat),
            'w' => self.apply_horn(Some(c)),
            'd' => self.apply_stroke(),
            _ => false,
        }
    }

    fn apply_vni(&mut self, c: char) -> bool {
        match c {
            '1'..='5' => self.set_tone(c as u8 - b'0'),
            '0' => self.clear_tone(),
            '6' => self.apply_mark(&['a', 'e', 'o'], Mark::Hat),
            '7' => self.apply_horn(None),
            '8' => self.apply_mark(&['a'], Mark::Breve),
            '9' => self.apply_stroke(),
            _ => false,
        }
    }

    /// "ưo" + phụ âm/nguyên âm phía sau -> "ươ" (ví dụ gõ "dduwongf").
    fn normalize(&mut self) {
        let n = self.letters.len();
        if let Some((s, e)) = self.vowel_span() {
            for k in s..e.saturating_sub(1) {
                let (a, b) = (self.letters[k], self.letters[k + 1]);
                if a.base == 'u' && a.mark == Mark::Horn && b.base == 'o' && b.mark == Mark::None && k + 2 < n {
                    self.letters[k + 1].mark = Mark::Horn;
                }
            }
        }
    }

    fn letter_char(l: &Letter, tone: u8) -> char {
        if l.stroke {
            'đ'
        } else if l.is_vowel() {
            compose(l.base, l.mark, tone).or_else(|| compose(l.base, Mark::None, tone)).unwrap_or(l.base)
        } else {
            l.base
        }
    }

    fn render(&self, modern: bool) -> String {
        let pos = if self.tone > 0 { self.tone_pos(modern) } else { None };
        self.letters
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let c = Self::letter_char(l, if Some(i) == pos { self.tone } else { 0 });
                if l.upper {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    c
                }
            })
            .collect()
    }

    fn plain(&self, a: usize, b: usize) -> String {
        self.letters[a..b].iter().map(|l| Self::letter_char(l, 0)).collect()
    }

    fn is_valid(&self) -> bool {
        if self.letters.iter().any(|l| !l.base.is_ascii_lowercase()) {
            return false;
        }
        let n = self.letters.len();
        match self.vowel_span() {
            None => {
                let all = self.plain(0, n);
                INITIALS.iter().any(|i| i.starts_with(all.as_str()))
            }
            Some((s, e)) => {
                let (ini, vow, fin) = (self.plain(0, s), self.plain(s, e), self.plain(e, n));
                if !INITIALS.contains(&ini.as_str())
                    || !CLUSTERS.contains(&vow.as_str())
                    || !FINALS.contains(&fin.as_str())
                {
                    return false;
                }
                if !fin.is_empty() && OPEN_CLUSTERS.contains(&vow.as_str()) {
                    return false;
                }
                // Vần tắc (c, ch, p, t) chỉ đi với sắc hoặc nặng.
                !(matches!(fin.as_str(), "c" | "ch" | "p" | "t") && !matches!(self.tone, 0 | 1 | 5))
            }
        }
    }
}

/// Biến chuỗi phím thô thành chữ hiển thị.
pub fn transform(raw: &[char], opts: &Options) -> String {
    analyze(raw, opts).0
}

/// Trả về (chữ hiển thị, có nên khôi phục phím gốc khi kết thúc từ không).
fn analyze(raw: &[char], opts: &Options) -> (String, bool) {
    let mut w = Word::default();
    let mut undo_mid = false; // có lần huỷ dấu mà sau đó còn gõ thêm chữ
    for (i, &c) in raw.iter().enumerate() {
        let was_undone = w.undone;
        let apply = |w: &mut Word| match opts.method {
            InputMethod::Telex => c.is_ascii_alphabetic() && w.apply_telex(c),
            InputMethod::Vni => w.apply_vni(c),
        };
        // Kiểm tra chính tả ngay từng phím: phím dấu làm từ sai chính tả thì coi là chữ thường.
        let mut t = w.clone();
        let mut used = apply(&mut t);
        if used && opts.spell_check && !t.is_valid() {
            used = false;
        } else {
            w = t;
        }
        if !used {
            w.push_plain(c);
        }
        if w.undone && !was_undone && i + 1 < raw.len() {
            undo_mid = true;
        }
    }
    w.normalize();
    let out = w.render(opts.modern_tone);
    let raw_s: String = raw.iter().collect();
    let invalid = opts.spell_check && out != raw_s && !w.is_valid();
    if invalid && !w.undone {
        return (raw_s, false);
    }
    (out, invalid && undo_mid)
}

/// Dựng lại chuỗi phím thô từ chữ đang hiển thị (dùng sau khi xoá lùi).
fn to_raw(out: &[char], method: InputMethod) -> Vec<char> {
    let telex = method == InputMethod::Telex;
    let mut raw = Vec::with_capacity(out.len() + 2);
    let mut tone = 0u8;
    for &ch in out {
        let upper = ch.is_uppercase();
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        if lower == 'đ' {
            raw.push(if upper { 'D' } else { 'd' });
            raw.push(if telex { 'd' } else { '9' });
            continue;
        }
        match decompose(lower) {
            Some((base, mark, t)) => {
                raw.push(if upper { base.to_ascii_uppercase() } else { base });
                match mark {
                    Mark::Hat => raw.push(if telex { base } else { '6' }),
                    Mark::Breve => raw.push(if telex { 'w' } else { '8' }),
                    Mark::Horn => raw.push(if telex { 'w' } else { '7' }),
                    Mark::None => {}
                }
                if t > 0 {
                    tone = t;
                }
            }
            None => raw.push(ch),
        }
    }
    if tone > 0 {
        raw.push(if telex { ['s', 'f', 'r', 'x', 'j'][tone as usize - 1] } else { (b'0' + tone) as char });
    }
    raw
}

const MAX_WORD: usize = 32;
const MAX_HISTORY: usize = 16;

pub struct Engine {
    opts: Options,
    raw: Vec<char>,
    out: Vec<char>,
    /// Các từ vừa gõ, mỗi mục ứng với một ký tự ngăn cách (dấu cách, dấu câu) đã gõ
    /// sau nó. Xoá lùi qua ký tự ngăn cách thì lấy lại từ trước để gõ dấu tiếp.
    history: Vec<(Vec<char>, Vec<char>)>, // (chữ hiển thị, phím gốc)
}

impl Engine {
    pub fn new(opts: Options) -> Self {
        Engine { opts, raw: Vec::new(), out: Vec::new(), history: Vec::new() }
    }

    pub fn options(&self) -> &Options {
        &self.opts
    }

    pub fn set_options(&mut self, opts: Options) {
        self.opts = opts;
        self.reset();
    }

    /// Quên hết từ đang gõ (click chuột, phím mũi tên, đổi cửa sổ...): con trỏ
    /// có thể đã sang chỗ khác nên không còn biết chữ quanh nó.
    pub fn reset(&mut self) {
        self.raw.clear();
        self.out.clear();
        self.history.clear();
    }

    /// Xử lý một ký tự gõ vào. Ký tự không phải chữ/số sẽ kết thúc từ.
    pub fn process(&mut self, c: char) -> Action {
        let word_char = c.is_ascii_alphabetic()
            || (self.opts.method == InputMethod::Vni && c.is_ascii_digit() && !self.raw.is_empty());
        if self.raw.len() >= MAX_WORD || c.is_control() {
            self.reset();
            return Action::Pass;
        }
        if !word_char {
            let act = self.end_word(c);
            // Nhớ chữ đang hiện trên màn hình (có thể đã được khôi phục về phím gốc).
            let shown = if matches!(act, Action::Replace { .. }) { self.raw.clone() } else { self.out.clone() };
            self.history.push((shown, std::mem::take(&mut self.raw)));
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
            self.raw.clear();
            self.out.clear();
            return act;
        }
        self.raw.push(c);
        let new: Vec<char> = transform(&self.raw, &self.opts).chars().collect();
        let same_as_typed = new.len() == self.out.len() + 1 && new[..self.out.len()] == self.out[..] && new[self.out.len()] == c;
        if same_as_typed {
            self.out = new;
            return Action::Pass;
        }
        let common = self.out.iter().zip(new.iter()).take_while(|(a, b)| a == b).count();
        let backspaces = self.out.len() - common;
        let text: String = new[common..].iter().collect();
        self.out = new;
        Action::Replace { backspaces, text }
    }

    /// Kết thúc từ bằng ký tự `c` (dấu cách, dấu câu): khôi phục từ tiếng Anh như
    /// "office" nếu giữa chừng đã có lần huỷ dấu ("ff") và từ không hợp chính tả.
    fn end_word(&self, c: char) -> Action {
        if self.raw.is_empty() || c.is_control() || !self.opts.spell_check {
            return Action::Pass;
        }
        let (_, restore) = analyze(&self.raw, &self.opts);
        let raw: Vec<char> = self.raw.clone();
        if !restore || raw == self.out {
            return Action::Pass;
        }
        let common = self.out.iter().zip(raw.iter()).take_while(|(a, b)| a == b).count();
        let mut text: String = raw[common..].iter().collect();
        text.push(c);
        Action::Replace { backspaces: self.out.len() - common, text }
    }

    /// Người dùng bấm xoá lùi (phím vẫn được gửi đi bình thường).
    pub fn backspace(&mut self) {
        if self.out.pop().is_none() {
            // Xoá ký tự ngăn cách: quay về từ phía trước, gõ dấu tiếp được.
            match self.history.pop() {
                Some((word, raw)) => {
                    self.raw = raw;
                    self.out = word;
                }
                None => self.reset(),
            }
            return;
        }
        self.raw = to_raw(&self.out, self.opts.method);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx(s: &str) -> String {
        transform(&s.chars().collect::<Vec<_>>(), &Options::default())
    }
    fn vni(s: &str) -> String {
        let o = Options { method: InputMethod::Vni, ..Options::default() };
        transform(&s.chars().collect::<Vec<_>>(), &o)
    }
    fn modern(s: &str) -> String {
        let o = Options { modern_tone: true, ..Options::default() };
        transform(&s.chars().collect::<Vec<_>>(), &o)
    }

    /// Gõ cả chuỗi qua Engine, mô phỏng ô nhập văn bản.
    fn type_str(e: &mut Engine, s: &str) -> String {
        let mut screen: Vec<char> = Vec::new();
        for c in s.chars() {
            if c == '<' {
                e.backspace();
                screen.pop();
                continue;
            }
            match e.process(c) {
                Action::Pass => screen.push(c),
                Action::Replace { backspaces, text } => {
                    for _ in 0..backspaces {
                        screen.pop();
                    }
                    screen.extend(text.chars());
                }
            }
        }
        screen.into_iter().collect()
    }

    #[test]
    fn telex_basic() {
        let cases = [
            ("vieetj", "việt"),
            ("vieejt", "việt"),
            ("tieengs", "tiếng"),
            ("dduowngf", "đường"),
            ("dduwongf", "đường"),
            ("nguwowif", "người"),
            ("nguoiwf", "người"),
            ("nuwowcs", "nước"),
            ("muoons", "muốn"),
            ("cuar", "của"),
            ("chuwa", "chưa"),
            ("giuwax", "giữa"),
            ("quas", "quá"),
            ("gias", "giá"),
            ("gif", "gì"),
            ("hoaf", "hòa"),
            ("thuyr", "thủy"),
            ("khuyeenx", "khuyễn"),
            ("tooi", "tôi"),
            ("dduwngs", "đứng"),
            ("trawng", "trăng"),
            ("hocj", "học"),
            ("xoays", "xoáy"),
            ("khuyur", "khuỷu"),
            ("w", "ư"),
            ("tw", "tư"),
            ("nhw", "như"),
            // gõ dấu tự do: dấu móc/dấu thanh đặt cuối từ
            ("suawr", "sửa"),
            ("suawx", "sữa"),
            ("suarw", "sửa"),
            ("muaw", "mưa"),
            ("thuawf", "thừa"),
            ("cuaws", "cứa"),
            ("luwaf", "lừa"),
            ("quawng", "quăng"),
            ("trangw", "trăng"),
            ("nguoiwf", "người"),
            ("tuongwr", "tưởng"),
        ];
        for (i, o) in cases {
            assert_eq!(tx(i), o, "telex {i}");
        }
    }

    #[test]
    fn open_uo_horn() {
        let cases = [
            ("thuowr", "thuở"),
            ("thuorw", "thuở"),
            ("Thuowr", "Thuở"),
            ("THUOWR", "THUỞ"),
            ("huow", "huơ"),
            ("khuow", "khuơ"),
            ("quowr", "quở"),
            // có chữ phía sau thì vẫn là "ươ"
            ("thuowng", "thương"),
            ("thuongw", "thương"),
            ("thuowngf", "thường"),
            ("thuowcs", "thước"),
            ("huowng", "hương"),
            ("huowu", "hươu"),
            ("khuowts", "khướt"),
            ("thuowij", "thượi"),
            ("nguow", "ngươ"),
            // gõ rõ cả hai dấu móc
            ("thuwow", "thươ"),
            ("thuwowng", "thương"),
            // gõ lặp "w" để huỷ
            ("thuoww", "thuow"),
        ];
        for (i, o) in cases {
            assert_eq!(tx(i), o, "telex {i}");
        }
        assert_eq!(vni("thuo73"), "thuở");
        assert_eq!(vni("thuo7ng2"), "thường");

        let mut e = Engine::new(Options::default());
        assert_eq!(type_str(&mut e, "thuowr nhor, thuowngf"), "thuở nhỏ, thường");
        e.reset();
        assert_eq!(type_str(&mut e, "thuow <r"), "thuở");
    }

    #[test]
    fn telex_undo_and_case() {
        assert_eq!(tx("ass"), "as");
        assert_eq!(tx("aaa"), "aa");
        assert_eq!(tx("ddd"), "dd");
        assert_eq!(tx("ww"), "w");
        assert_eq!(tx("asz"), "a");
        assert_eq!(tx("VIEEJT"), "VIỆT");
        assert_eq!(tx("Dduwowngf"), "Đường");
        assert_eq!(tx("NAWMS"), "NẮM");
    }

    #[test]
    fn spell_check_restores_english() {
        for w in ["text", "with", "class", "string", "mains", "windows", "hello", "access"] {
            assert_eq!(tx(w), w, "english {w}");
        }
        // "ff" huỷ dấu giữa từ: khôi phục khi gõ dấu cách
        let mut e = Engine::new(Options::default());
        assert_eq!(type_str(&mut e, "office "), "office ");
        e.reset();
        assert_eq!(type_str(&mut e, "ass "), "as ");
    }

    #[test]
    fn modern_tone() {
        assert_eq!(modern("hoaf"), "hoà");
        assert_eq!(modern("thuys"), "thuý");
        assert_eq!(modern("hoanf"), "hoàn");
    }

    #[test]
    fn vni_basic() {
        assert_eq!(vni("vie65t"), "việt");
        assert_eq!(vni("d9u7o7ng2"), "đường");
        assert_eq!(vni("a11"), "a1");
        assert_eq!(vni("tra8ng"), "trăng");
        assert_eq!(vni("Nguo7i2"), "Người");
    }

    #[test]
    fn engine_diff() {
        let mut e = Engine::new(Options::default());
        assert_eq!(e.process('v'), Action::Pass);
        assert_eq!(e.process('i'), Action::Pass);
        assert_eq!(e.process('e'), Action::Pass);
        assert_eq!(e.process('e'), Action::Replace { backspaces: 1, text: "ê".into() });
        assert_eq!(e.process('j'), Action::Replace { backspaces: 1, text: "ệ".into() });
        assert_eq!(e.process('t'), Action::Pass);
        assert_eq!(e.process(' '), Action::Pass);
    }

    #[test]
    fn engine_sentences() {
        let mut e = Engine::new(Options::default());
        assert_eq!(type_str(&mut e, "Tieengs Vieejt "), "Tiếng Việt ");
        e.reset();
        assert_eq!(type_str(&mut e, "xin chaof cacs banj"), "xin chào các bạn");
    }

    #[test]
    fn engine_backspace() {
        let mut e = Engine::new(Options::default());
        // "việt" -> xoá "t" -> gõ "n" -> "viện"
        assert_eq!(type_str(&mut e, "vieejt<n"), "viện");
        e.reset();
        // xoá chữ có dấu rồi gõ lại dấu khác
        assert_eq!(type_str(&mut e, "tos<oo"), "tô");
    }

    #[test]
    fn backspace_into_previous_word() {
        // gõ xong từ + dấu cách, xoá lùi về rồi bỏ dấu tiếp
        let mut e = Engine::new(Options::default());
        assert_eq!(type_str(&mut e, "vieet <j"), "việt");
        e.reset();
        assert_eq!(type_str(&mut e, "xin chao <f"), "xin chào");
        e.reset();
        // lùi qua 2 từ
        assert_eq!(type_str(&mut e, "tieng viet <<<<<<s"), "tiéng");
        e.reset();
        // lùi về từ trước, xoá bớt chữ rồi gõ tiếp
        assert_eq!(type_str(&mut e, "Tieng Vie <<eeng"), "Tieng Viêng");
        e.reset();
        assert_eq!(type_str(&mut e, "dduowc <j moi"), "được moi");
        e.reset();
        // nhiều dấu cách: xoá 1 dấu cách chưa về tới từ
        assert_eq!(type_str(&mut e, "ca  <f"), "ca f");
        e.reset();
        // từ tiếng Anh đã được khôi phục vẫn giữ nguyên khi lùi về
        assert_eq!(type_str(&mut e, "office <s "), "offices ");
        e.reset();
        // reset (click chuột, mũi tên) thì quên từ cũ
        type_str(&mut e, "viet ");
        e.reset();
        assert_eq!(type_str(&mut e, "<j"), "j");
    }
}
