//! texttool — 文本工具 (3.8): SHA-256 / Base64 / UUID v4 / 密码生成
//!
//! 隐私红线 (§1.9): 密码与随机数一律 BCryptGenRandom (系统 CSPRNG);
//! Base64 手写 (零第三方依赖); 所有纯逻辑进本模块可单测。

use crate::platform::windows::ffi;
use crate::util::wide;

// ---------------------------------------------------------------- Base64

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 编码 (RFC 4648, 含 `=` 填充)
pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn b64_value(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Base64 解码（宽容：忽略 ASCII 空白；严格校验长度、字符和填充）
pub fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err(format!("长度 {} 不是 4 的倍数", clean.len()));
    }
    let group_count = clean.len() / 4;
    let mut out = Vec::with_capacity(group_count * 3);
    for (group_index, group) in clean.chunks(4).enumerate() {
        let first_pad = group.iter().position(|&c| c == b'=');
        let padding = first_pad.map(|p| 4 - p).unwrap_or(0);
        if let Some(p) = first_pad {
            // 只允许最后一组的末尾出现 1 个或 2 个 '='，且不能夹在数据中。
            if p < 2
                || group[p..].iter().any(|&c| c != b'=')
                || group_index + 1 != group_count
            {
                return Err("填充位置错误".into());
            }
        }
        let mut values = [0u32; 4];
        for (i, &c) in group.iter().enumerate() {
            values[i] = if c == b'=' {
                0
            } else {
                b64_value(c).ok_or_else(|| format!("非法字符 {:?}", c as char))?
            };
        }
        // RFC 4648 要求未使用的低位为零，避免非规范编码被静默接受。
        if padding == 2 && values[1] & 0x0F != 0 {
            return Err("Base64 填充低位非零".into());
        }
        if padding == 1 && values[2] & 0x03 != 0 {
            return Err("Base64 填充低位非零".into());
        }
        let n = (values[0] << 18) | (values[1] << 12) | (values[2] << 6) | values[3];
        out.push((n >> 16) as u8);
        if padding < 2 {
            out.push((n >> 8) as u8);
        }
        if padding < 1 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- UUID v4

/// 由 16 字节随机数构造 UUID v4 字符串 (纯函数 — 随机源可注入, 便于单测)
pub fn uuid_v4_from(rand: &[u8; 16]) -> String {
    let mut b = *rand;
    b[6] = (b[6] & 0x0F) | 0x40; // version 4
    b[8] = (b[8] & 0x3F) | 0x80; // variant 10
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

// ---------------------------------------------------------------- 密码生成

/// 带显式耗尽信号的拒绝采样：随机源返回 `None` 时返回 `None`，
/// 绝不把 0 当作随机字节或密码字符回退。
fn try_random_below(
    next_byte: &mut dyn FnMut() -> Option<u8>,
    n: usize,
) -> Option<usize> {
    assert!(n >= 1 && n <= 256);
    let limit = 256 - (256 % n); // [0, limit) 均匀
    loop {
        let v = next_byte()? as usize;
        if v < limit {
            return Some(v % n);
        }
    }
}

/// 拒绝采样: 从 0..=255 均匀取值, 丢弃 ≥256-(256%n) 的尾部, 保证模 n 无偏。
/// `next_byte` 为随机源 (测试可注入固定序列)。
pub fn random_below(next_byte: &mut dyn FnMut() -> u8, n: usize) -> usize {
    let mut next = || Some(next_byte());
    match try_random_below(&mut next, n) {
        Some(value) => value,
        None => unreachable!("infallible random source cannot be exhausted"),
    }
}

/// 生成密码: 指定长度与字符集 (拒绝采样保证均匀)
pub fn gen_password(len: usize, alphabet: &[u8], next_byte: &mut dyn FnMut() -> u8) -> String {
    assert!(!alphabet.is_empty());
    let mut next = || Some(next_byte());
    (0..len)
        .map(|_| {
            let index = try_random_below(&mut next, alphabet.len())
                .expect("infallible random source cannot be exhausted");
            alphabet[index] as char
        })
        .collect()
}

pub const PW_ALNUM: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
pub const PW_FULL: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^&*()-_=+[]{}";

// ---------------------------------------------------------------- BCrypt RNG

/// BCryptGenRandom 填充缓冲 (密码/UUID 的系统随机源)
pub fn fill_random(buf: &mut [u8]) -> Result<(), String> {
    unsafe {
        let algo_name = wide("BCRYPT_RNG_ALGORITHM");
        let mut alg: ffi::BCRYPT_ALG_HANDLE = std::ptr::null_mut();
        let st =
            ffi::BCryptOpenAlgorithmProvider(&mut alg, algo_name.as_ptr(), std::ptr::null(), 0);
        if st < 0 {
            return Err(format!(
                "BCryptOpenAlgorithmProvider 失败 (NTSTATUS={st:#x})"
            ));
        }
        let st = ffi::BCryptGenRandom(
            alg,
            buf.as_mut_ptr(),
            buf.len() as ffi::ULONG,
            0, // BCRYPT_USE_SYSTEM_PREFERRED_RNG
        );
        let _ = ffi::BCryptCloseAlgorithmProvider(alg, 0);
        if st < 0 {
            return Err(format!("BCryptGenRandom 失败 (NTSTATUS={st:#x})"));
        }
        Ok(())
    }
}

/// UUID v4 (系统随机)
pub fn uuid_v4() -> Result<String, String> {
    let mut b = [0u8; 16];
    fill_random(&mut b)?;
    Ok(uuid_v4_from(&b))
}

/// 密码 (BCryptGenRandom + 拒绝采样)
pub fn password(len: usize, full: bool) -> Result<String, String> {
    let alpha = if full { PW_FULL } else { PW_ALNUM };
    let mut out = String::with_capacity(len);
    while out.len() < len {
        // 每块补充系统随机数；绝不使用 unwrap_or(0) 这类确定性回退，
        // 避免随机源失败或耗尽时产生有偏密码。
        let mut raw = [0u8; 64];
        fill_random(&mut raw)?;
        // n <= 256 时最多丢弃 255 个尾部字节；64 字节块总能产生一个结果。
        // None 表示迭代器意外耗尽，视为内部错误而非随机字符 0。
        let mut bytes = raw.into_iter();
        let index = try_random_below(&mut || bytes.next(), alpha.len())
            .ok_or_else(|| "随机字节缓冲在拒绝采样前耗尽".to_string())?;
        out.push(alpha[index] as char);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b64_rfc4648_vectors() {
        assert_eq!(b64_encode(b""), "");
        assert_eq!(b64_encode(b"f"), "Zg==");
        assert_eq!(b64_encode(b"fo"), "Zm8=");
        assert_eq!(b64_encode(b"foo"), "Zm9v");
        assert_eq!(b64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(b64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(b64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(b64_encode(&[0xFF, 0xEF, 0xBE]), "/+++"); // python base64 对照
    }

    #[test]
    fn b64_roundtrip() {
        for data in [
            b"".as_slice(),
            b"a",
            b"ab",
            b"abc",
            b"hello world!",
            &[0u8; 17],
        ] {
            let enc = b64_encode(data);
            assert_eq!(b64_decode(&enc).unwrap(), data, "roundtrip {data:?}");
        }
    }

    #[test]
    fn b64_rejects_bad() {
        assert!(b64_decode("abc").is_err()); // 长度
        assert!(b64_decode("ab!d").is_err()); // 字符
        assert!(b64_decode("=abc").is_err()); // 填充位置
        assert!(b64_decode("AA=A").is_err()); // 填充后还有数据
        assert!(b64_decode("AA==AAAA").is_err()); // 非最后一组含填充
        assert!(b64_decode("AB==").is_err()); // 非零填充低位
        assert!(b64_decode("AAB=").is_err()); // 非零填充低位
    }

    #[test]
    fn uuid_v4_shape() {
        let u = uuid_v4_from(&[0xFFu8; 16]);
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4"); // version
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b")); // variant
        assert_eq!(u, "ffffffff-ffff-4fff-bfff-ffffffffffff");
    }

    #[test]
    fn rejection_sampling_uniform() {
        // 注入序列: 7(丢弃, n=10 → limit=250? 7<250 保留) — 验证丢弃路径:
        // n=10 → limit = 256-6=250; 字节 250..255 被丢弃
        let mut seq = vec![250u8, 251, 255, 5].into_iter();
        let mut f = || seq.next().unwrap();
        assert_eq!(random_below(&mut f, 10), 5); // 前三个被拒绝
    }

    #[test]
    fn rejection_sampling_propagates_exhaustion() {
        let mut seq = vec![250u8].into_iter();
        let mut next = || seq.next();
        assert_eq!(try_random_below(&mut next, 10), None);

        let mut seq = vec![250u8, 5].into_iter();
        let mut next = || seq.next();
        assert_eq!(try_random_below(&mut next, 10), Some(5));
    }

    #[test]
    fn password_from_injected_rng() {
        // 字母表 62: limit=256-(256%62)=248; 全部 <248 → 直接取模
        let mut f = || 0u8; // → index 0 = 'A'
        assert_eq!(gen_password(8, PW_ALNUM, &mut f), "AAAAAAAA");
    }

    #[test]
    fn alphabet_indices_valid() {
        let mut i = 0u8;
        let mut f = || {
            let v = i;
            i = i.wrapping_add(37);
            v
        };
        let pw = gen_password(32, PW_FULL, &mut f);
        assert_eq!(pw.len(), 32);
        assert!(pw.chars().all(|c| PW_FULL.contains(&(c as u8))));
    }
}
