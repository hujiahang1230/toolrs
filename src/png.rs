//! 纯 Rust PNG 编码器（零第三方依赖）
//!
//! - 颜色类型: RGB8 (color type 2)，filter: None (0)
//! - 压缩: zlib 包装 + DEFLATE 定长 Huffman (BTYPE=01) + LZ77 匹配
//!
//! 参考: RFC1950 (zlib) / RFC1951 (DEFLATE) / PNG 规范

// ---------------------------------------------------------------------------
// CRC-32 (IEEE802.3, 多项式0xEDB88320)
// ---------------------------------------------------------------------------

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

pub fn crc32(data: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

// ---------------------------------------------------------------------------
// Adler-32
// ---------------------------------------------------------------------------

pub fn adler32(data: &[u8]) -> u32 {
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for chunk in data.chunks(5552) {
        for &b in chunk {
            s1 += b as u32;
            s2 += s1;
        }
        s1 %= 65521;
        s2 %= 65521;
    }
    (s2 << 16) | s1
}

// ---------------------------------------------------------------------------
// DEFLATE 位写入器
// ---------------------------------------------------------------------------

struct BitWriter {
    out: Vec<u8>,
    cur: u32,
    nbits: u8,
}

impl BitWriter {
    fn new() -> Self {
        BitWriter {
            out: Vec::new(),
            cur: 0,
            nbits: 0,
        }
    }

    /// 按 LSB 优先写入 (用于标志位、额外位)
    fn put_bits(&mut self, value: u32, n: u8) {
        for i in 0..n {
            self.put_bit((value >> i) & 1);
        }
    }

    /// 按 MSB 优先写入 (用于 Huffman 码)
    fn put_code(&mut self, code: u32, n: u8) {
        for i in (0..n).rev() {
            self.put_bit((code >> i) & 1);
        }
    }

    fn put_bit(&mut self, bit: u32) {
        self.cur |= (bit & 1) << self.nbits;
        self.nbits += 1;
        if self.nbits == 8 {
            self.out.push(self.cur as u8);
            self.cur = 0;
            self.nbits = 0;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.nbits > 0 {
            self.out.push(self.cur as u8);
        }
        self.out
    }
}

// ---------------------------------------------------------------------------
// 长度 / 距离码表 (RFC1951)
// ---------------------------------------------------------------------------

/// 长度码257..=285 → (基础长度, 额外位数)
const LENGTH_TABLE: [(u16, u16, u8); 29] = [
    (257, 3, 0),
    (258, 4, 0),
    (259, 5, 0),
    (260, 6, 0),
    (261, 7, 0),
    (262, 8, 0),
    (263, 9, 0),
    (264, 10, 0),
    (265, 11, 1),
    (266, 13, 1),
    (267, 15, 1),
    (268, 17, 1),
    (269, 19, 2),
    (270, 23, 2),
    (271, 27, 2),
    (272, 31, 2),
    (273, 35, 3),
    (274, 43, 3),
    (275, 51, 3),
    (276, 59, 3),
    (277, 67, 4),
    (278, 83, 4),
    (279, 99, 4),
    (280, 115, 4),
    (281, 131, 5),
    (282, 163, 5),
    (283, 195, 5),
    (284, 227, 5),
    (285, 258, 0),
];

/// 距离码0..=29 → (基础距离, 额外位数)
/// 与 zlib inftrees.c 的 dbase/dext 表一致（覆盖距离1..=32768）
const DIST_TABLE: [(u16, u32, u8); 30] = [
    (0, 1, 0),
    (1, 2, 0),
    (2, 3, 0),
    (3, 4, 0),
    (4, 5, 1),
    (5, 7, 1),
    (6, 9, 2),
    (7, 13, 2),
    (8, 17, 3),
    (9, 25, 3),
    (10, 33, 4),
    (11, 49, 4),
    (12, 65, 5),
    (13, 97, 5),
    (14, 129, 6),
    (15, 193, 6),
    (16, 257, 7),
    (17, 385, 7),
    (18, 513, 8),
    (19, 769, 8),
    (20, 1025, 9),
    (21, 1537, 9),
    (22, 2049, 10),
    (23, 3073, 10),
    (24, 4097, 11),
    (25, 6145, 11),
    (26, 8193, 12),
    (27, 12289, 12),
    (28, 16385, 13),
    (29, 24577, 13),
];

/// 定长 Huffman 字面量/长度符号 → (码值, 位数)
fn fixed_lit_code(sym: u32) -> (u32, u8) {
    match sym {
        0..=143 => (0x30 + sym, 8),
        144..=255 => (0x190 + (sym - 144), 9),
        256..=279 => (sym - 256, 7),
        _ => (0xC0 + (sym - 280), 8),
    }
}

// ---------------------------------------------------------------------------
// DEFLATE 压缩 (定长 Huffman + LZ77)
// ---------------------------------------------------------------------------

fn hash3(data: &[u8], i: usize) -> usize {
    let v = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | data[i + 2] as u32;
    (v.wrapping_mul(0x1E35_A7BD) >> 15) as usize & 0xFFFF
}

pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new();
    // BFINAL=1, BTYPE=01 (定长 Huffman)
    bw.put_bits(1, 1);
    bw.put_bits(0b01, 2);

    let n = data.len();
    if n == 0 {
        bw.put_code(fixed_lit_code(256).0, fixed_lit_code(256).1);
        return bw.finish();
    }

    let mut head: Vec<u32> = vec![u32::MAX; 65536];
    let mut prev: Vec<u32> = vec![u32::MAX; n];
    let mut i = 0usize;

    while i < n {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;

        if i + 2 < n {
            let h = hash3(data, i);
            let mut cand = head[h];
            let mut depth = 0;
            while cand != u32::MAX && depth < 32 {
                let ci = cand as usize;
                let dist = i - ci;
                if dist > 32768 {
                    break;
                }
                let max = (n - i).min(258);
                let mut l = 0usize;
                while l < max && data[ci + l] == data[i + l] {
                    l += 1;
                }
                if l > best_len {
                    best_len = l;
                    best_dist = dist;
                    if l == max {
                        break;
                    }
                }
                cand = prev[ci];
                depth += 1;
            }
        }

        if best_len >= 3 {
            // 长度码
            let (sym, base, extra_bits) = *LENGTH_TABLE
                .iter()
                .rev()
                .find(|(_, b, _)| *b <= best_len as u16)
                .unwrap_or(&(285, 258, 0));
            let (code, nbits) = fixed_lit_code(sym as u32);
            bw.put_code(code, nbits);
            if extra_bits > 0 {
                bw.put_bits((best_len - base as usize) as u32, extra_bits);
            }
            // 距离码
            let (dsym, dbase, dextra) = *DIST_TABLE
                .iter()
                .rev()
                .find(|(_, b, _)| *b <= best_dist as u32)
                .unwrap_or(&(29, 24577, 13));
            bw.put_code(dsym as u32, 5);
            if dextra > 0 {
                bw.put_bits((best_dist - dbase as usize) as u32, dextra);
            }
            // 为匹配区间内所有位置建哈希链
            for k in i..i + best_len {
                if k + 2 < n {
                    let hh = hash3(data, k);
                    prev[k] = head[hh];
                    head[hh] = k as u32;
                }
            }
            i += best_len;
        } else {
            let (code, nbits) = fixed_lit_code(data[i] as u32);
            bw.put_code(code, nbits);
            if i + 2 < n {
                let hh = hash3(data, i);
                prev[i] = head[hh];
                head[hh] = i as u32;
            }
            i += 1;
        }
    }

    // 块结束符 (符号256)
    let (code, nbits) = fixed_lit_code(256);
    bw.put_code(code, nbits);
    bw.finish()
}

/// zlib 包装: CMF/FLG + deflate 数据 + Adler-32
pub fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4 + 64);
    out.push(0x78);
    out.push(0x01);
    out.extend_from_slice(&deflate(data));
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

// ---------------------------------------------------------------------------
// PNG 组装
// ---------------------------------------------------------------------------

fn push_chunk(out: &mut Vec<u8>, ctype: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(ctype);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(ctype);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// 将 top-down RGB888 像素编码为 PNG
pub fn encode_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    assert_eq!(
        rgb.len(),
        width as usize * height as usize * 3,
        "RGB 缓冲区长度不匹配"
    );
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    // IHDR
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); //8bit, RGB, deflate, filter0, no interlace
    push_chunk(&mut out, b"IHDR", &ihdr);

    // raw 数据: 每行前缀 filter 字节0 + 行数据
    let stride = width as usize * 3;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * stride..(y + 1) * stride]);
    }

    // IDAT
    let idat = zlib_compress(&raw);
    push_chunk(&mut out, b"IDAT", &idat);

    // IEND
    push_chunk(&mut out, b"IEND", &[]);

    out
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_answer() {
        // CRC-32/ISO-HDLC 标准测试向量
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn adler32_known_answer() {
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(adler32(b""), 1);
    }

    #[test]
    fn png_signature_and_chunks() {
        let rgb = vec![0u8; 4 * 4 * 3]; //4x4 黑色
        let png = encode_png(4, 4, &rgb);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        // IHDR 位于偏移8: 长度=13, 类型=IHDR
        assert_eq!(&png[8..16], &[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
        // 宽高
        assert_eq!(&png[16..24], &[0, 0, 0, 4, 0, 0, 0, 4]);
        // 末尾 IEND 块: [长度4][类型4][CRC4]，类型位于倒数第8~4字节
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }

    #[test]
    fn deflate_roundtrip_random() {
        // 程序化伪随机数据 (LCG)，验证 deflate↔inflate 往返
        let mut data = Vec::with_capacity(50_000);
        let mut seed: u64 = 0x1234_5678_9ABC_DEF0;
        for _ in 0..50_000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            data.push((seed >> 33) as u8);
        }
        let comp = deflate(&data);
        let back = inflate_fixed(&comp);
        assert_eq!(back, data);
    }

    #[test]
    fn deflate_roundtrip_runs_and_text() {
        // 大量重复 + 模拟文本
        let mut data = Vec::new();
        data.extend(std::iter::repeat(b'A').take(10_000));
        for i in 0..2000u32 {
            data.extend_from_slice(
                format!("row {i}: hello world, the quick brown fox.\n").as_bytes(),
            );
        }
        let comp = deflate(&data);
        // 压缩应显著小于原始数据
        assert!(
            comp.len() < data.len() / 4,
            "压缩率不足: {} -> {}",
            data.len(),
            comp.len()
        );
        let back = inflate_fixed(&comp);
        assert_eq!(back, data);
    }

    #[test]
    fn deflate_roundtrip_edge_sizes() {
        for &n in &[0usize, 1, 2, 3, 4, 257, 258, 259, 65535, 65536] {
            let data: Vec<u8> = (0..n).map(|i| (i * 7 + 13) as u8).collect();
            let comp = deflate(&data);
            let back = inflate_fixed(&comp);
            assert_eq!(back, data, "n={n}");
        }
    }

    // -----------------------------------------------------------------------
    // 仅测试用: 定长 Huffman DEFLATE 解码器 (验证编码器输出)
    // -----------------------------------------------------------------------

    struct BitReader<'a> {
        data: &'a [u8],
        pos: usize,
        bit: u8,
    }

    impl<'a> BitReader<'a> {
        fn new(data: &'a [u8]) -> Self {
            BitReader {
                data,
                pos: 0,
                bit: 0,
            }
        }
        fn next_bit(&mut self) -> u32 {
            if self.pos >= self.data.len() {
                return 0;
            }
            let b = (self.data[self.pos] >> self.bit) & 1;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.pos += 1;
            }
            b as u32
        }
        fn next_bits(&mut self, n: u8) -> u32 {
            let mut v = 0;
            for i in 0..n {
                v |= self.next_bit() << i;
            }
            v
        }
        /// MSB 优先读取 (Huffman 码)
        fn next_bits_msb(&mut self, n: u8) -> u32 {
            let mut v = 0u32;
            for _ in 0..n {
                v = (v << 1) | self.next_bit();
            }
            v
        }
        /// 读取一个定长 Huffman 码 (MSB 优先) 并返回符号
        fn read_sym(&mut self) -> u32 {
            let mut acc: u32 = 0;
            for len in 1..=9 {
                acc = (acc << 1) | self.next_bit();
                match len {
                    7 => {
                        if acc <= 23 {
                            return 256 + acc;
                        }
                    }
                    8 => {
                        if (0x30..=0xBF).contains(&acc) {
                            return acc - 0x30;
                        }
                        if (0xC0..=0xC7).contains(&acc) {
                            return 280 + (acc - 0xC0);
                        }
                    }
                    9 => {
                        if (0x190..=0x1FF).contains(&acc) {
                            return 144 + (acc - 0x190);
                        }
                    }
                    _ => {}
                }
            }
            panic!("无效的 Huffman 码");
        }
    }

    fn inflate_fixed(input: &[u8]) -> Vec<u8> {
        let mut br = BitReader::new(input);
        let bfinal = br.next_bit();
        let btype = br.next_bits(2);
        assert_eq!(bfinal, 1, "仅支持最后一个块");
        assert_eq!(btype, 0b01, "仅支持定长 Huffman 块");
        let mut out = Vec::new();
        loop {
            let sym = br.read_sym();
            match sym {
                0..=255 => out.push(sym as u8),
                256 => break,
                257..=285 => {
                    let idx = (sym - 257) as usize;
                    let (_, base, extra) = LENGTH_TABLE[idx];
                    let len = base as usize
                        + if extra > 0 {
                            br.next_bits(extra) as usize
                        } else {
                            0
                        };
                    let dsym = br.next_bits_msb(5); // Huffman 码 MSB 优先
                    let (_, dbase, dextra) = DIST_TABLE[dsym as usize];
                    let dist = dbase as usize
                        + if dextra > 0 {
                            br.next_bits(dextra) as usize
                        } else {
                            0
                        };
                    let start = out.len() - dist;
                    for k in 0..len {
                        let b = out[start + k];
                        out.push(b);
                    }
                }
                _ => panic!("意外的符号 {sym}"),
            }
        }
        out
    }

    #[test]
    fn full_png_roundtrip_via_zlib_logic() {
        // 构造小图 → 编码 → 用测试解码器解出 raw → 校验 filter+像素
        let (w, h) = (17u32, 9u32);
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                rgb.push((x * 13) as u8);
                rgb.push((y * 27) as u8);
                rgb.push(((x + y) * 5) as u8);
            }
        }
        let png = encode_png(w, h, &rgb);
        // 提取 IDAT
        let mut idx = 8;
        let mut idat = Vec::new();
        while idx < png.len() {
            let len = u32::from_be_bytes(png[idx..idx + 4].try_into().unwrap()) as usize;
            let ctype = &png[idx + 4..idx + 8];
            if ctype == b"IDAT" {
                idat.extend_from_slice(&png[idx + 8..idx + 8 + len]);
            }
            idx += 12 + len;
        }
        // 验证 zlib 头尾
        assert_eq!(idat[0], 0x78);
        let (body, adler_bytes) = idat.split_at(idat.len() - 4);
        let mut a = [0u8; 4];
        a.copy_from_slice(adler_bytes);
        // 解出 raw
        let raw = inflate_fixed(&body[2..]);
        assert_eq!(adler32(&raw), u32::from_be_bytes(a), "adler32 不匹配");
        // 去掉 filter 字节并比对像素
        let stride = w as usize * 3;
        let mut decoded = Vec::with_capacity(stride * h as usize);
        for y in 0..h as usize {
            let row = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
            assert_eq!(row[0], 0, "filter 应为 None");
            decoded.extend_from_slice(&row[1..]);
        }
        assert_eq!(decoded, rgb);
    }
}
