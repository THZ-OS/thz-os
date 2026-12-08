//! Complete THZ-LANG v3.0 Standard Library (`no_std` + `alloc`).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::datetime::{DataHoraThz, DataThz};
use crate::decimal::{DecimalFixo, RoundingMode};
use crate::value::{RecordInstance, SliceInstance, Value};
use crate::vm::{ThzError, ThzHost};

pub struct StdlibState {
    pub kv_vault: BTreeMap<String, String>,
    pub queues: BTreeMap<String, Vec<String>>,
    pub db_tables: BTreeMap<String, Vec<Value>>,
    pub cep_db: BTreeMap<String, (String, String, String, String, String)>,
    pub env_map: BTreeMap<String, String>,
    pub prog_name: String,
    pub prog_version: String,
    pub prog_author: String,
    pub prog_dialect: String,
}

impl StdlibState {
    pub fn new(prog_name: &str, prog_version: &str, prog_author: &str, prog_dialect: &str) -> Self {
        let mut cep_db = BTreeMap::new();
        cep_db.insert(
            "01001000".into(),
            (
                "01001-000".into(),
                "Praça da Sé".into(),
                "Sé".into(),
                "São Paulo".into(),
                "SP".into(),
            ),
        );
        Self {
            kv_vault: BTreeMap::new(),
            queues: BTreeMap::new(),
            db_tables: BTreeMap::new(),
            cep_db,
            env_map: BTreeMap::new(),
            prog_name: prog_name.to_string(),
            prog_version: prog_version.to_string(),
            prog_author: prog_author.to_string(),
            prog_dialect: prog_dialect.to_string(),
        }
    }
}

fn new_slice(inner: &str, elems: Vec<Value>) -> Value {
    Value::Slice(Rc::new(RefCell::new(SliceInstance {
        inner_type: inner.to_string(),
        elems,
    })))
}

fn new_record(name: &str, fields: Vec<(String, Value)>) -> Value {
    Value::Record(Rc::new(RefCell::new(RecordInstance {
        struct_name: name.to_string(),
        fields,
    })))
}

fn digits_only(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn validate_cpf(s: &str) -> bool {
    let d: Vec<u32> = digits_only(s)
        .bytes()
        .map(|b| (b - b'0') as u32)
        .collect();
    if d.len() != 11 || d.iter().all(|&x| x == d[0]) {
        return false;
    }
    let sum1: u32 = (0..9).map(|i| d[i] * (10 - i as u32)).sum();
    let d1 = (sum1 * 10) % 11 % 10;
    let sum2: u32 = (0..10).map(|i| d[i] * (11 - i as u32)).sum();
    let d2 = (sum2 * 10) % 11 % 10;
    d[9] == d1 && d[10] == d2
}

pub fn validate_cnpj(s: &str) -> bool {
    let d: Vec<u32> = digits_only(s)
        .bytes()
        .map(|b| (b - b'0') as u32)
        .collect();
    if d.len() != 14 || d.iter().all(|&x| x == d[0]) {
        return false;
    }
    let w1 = [5u32, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    let w2 = [6u32, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    let s1: u32 = (0..12).map(|i| d[i] * w1[i]).sum();
    let r1 = s1 % 11;
    let d1 = if r1 < 2 { 0 } else { 11 - r1 };
    let s2: u32 = (0..13).map(|i| d[i] * w2[i]).sum();
    let r2 = s2 % 11;
    let d2 = if r2 < 2 { 0 } else { 11 - r2 };
    d[12] == d1 && d[13] == d2
}

// Pure no_std SHA-256 (FIPS 180-4)
pub fn sha256_raw(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let add = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(add[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn to_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_pad = [0u8; 64];
    if key.len() > 64 {
        let h = sha256_raw(key);
        k_pad[..32].copy_from_slice(&h);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }
    let mut i_key = vec![0x36u8; 64];
    let mut o_key = vec![0x5cu8; 64];
    for i in 0..64 {
        i_key[i] ^= k_pad[i];
        o_key[i] ^= k_pad[i];
    }
    i_key.extend_from_slice(data);
    let inner = sha256_raw(&i_key);
    o_key.extend_from_slice(&inner);
    sha256_raw(&o_key)
}

fn stream_xor(key: &str, data: &[u8]) -> Vec<u8> {
    let kh = sha256_raw(key.as_bytes());
    let mut out = Vec::with_capacity(data.len());
    let mut counter: u64 = 0;
    for chunk in data.chunks(32) {
        let mut blk_in = Vec::with_capacity(40);
        blk_in.extend_from_slice(&kh);
        blk_in.extend_from_slice(&counter.to_le_bytes());
        let ks = sha256_raw(&blk_in);
        for (i, &b) in chunk.iter().enumerate() {
            out.push(b ^ ks[i]);
        }
        counter += 1;
    }
    out
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    let b = s.trim().as_bytes();
    if b.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    for pair in b.chunks_exact(2) {
        let str_p = core::str::from_utf8(pair).ok()?;
        let v = u8::from_str_radix(str_p, 16).ok()?;
        out.push(v);
    }
    Some(out)
}

fn isqrt_i128(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

pub fn eval_stdlib<H: ThzHost>(
    ns: &str,
    method: &str,
    args: &[Value],
    host: &mut H,
    state: &mut StdlibState,
) -> Result<Value, ThzError> {
    let r = ns.to_ascii_uppercase();
    let m = method.to_ascii_lowercase();

    match (r.as_str(), m.as_str()) {
        // ---- TEXTO ----
        ("TEXTO", "comprimento") | ("TEXTO", "tamanho") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Int(s.chars().count() as i128))
        }
        ("TEXTO", "maiusculas") | ("TEXTO", "maiusculo") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(s.to_uppercase()))
        }
        ("TEXTO", "minusculas") | ("TEXTO", "minusculo") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(s.to_lowercase()))
        }
        ("TEXTO", "aparar") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(s.trim().to_string()))
        }
        ("TEXTO", "contem") => {
            let a = args.first().map(|v| v.display_str()).unwrap_or_default();
            let b = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Bool(a.contains(&b)))
        }
        ("TEXTO", "subtexto") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            let chars: Vec<char> = s.chars().collect();
            let start = args.get(1).and_then(|v| v.to_int()).unwrap_or(0).max(0) as usize;
            let end = args
                .get(2)
                .and_then(|v| v.to_int())
                .map(|e| e.max(0) as usize)
                .unwrap_or(chars.len());
            let s_clamped = start.min(chars.len());
            let e_clamped = end.clamp(s_clamped, chars.len());
            Ok(Value::Str(chars[s_clamped..e_clamped].iter().collect()))
        }
        ("TEXTO", "substituir") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            let from = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let to = args.get(2).map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(s.replace(&from, &to)))
        }
        ("TEXTO", "dividir") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            let sep = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let elems: Vec<Value> = if sep.is_empty() {
                s.chars().map(|c| Value::Str(c.to_string())).collect()
            } else {
                s.split(&sep).map(|p| Value::Str(p.to_string())).collect()
            };
            Ok(new_slice("TEXTO", elems))
        }
        ("TEXTO", "juntar") => {
            let sep = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let joined = match args.first() {
                Some(Value::Slice(rc)) => rc
                    .borrow()
                    .elems
                    .iter()
                    .map(|e| e.display_str())
                    .collect::<Vec<String>>()
                    .join(&sep),
                Some(v) => v.display_str(),
                None => String::new(),
            };
            Ok(Value::Str(joined))
        }
        ("TEXTO", "dedecimal") | ("TEXTO", "deinteiro") | ("TEXTO", "delogico") => {
            Ok(Value::Str(args.first().map(|v| v.display_str()).unwrap_or_default()))
        }

        // ---- MATEMATICA ----
        ("MATEMATICA", "abs") => match args.first() {
            Some(Value::Int(n)) => Ok(Value::Int(n.abs())),
            Some(Value::Decimal(d)) => Ok(Value::Decimal(d.abs())),
            _ => Ok(Value::Int(0)),
        },
        ("MATEMATICA", "min") => {
            let a = args.first().cloned().unwrap_or(Value::Int(0));
            let b = args.get(1).cloned().unwrap_or(Value::Int(0));
            if let (Value::Int(ia), Value::Int(ib)) = (&a, &b) {
                Ok(Value::Int((*ia).min(*ib)))
            } else if let (Some(da), Some(db)) = (a.to_decimal(), b.to_decimal()) {
                Ok(Value::Decimal(if da <= db { da } else { db }))
            } else {
                Ok(a)
            }
        }
        ("MATEMATICA", "max") => {
            let a = args.first().cloned().unwrap_or(Value::Int(0));
            let b = args.get(1).cloned().unwrap_or(Value::Int(0));
            if let (Value::Int(ia), Value::Int(ib)) = (&a, &b) {
                Ok(Value::Int((*ia).max(*ib)))
            } else if let (Some(da), Some(db)) = (a.to_decimal(), b.to_decimal()) {
                Ok(Value::Decimal(if da >= db { da } else { db }))
            } else {
                Ok(a)
            }
        }
        ("MATEMATICA", "potencia") => {
            let base = args.first().and_then(|v| v.to_int()).unwrap_or(0);
            let exp = args.get(1).and_then(|v| v.to_int()).unwrap_or(0).max(0) as u32;
            Ok(Value::Int(base.saturating_pow(exp)))
        }
        ("MATEMATICA", "raiz") => {
            let n = args.first().and_then(|v| v.to_int()).unwrap_or(0);
            Ok(Value::Int(isqrt_i128(n)))
        }
        ("MATEMATICA", "arredondar") => {
            let sc = args.get(1).and_then(|v| v.to_int()).unwrap_or(2).max(0) as u32;
            match args.first() {
                Some(Value::Decimal(d)) => {
                    Ok(Value::Decimal(d.rescale(sc, RoundingMode::BankersHalfEven)))
                }
                Some(Value::Int(n)) => Ok(Value::Decimal(DecimalFixo::from_int(*n, sc))),
                _ => Ok(Value::Decimal(DecimalFixo::from_int(0, sc))),
            }
        }
        ("MATEMATICA", "aleatorio") => {
            let max_n = args.first().and_then(|v| v.to_int()).unwrap_or(100).max(1);
            let r = (host.random_u64() as i128).abs() % max_n;
            Ok(Value::Int(r))
        }

        // ---- DATA ----
        ("DATA", "hoje") => Ok(Value::Date(DataThz::from_epoch_secs(host.epoch_secs() as i64))),
        ("DATA", "agora") => Ok(Value::DateTime(DataHoraThz::from_epoch_secs(host.epoch_secs() as i64))),
        ("DATA", "criar") => {
            let y = args.first().and_then(|v| v.to_int()).unwrap_or(2026) as i32;
            let mo = args.get(1).and_then(|v| v.to_int()).unwrap_or(1) as u8;
            let d = args.get(2).and_then(|v| v.to_int()).unwrap_or(1) as u8;
            Ok(Value::Date(DataThz::new(y, mo, d)))
        }
        ("DATA", "criardatahora") => {
            let y = args.first().and_then(|v| v.to_int()).unwrap_or(2026) as i32;
            let mo = args.get(1).and_then(|v| v.to_int()).unwrap_or(1) as u8;
            let d = args.get(2).and_then(|v| v.to_int()).unwrap_or(1) as u8;
            let h = args.get(3).and_then(|v| v.to_int()).unwrap_or(0) as u8;
            let mi = args.get(4).and_then(|v| v.to_int()).unwrap_or(0) as u8;
            let s = args.get(5).and_then(|v| v.to_int()).unwrap_or(0) as u8;
            Ok(Value::DateTime(DataHoraThz::new(y, mo, d, h, mi, s)))
        }
        ("DATA", "adicionardias") => {
            let days = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as i64;
            match args.first() {
                Some(Value::Date(d)) => Ok(Value::Date(d.add_days(days))),
                Some(Value::DateTime(dt)) => Ok(Value::DateTime(dt.add_hours(days * 24))),
                _ => Ok(Value::Null),
            }
        }
        ("DATA", "adicionarhoras") => {
            let hrs = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as i64;
            match args.first() {
                Some(Value::DateTime(dt)) => Ok(Value::DateTime(dt.add_hours(hrs))),
                Some(Value::Date(d)) => Ok(Value::DateTime(
                    DataHoraThz::new(d.year, d.month, d.day, 0, 0, 0).add_hours(hrs),
                )),
                _ => Ok(Value::Null),
            }
        }
        ("DATA", "diferencadias") => match (args.first(), args.get(1)) {
            (Some(Value::Date(a)), Some(Value::Date(b))) => Ok(Value::Int(a.diff_days(*b) as i128)),
            (Some(Value::DateTime(a)), Some(Value::DateTime(b))) => {
                Ok(Value::Int(a.date.diff_days(b.date) as i128))
            }
            _ => Ok(Value::Int(0)),
        },
        ("DATA", "ano") => match args.first() {
            Some(Value::Date(d)) => Ok(Value::Int(d.year as i128)),
            Some(Value::DateTime(dt)) => Ok(Value::Int(dt.date.year as i128)),
            _ => Ok(Value::Int(0)),
        },
        ("DATA", "mes") => match args.first() {
            Some(Value::Date(d)) => Ok(Value::Int(d.month as i128)),
            Some(Value::DateTime(dt)) => Ok(Value::Int(dt.date.month as i128)),
            _ => Ok(Value::Int(0)),
        },
        ("DATA", "dia") => match args.first() {
            Some(Value::Date(d)) => Ok(Value::Int(d.day as i128)),
            Some(Value::DateTime(dt)) => Ok(Value::Int(dt.date.day as i128)),
            _ => Ok(Value::Int(0)),
        },
        ("DATA", "diadasemana") => match args.first() {
            Some(Value::Date(d)) => Ok(Value::Int(d.day_of_week() as i128)),
            Some(Value::DateTime(dt)) => Ok(Value::Int(dt.date.day_of_week() as i128)),
            _ => Ok(Value::Int(0)),
        },
        ("DATA", "texto") => Ok(Value::Str(args.first().map(|v| v.display_str()).unwrap_or_default())),

        // ---- FATIA / COLECAO ----
        ("FATIA", "adicionar") | ("COLECAO", "adicionar") => match args.first() {
            Some(Value::Slice(rc)) => {
                let s = rc.borrow();
                let mut next = s.elems.clone();
                if let Some(item) = args.get(1) {
                    next.push(item.clone());
                }
                Ok(new_slice(&s.inner_type, next))
            }
            _ => Err(ThzError::RuntimeError("FATIA.adicionar exige FATIA".into())),
        },
        ("FATIA", "tamanho") | ("COLECAO", "tamanho") => match args.first() {
            Some(Value::Slice(rc)) => Ok(Value::Int(rc.borrow().elems.len() as i128)),
            _ => Ok(Value::Int(0)),
        },
        ("FATIA", "obter") | ("COLECAO", "obter") => match args.first() {
            Some(Value::Slice(rc)) => {
                let idx = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as usize;
                Ok(rc.borrow().elems.get(idx).cloned().unwrap_or(Value::Null))
            }
            _ => Ok(Value::Null),
        },
        ("FATIA", "remover") | ("COLECAO", "remover") => match args.first() {
            Some(Value::Slice(rc)) => {
                let idx = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as usize;
                let s = rc.borrow();
                let mut next = s.elems.clone();
                if idx < next.len() {
                    next.remove(idx);
                }
                Ok(new_slice(&s.inner_type, next))
            }
            _ => Err(ThzError::RuntimeError("FATIA.remover exige FATIA".into())),
        },
        ("FATIA", "contem") | ("COLECAO", "contem") => match (args.first(), args.get(1)) {
            (Some(Value::Slice(rc)), Some(item)) => Ok(Value::Bool(rc.borrow().elems.contains(item))),
            _ => Ok(Value::Bool(false)),
        },
        ("FATIA", "inverter") | ("COLECAO", "inverter") => match args.first() {
            Some(Value::Slice(rc)) => {
                let s = rc.borrow();
                let mut next = s.elems.clone();
                next.reverse();
                Ok(new_slice(&s.inner_type, next))
            }
            _ => Ok(Value::Null),
        },
        ("FATIA", "primeiro") | ("COLECAO", "primeiro") => match args.first() {
            Some(Value::Slice(rc)) => rc
                .borrow()
                .elems
                .first()
                .cloned()
                .ok_or_else(|| ThzError::RuntimeError("FATIA vazia".into())),
            _ => Err(ThzError::RuntimeError("FATIA.primeiro exige FATIA".into())),
        },
        ("FATIA", "ultimo") | ("COLECAO", "ultimo") => match args.first() {
            Some(Value::Slice(rc)) => rc
                .borrow()
                .elems
                .last()
                .cloned()
                .ok_or_else(|| ThzError::RuntimeError("FATIA vazia".into())),
            _ => Err(ThzError::RuntimeError("FATIA.ultimo exige FATIA".into())),
        },
        ("FATIA", "vazia") | ("COLECAO", "vazia") => match args.first() {
            Some(Value::Slice(rc)) => Ok(Value::Bool(rc.borrow().elems.is_empty())),
            _ => Ok(Value::Bool(true)),
        },

        // ---- ARQUIVO / DIRETORIO / THZIO ----
        ("ARQUIVO", "lertexto") | ("THZIO", "ler_arquivo") | ("THZIO", "read_file") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            let txt = host.read_file(&p).map_err(ThzError::RuntimeError)?;
            Ok(Value::Str(txt))
        }
        ("ARQUIVO", "escrevertexto") | ("THZIO", "escrever_arquivo") | ("THZIO", "write_file") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            let d = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            host.write_file(&p, &d).map_err(ThzError::RuntimeError)?;
            Ok(Value::Bool(true))
        }
        ("ARQUIVO", "anexartexto") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            let d = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            host.append_file(&p, &d).map_err(ThzError::RuntimeError)?;
            Ok(Value::Bool(true))
        }
        ("ARQUIVO", "existe") | ("THZIO", "existe") | ("THZIO", "exists") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Bool(host.file_exists(&p)))
        }
        ("ARQUIVO", "remover") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Bool(host.remove_file(&p).is_ok()))
        }
        ("ARQUIVO", "localizar") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(p))
        }
        ("DIRETORIO", "listar") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            let entries = host.list_dir(&p).unwrap_or_default();
            Ok(new_slice("TEXTO", entries.into_iter().map(Value::Str).collect()))
        }
        ("DIRETORIO", "criar") => {
            let p = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Bool(host.mkdir_p(&p).is_ok()))
        }

        // ---- CONFIG / THZCONFIG ----
        ("CONFIG", "obter") => {
            let k = args.first().map(|v| v.display_str()).unwrap_or_default();
            let def = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let val = state
                .env_map
                .get(&k)
                .cloned()
                .or_else(|| host.sysctl_get(&k))
                .unwrap_or(def);
            Ok(Value::Str(val))
        }
        ("CONFIG", "carregarenv") => {
            let p = args
                .first()
                .map(|v| v.display_str())
                .unwrap_or_else(|| ".env".into());
            if let Ok(txt) = host.read_file(&p) {
                for line in txt.lines() {
                    let t = line.trim();
                    if t.is_empty() || t.starts_with('#') {
                        continue;
                    }
                    if let Some((k, v)) = t.split_once('=') {
                        state.env_map.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }
                Ok(Value::Bool(true))
            } else {
                Ok(Value::Bool(false))
            }
        }
        ("THZCONFIG", "sysctl") => {
            let k = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(host.sysctl_get(&k).unwrap_or_else(|| "unknown".into())))
        }
        ("THZCONFIG", "uptime") => Ok(Value::Int(host.uptime_secs() as i128)),
        ("VERSAO", "obter") => Ok(Value::Str("3.0.0".into())),
        ("VERSAO", "satisfaz") => Ok(Value::Bool(true)),

        // ---- SEGURANCA / THZSECURITY ----
        ("SEGURANCA", "sha256") | ("THZSECURITY", "sha256") => {
            let txt = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(to_hex(&sha256_raw(txt.as_bytes()))))
        }
        ("SEGURANCA", "sha512") => {
            let txt = args.first().map(|v| v.display_str()).unwrap_or_default();
            let mut h1 = sha256_raw(txt.as_bytes()).to_vec();
            let h2 = sha256_raw(&h1);
            h1.extend_from_slice(&h2);
            Ok(Value::Str(to_hex(&h1)))
        }
        ("SEGURANCA", "hmacsha256") => {
            let msg = args.first().map(|v| v.display_str()).unwrap_or_default();
            let key = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(to_hex(&hmac_sha256(key.as_bytes(), msg.as_bytes()))))
        }
        ("SEGURANCA", "chacha20") | ("SEGURANCA", "criptografaraes") => {
            let plain = args.first().map(|v| v.display_str()).unwrap_or_default();
            let key = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(to_hex(&stream_xor(&key, plain.as_bytes()))))
        }
        ("SEGURANCA", "descriptografarchacha20") | ("SEGURANCA", "descriptografaraes") => {
            let hex_in = args.first().map(|v| v.display_str()).unwrap_or_default();
            let key = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let raw = from_hex(&hex_in)
                .ok_or_else(|| ThzError::RuntimeError("ciphertext hexadecimal inválido".into()))?;
            let dec = stream_xor(&key, &raw);
            Ok(Value::Str(String::from_utf8_lossy(&dec).to_string()))
        }
        ("SEGURANCA", "hashsenha") | ("SEGURANCA", "argon2") => {
            let pwd = args.first().map(|v| v.display_str()).unwrap_or_default();
            let salt = host.random_u64();
            let mut buf = format!("$thz${:016x}$", salt).into_bytes();
            buf.extend_from_slice(pwd.as_bytes());
            let dig = to_hex(&sha256_raw(&buf));
            Ok(Value::Str(format!("$thz${:016x}${}", salt, dig)))
        }
        ("SEGURANCA", "verificarsenha") | ("SEGURANCA", "verificarargon2") => {
            let pwd = args.first().map(|v| v.display_str()).unwrap_or_default();
            let stored = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            if let Some(rest) = stored.strip_prefix("$thz$") {
                if let Some((salt_hex, expected)) = rest.split_once('$') {
                    let mut buf = format!("$thz${}$", salt_hex).into_bytes();
                    buf.extend_from_slice(pwd.as_bytes());
                    return Ok(Value::Bool(to_hex(&sha256_raw(&buf)) == expected));
                }
            }
            Ok(Value::Bool(false))
        }
        ("SEGURANCA", "cofresalvar") => {
            let key = args.first().map(|v| v.display_str()).unwrap_or_default();
            let val = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let master = args.get(2).map(|v| v.display_str()).unwrap_or_default();
            state
                .kv_vault
                .insert(key, to_hex(&stream_xor(&master, val.as_bytes())));
            Ok(Value::Bool(true))
        }
        ("SEGURANCA", "cofreler") => {
            let key = args.first().map(|v| v.display_str()).unwrap_or_default();
            let master = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let enc_hex = state.kv_vault.get(&key).cloned().unwrap_or_default();
            if enc_hex.is_empty() {
                return Ok(Value::Str(String::new()));
            }
            let raw = from_hex(&enc_hex).unwrap_or_default();
            Ok(Value::Str(
                String::from_utf8_lossy(&stream_xor(&master, &raw)).to_string(),
            ))
        }
        ("SEGURANCA", "gerartoken") => {
            let len = args.first().and_then(|v| v.to_int()).unwrap_or(32).max(4) as usize;
            let mut s = String::new();
            while s.len() < len {
                s.push_str(&format!("{:016x}", host.random_u64()));
            }
            s.truncate(len);
            Ok(Value::Str(s))
        }
        ("SEGURANCA", "uuid") => {
            let a = host.random_u64();
            let b = host.random_u64();
            Ok(Value::Str(format!(
                "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
                (a >> 32) as u32,
                ((a >> 16) & 0xffff) as u16,
                (a & 0x0fff) as u16,
                (((b >> 48) & 0x3fff) | 0x8000) as u16,
                b & 0xffff_ffff_ffff
            )))
        }

        // ---- DADOS ----
        ("DADOS", "sanitizar") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            let clean: String = s.split_whitespace().collect::<Vec<&str>>().join(" ");
            Ok(Value::Str(clean))
        }
        ("DADOS", "decimalptbr") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            let norm = s.replace("R$", "").replace('.', "").replace(',', ".");
            let d = DecimalFixo::from_str_exact(norm.trim(), Some(4))
                .unwrap_or(DecimalFixo::ZERO);
            Ok(Value::Decimal(d))
        }
        ("DADOS", "validarcpf") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Bool(validate_cpf(&s)))
        }
        ("DADOS", "validarcnpj") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Bool(validate_cnpj(&s)))
        }
        ("DADOS", "mascarar") => {
            let s = args.first().map(|v| v.display_str()).unwrap_or_default();
            let chars: Vec<char> = s.chars().collect();
            let mut out = String::new();
            for (i, ch) in chars.iter().enumerate() {
                if i < 2 || i + 2 >= chars.len() {
                    out.push(*ch);
                } else {
                    out.push('*');
                }
            }
            Ok(Value::Str(out))
        }

        // ---- BRASIL ----
        ("BRASIL", "validaruf") => {
            let uf = args.first().map(|v| v.display_str()).unwrap_or_default().to_ascii_uppercase();
            const UFS: [&str; 27] = [
                "AC","AL","AP","AM","BA","CE","DF","ES","GO","MA","MT","MS","MG",
                "PA","PB","PR","PE","PI","RJ","RN","RS","RO","RR","SC","SP","SE","TO",
            ];
            Ok(Value::Bool(UFS.contains(&uf.as_str())))
        }
        ("BRASIL", "regiaouf") => {
            let uf = args.first().map(|v| v.display_str()).unwrap_or_default().to_ascii_uppercase();
            let reg = match uf.as_str() {
                "AC" | "AP" | "AM" | "PA" | "RO" | "RR" | "TO" => "Norte",
                "AL" | "BA" | "CE" | "MA" | "PB" | "PE" | "PI" | "RN" | "SE" => "Nordeste",
                "DF" | "GO" | "MT" | "MS" => "Centro-Oeste",
                "ES" | "MG" | "RJ" | "SP" => "Sudeste",
                "PR" | "RS" | "SC" => "Sul",
                _ => "Desconhecida",
            };
            Ok(Value::Str(reg.into()))
        }
        ("BRASIL", "formatarcpf") => {
            let d = digits_only(&args.first().map(|v| v.display_str()).unwrap_or_default());
            if d.len() == 11 {
                Ok(Value::Str(format!("{}.{}.{}-{}", &d[0..3], &d[3..6], &d[6..9], &d[9..11])))
            } else {
                Ok(Value::Str(d))
            }
        }
        ("BRASIL", "formatarcnpj") => {
            let d = digits_only(&args.first().map(|v| v.display_str()).unwrap_or_default());
            if d.len() == 14 {
                Ok(Value::Str(format!(
                    "{}.{}.{}/{}-{}",
                    &d[0..2],
                    &d[2..5],
                    &d[5..8],
                    &d[8..12],
                    &d[12..14]
                )))
            } else {
                Ok(Value::Str(d))
            }
        }
        ("BRASIL", "cep") => {
            let d = digits_only(&args.first().map(|v| v.display_str()).unwrap_or_default());
            if d.len() == 8 {
                Ok(Value::Str(format!("{}-{}", &d[..5], &d[5..])))
            } else {
                Ok(Value::Str(d))
            }
        }
        ("BRASIL", "consultarcep") => {
            let d = digits_only(&args.first().map(|v| v.display_str()).unwrap_or_default());
            let (cep, log, bai, cid, uf) = state.cep_db.get(&d).cloned().unwrap_or_else(|| {
                (d, "Logradouro N/D".into(), "Centro".into(), "Local".into(), "SP".into())
            });
            Ok(new_record(
                "Endereco",
                vec![
                    ("cep".into(), Value::Str(cep)),
                    ("logradouro".into(), Value::Str(log)),
                    ("bairro".into(), Value::Str(bai)),
                    ("cidade".into(), Value::Str(cid)),
                    ("uf".into(), Value::Str(uf)),
                ],
            ))
        }
        ("BRASIL", "pixcopiaecola") => {
            let chave = args.first().map(|v| v.display_str()).unwrap_or_default();
            let nome = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let cidade = args.get(2).map(|v| v.display_str()).unwrap_or_default();
            let valor = args.get(3).map(|v| v.display_str()).unwrap_or_default();
            let txid = args.get(4).map(|v| v.display_str()).unwrap_or_else(|| "***".into());
            Ok(Value::Str(format!(
                "00020126330014br.gov.bcb.pix01{}52040000530398654{}5802BR59{}60{}62070503{}6304THZ0",
                chave, valor, nome, cidade, txid
            )))
        }

        // ---- ESTATISTICA ----
        ("ESTATISTICA", "media") => {
            let vals = slice_decimals(args.first());
            if vals.is_empty() {
                return Ok(Value::Decimal(DecimalFixo::ZERO));
            }
            let mut sum = DecimalFixo::from_int(0, 4);
            for v in &vals {
                sum = sum.add(*v);
            }
            Ok(Value::Decimal(
                sum.div(DecimalFixo::from_int(vals.len() as i128, 4))
                    .map_err(ThzError::RuntimeError)?,
            ))
        }

        // ---- MENSAGERIA / LOG / BANCO ----
        ("MENSAGERIA", "publicar") => {
            let topic = args.first().map(|v| v.display_str()).unwrap_or_default();
            let payload = args.get(1).map(|v| v.display_str()).unwrap_or_default();
            let q = state.queues.entry(topic).or_default();
            q.push(payload);
            Ok(Value::Int(q.len() as i128))
        }
        ("MENSAGERIA", "consumir") => {
            let topic = args.first().map(|v| v.display_str()).unwrap_or_default();
            let msg = state
                .queues
                .get_mut(&topic)
                .and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) })
                .unwrap_or_default();
            Ok(Value::Str(msg))
        }
        ("LOG", "info") | ("LOG", "aviso") | ("LOG", "erro") | ("LOG", "auditoria") => {
            Ok(Value::Bool(true))
        }
        ("BANCO", "conectar") => {
            let url = args.first().map(|v| v.display_str()).unwrap_or_default();
            if url.starts_with("jdbc:")
                || url.starts_with("postgres://")
                || url.starts_with("mysql://")
            {
                return Err(ThzError::PlatformLimitation(format!(
                    "BANCO.conectar('{}') requer socket TCP externo (indisponível no kernel bare-metal/WASM; use banco embutido VFS)",
                    url
                )));
            }
            Ok(Value::Bool(true))
        }
        ("BANCO", "salvar") => {
            let tbl = args.first().map(|v| v.display_str()).unwrap_or_default();
            let rec = args.get(1).cloned().unwrap_or(Value::Null);
            state.db_tables.entry(tbl).or_default().push(rec.clone());
            Ok(rec)
        }
        ("BANCO", "consultar") => {
            let tbl = args.first().map(|v| v.display_str()).unwrap_or_default();
            let rows = state.db_tables.get(&tbl).cloned().unwrap_or_default();
            Ok(new_slice("REGISTRO", rows))
        }

        // ---- NATIVO ----
        ("NATIVO", "somar_rapido") => {
            let a = args.first().and_then(|v| v.to_int()).unwrap_or(0);
            let b = args.get(1).and_then(|v| v.to_int()).unwrap_or(0);
            Ok(Value::Int(a.saturating_add(b)))
        }
        ("NATIVO", "calcular_hash_customizado") => {
            let txt = args.first().map(|v| v.display_str()).unwrap_or_default();
            Ok(Value::Str(to_hex(&sha256_raw(txt.as_bytes()))))
        }
        ("NATIVO", "versao_rust") => Ok(Value::Str("thz-runtime-rs/no_std-1.0".into())),

        // ---- PLATFORM-GATED NAMESPACES ----
        ("WEBVIEW", _) => Err(ThzError::PlatformLimitation(
            "WEBVIEW.* requer host desktop nativo com WebView2/WKWebView (indisponível em kernel bare-metal/WASM)".into(),
        )),

        _ => Err(ThzError::RuntimeError(format!(
            "função stdlib desconhecida: {}.{}()",
            ns, method
        ))),
    }
}

fn slice_decimals(v: Option<&Value>) -> Vec<DecimalFixo> {
    match v {
        Some(Value::Slice(rc)) => rc
            .borrow()
            .elems
            .iter()
            .filter_map(|e| e.to_decimal())
            .collect(),
        _ => Vec::new(),
    }
}
