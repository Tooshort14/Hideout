//! Log timestamps: `[2026.12.24-01.02.03:456]`, in UTC.

/// Milliseconds since 1970 (UTC) of a line's timestamp, if it starts with one.
pub fn stamp(line: &str) -> Option<i64> {
    let b = line.as_bytes();
    if b.first() != Some(&b'[') {
        return None;
    }
    let end = b.iter().take(40).position(|c| *c == b']')?;
    let mut parts = [0i64; 7];
    let mut n = 0;
    let mut digits = 0;
    for (i, c) in b[1..=end].iter().enumerate() {
        match c {
            b'0'..=b'9' => {
                parts[n] = parts[n] * 10 + i64::from(c - b'0');
                digits += 1;
                if digits > 4 {
                    return None;
                }
            }
            _ => {
                let want = [b'.', b'.', b'-', b'.', b'.', b':', b']'][n];
                if *c != want || digits == 0 {
                    return None;
                }
                if n == 6 {
                    // ":5" means 500 ms
                    for _ in digits..3 {
                        parts[6] *= 10;
                    }
                    let _ = i;
                    let [y, mo, d, h, mi, s, ms] = parts;
                    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 59 || y < 1970 {
                        return None;
                    }
                    return Some(days(y, mo, d) * 86_400_000 + h * 3_600_000 + mi * 60_000 + s * 1000 + ms);
                }
                n += 1;
                digits = 0;
            }
        }
    }
    None
}

/// Days since 1970-01-01.
pub(crate) fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The other way round, for writing test logs.
pub fn write_stamp(ms: i64) -> String {
    let (day, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (s, ms) = (rest / 1000, rest % 1000);
    format!("[{y:04}.{m:02}.{d:02}-{:02}.{:02}.{:02}:{ms:03}]", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_utc_milliseconds() {
        assert_eq!(stamp("[1970.01.01-00.00.01:5][  0]x"), Some(1500));
        assert_eq!(stamp("[2026.07.24-08.04.42:410][  0]TLGame"), Some(1_784_880_282_410));
        assert_eq!(stamp("[2026.13.24-08.04.42:410]"), None);
        assert_eq!(stamp("+areaId [110_abc]"), None);
        assert_eq!(stamp("[12345]"), None);
        assert_eq!(stamp(""), None);
    }

    #[test]
    fn writes_what_it_reads() {
        for ms in [0, 1500, 1_784_880_282_410, 1_798_103_163_568, 951_782_400_000] {
            assert_eq!(stamp(&write_stamp(ms)), Some(ms), "{}", write_stamp(ms));
        }
    }
}
