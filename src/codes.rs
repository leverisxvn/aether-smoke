//! One-time codes and mail in the notifications of Windows. Everything happens
//! in this process, and nothing of it is written down.

/// Words that announce a code, and the ones that turn "code" into something else.
const WORDS: [&str; 17] = [
    "otp",
    "passcode",
    "verification",
    "verify",
    "one-time",
    "xác minh",
    "xác thực",
    "xac minh",
    "xac thuc",
    "mật khẩu một lần",
    "mã bảo mật",
    "security code",
    "login code",
    "2fa",
    "code",
    "mã",
    "ma",
];
const OTHERS: [&str; 24] = [
    "đơn",
    "don",
    "giảm",
    "giam",
    "khuyến",
    "khuyen",
    "vận",
    "van",
    "sản",
    "khách",
    "khach",
    "số thuế",
    "bưu",
    "giao",
    "tham",
    "hóa",
    "hoá",
    "phiếu",
    "zip",
    "promo",
    "discount",
    "coupon",
    "voucher",
    "tracking",
];
/// Units that make a number an amount or a length of time.
const UNITS: [&str; 19] = [
    "đ", "d ", "vnd", "vnđ", "usd", "eur", "$", "€", "%", "phút", "phut", "giây", "giay", "giờ",
    "ngày", "min", "sec", "hour", "gb",
];

/// The code a message carries, digits only. None when there is a doubt.
pub(crate) fn find(text: &str) -> Option<String> {
    let t: Vec<char> = text
        .chars()
        .take(600)
        .flat_map(char::to_lowercase)
        .collect();
    let word = |i: usize| t.get(i).is_some_and(|c| c.is_alphanumeric());
    let starts = |i: usize, w: &str| w.chars().enumerate().all(|(k, c)| t.get(i + k) == Some(&c));
    // Where a code is announced: start and end of the word.
    let mut hints = vec![];
    for i in (0..t.len()).filter(|&i| i == 0 || !word(i - 1)) {
        let Some(w) = WORDS.iter().find(|w| starts(i, w)) else {
            continue;
        };
        let end = i + w.chars().count();
        if word(end) {
            continue;
        }
        let next = (end..t.len()).find(|&k| word(k)).unwrap_or(t.len());
        let before: String = t[..i].iter().collect();
        let last = before.split_whitespace().last().unwrap_or_default();
        let other = matches!(*w, "code" | "mã" | "ma")
            && OTHERS.iter().any(|o| starts(next, o) || last == *o);
        if !other {
            hints.push((i, end));
        }
    }
    let mut best: Option<(usize, String)> = None;
    let mut i = 0;
    while i < t.len() {
        if !t[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let from = i;
        let mut digits = String::new();
        let run = |k: usize| (k..t.len()).take_while(|&k| t[k].is_ascii_digit()).count();
        // Groups of three or four are written apart: 482 913, 1234-5678.
        loop {
            let n = run(i);
            digits.extend(&t[i..i + n]);
            i += n;
            let joined = matches!(n, 3 | 4)
                && matches!(t.get(i), Some(' ' | '-'))
                && run(i + 1) == n
                && digits.len() + n <= 8;
            if !joined {
                break;
            }
            i += 1;
        }
        if !(4..=8).contains(&digits.len()) {
            continue;
        }
        let near = |k: Option<usize>| k.and_then(|k| t.get(k)).copied().unwrap_or(' ');
        let (left, right) = (near(from.checked_sub(1)), near(Some(i)));
        // Part of a word, an amount, a date, an address or a card number.
        let glued = left.is_alphanumeric()
            || right.is_alphanumeric()
            || "$€+*/#@".contains(left)
            || "/@%$€".contains(right)
            || matches!(left, '.' | ',' | ':' | '-') && near(from.checked_sub(2)).is_ascii_digit()
            || matches!(right, '.' | ',' | ':' | '-') && near(Some(i + 1)).is_ascii_digit();
        let unit = i + usize::from(right == ' ');
        if glued || UNITS.iter().any(|u| starts(unit, u)) {
            continue;
        }
        let far = hints.iter().filter_map(|&(a, b)| {
            // Usually after the word. "482913 is your code" is the other way.
            if from >= b {
                (from - b < 70).then_some(from - b)
            } else {
                (a >= i && a - i < 40).then(|| a - i + 24)
            }
        });
        // A year or a hotline is a code only when nothing else could be.
        let odd = digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20"))
            || digits.len() == 8 && (digits.starts_with("1900") || digits.starts_with("1800"));
        if let Some(d) = far.min().map(|d| d + if odd { 100 } else { 0 })
            && best.as_ref().is_none_or(|b| d < b.0)
        {
            best = Some((d, digits));
        }
    }
    best.map(|b| b.1)
}
/// The way people read a code: 482 913, 1234 5678.
pub(crate) fn spaced(code: &str) -> String {
    let n = match code.len() {
        6 => 3,
        8 => 4,
        _ => return code.into(),
    };
    format!("{} {}", &code[..n], &code[n..])
}
/// Whether a notification comes from a program for mail. A browser says it in
/// the text, with the address of the page.
pub(crate) fn mail(app: &str, id: &str, text: &str) -> bool {
    let has = |s: &str, list: &[&str]| {
        let s = s.to_lowercase();
        list.iter().any(|w| s.contains(w))
    };
    const APPS: [&str; 8] = [
        "mail",
        "outlook",
        "thunderbird",
        "communicationsapps",
        "olk",
        "spark",
        "airmail",
        "thư",
    ];
    has(app, &APPS)
        || has(id, &APPS[..5])
        || has(
            text,
            &["mail.google.com", "outlook.live.com", "outlook.office"],
        )
}
/// An address somebody typed, ready to be written to.
pub(crate) fn address(text: &str) -> Option<&str> {
    let t = text.trim();
    let (name, host) = t.split_once('@')?;
    let good = |s: &str, more: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && !s.ends_with('.')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    let end = host.rsplit_once('.')?.1;
    (t.len() <= 120
        && good(name, "._+-")
        && good(host, ".-")
        && end.len() >= 2
        && end.chars().all(|c| c.is_ascii_alphabetic()))
    .then_some(t)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_found_the_way_services_write_them() {
        for (text, code) in [
            (
                "Mã OTP của bạn là 482913. Có hiệu lực trong 5 phút.",
                "482913",
            ),
            ("Ma xac thuc cua ban la 0042. Hotline 19001234", "0042"),
            ("482 913 is your verification code", "482913"),
            ("Your code: 1234-5678", "12345678"),
            ("Use 703912 to verify your account", "703912"),
            (
                "G-482913 is your Google verification code. Or 551204",
                "551204",
            ),
            (
                "Mã đăng nhập Telegram: 58213. Không đưa mã này cho ai.",
                "58213",
            ),
            (
                "GD 1.250.000 VND luc 14:32. Ma OTP 771204, het han sau 120 giay",
                "771204",
            ),
            ("Your security code is 2026", "2026"),
        ] {
            assert_eq!(find(text).as_deref(), Some(code), "{text}");
        }
    }
    #[test]
    fn other_numbers_are_left_alone() {
        for text in [
            "Đơn hàng 482913 đang giao",
            "Mã đơn hàng 482913 đã được giao",
            "Mã giảm giá 5000 cho bạn",
            "Promo code 2024",
            "Số dư tài khoản: 1.250.000 đ",
            "Họp lúc 14:30 ngày 29/12/2026",
            "Mã xác minh đã được gửi tới số +84901234",
            "Gọi 19001234 để được hỗ trợ",
            "Mã xác minh hết hạn sau 5000 giây",
            "",
        ] {
            assert_eq!(find(text), None, "{text}");
        }
    }
    #[test]
    fn mail_and_addresses() {
        assert!(mail("Outlook", "", ""));
        assert!(mail(
            "Google Chrome",
            "Chrome",
            "An Nguyễn · mail.google.com"
        ));
        assert!(!mail("Zalo", "com.squirrel.Zalo", "Tin nhắn mới"));
        assert_eq!(
            address(" an.b+x@studio.com.vn "),
            Some("an.b+x@studio.com.vn")
        );
        for bad in [
            "an@",
            "@a.com",
            "an@studio",
            "a b@c.com",
            "x@y.c0m",
            "a@b.com?bcc=c@d.com",
        ] {
            assert_eq!(address(bad), None, "{bad}");
        }
        assert_eq!(
            (spaced("482913"), spaced("58213")),
            ("482 913".into(), "58213".into())
        );
    }
}
