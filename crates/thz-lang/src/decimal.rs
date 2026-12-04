//! Exact scaled fixed-point `DECIMAL(P, S)` and `MONETARIO` runtime types.
//! Port of `DecimalFixo.java` / `Monetario.java` using `i128` scaled integers
//! and Banker's `HALF_EVEN` rounding (zero IEEE-754 floating-point usage).

use alloc::format;
use alloc::string::{String, ToString};
use core::cmp::Ordering;

pub const DEFAULT_SCALE: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundingMode {
    BankersHalfEven,
    HalfUp,
    Truncate,
}

#[derive(Clone, Copy, Debug)]
pub struct DecimalFixo {
    pub scaled: i128,
    pub scale: u32,
}

#[inline]
pub fn pow10_i128(exp: u32) -> i128 {
    let mut r: i128 = 1;
    for _ in 0..exp.min(38) {
        r = r.saturating_mul(10);
    }
    r
}

impl DecimalFixo {
    pub const ZERO: Self = Self { scaled: 0, scale: DEFAULT_SCALE };

    pub fn new(scaled: i128, scale: u32) -> Self {
        Self { scaled, scale }
    }

    pub fn from_int(val: i128, scale: u32) -> Self {
        Self {
            scaled: val.saturating_mul(pow10_i128(scale)),
            scale,
        }
    }

    pub fn from_str_exact(texto: &str, target_scale: Option<u32>) -> Result<Self, String> {
        let limpo = texto.trim();
        if limpo.is_empty() || limpo == "-" || limpo == "." {
            return Err(format!("[Erro Decimal] Literal decimal inválido: '{}'.", texto));
        }
        let (neg, sem_sinal) = if let Some(rest) = limpo.strip_prefix('-') {
            (true, rest)
        } else {
            (false, limpo)
        };
        let (int_part_raw, frac_part) = if let Some((a, b)) = sem_sinal.split_once('.') {
            (a, b)
        } else {
            (sem_sinal, "")
        };
        if !int_part_raw.bytes().all(|b| b.is_ascii_digit() || b == b'_')
            || !frac_part.bytes().all(|b| b.is_ascii_digit() || b == b'_')
        {
            return Err(format!("[Erro Decimal] Literal decimal inválido: '{}'.", texto));
        }
        let int_clean: String = int_part_raw.chars().filter(|&c| c != '_').collect();
        let frac_clean: String = frac_part.chars().filter(|&c| c != '_').collect();
        let int_val: i128 = if int_clean.is_empty() {
            0
        } else {
            int_clean
                .parse::<i128>()
                .map_err(|_| format!("[Erro Decimal] Overflow em literal '{}'.", texto))?
        };
        let frac_len = frac_clean.len() as u32;
        let frac_val: i128 = if frac_clean.is_empty() {
            0
        } else {
            frac_clean
                .parse::<i128>()
                .map_err(|_| format!("[Erro Decimal] Overflow em fração '{}'.", texto))?
        };
        let mut mag = int_val
            .saturating_mul(pow10_i128(frac_len))
            .saturating_add(frac_val);
        if neg {
            mag = -mag;
        }
        let raw = Self {
            scaled: mag,
            scale: frac_len,
        };
        if let Some(sc) = target_scale {
            Ok(raw.rescale(sc, RoundingMode::BankersHalfEven))
        } else {
            Ok(raw)
        }
    }

    pub fn rescale(self, para_escala: u32, modo: RoundingMode) -> Self {
        if para_escala == self.scale {
            return self;
        }
        if para_escala > self.scale {
            let diff = para_escala - self.scale;
            return Self {
                scaled: self.scaled.saturating_mul(pow10_i128(diff)),
                scale: para_escala,
            };
        }
        let diff = self.scale - para_escala;
        let fator = pow10_i128(diff);
        let neg = self.scaled < 0;
        let abs = self.scaled.abs();
        let quoc = abs / fator;
        let resto = abs % fator;
        let mut arredondado = quoc;
        if modo != RoundingMode::Truncate && resto != 0 {
            let twice = resto.saturating_mul(2);
            if twice > fator {
                arredondado += 1;
            } else if twice == fator {
                match modo {
                    RoundingMode::BankersHalfEven => {
                        if quoc % 2 != 0 {
                            arredondado += 1;
                        }
                    }
                    RoundingMode::HalfUp => {
                        arredondado += 1;
                    }
                    RoundingMode::Truncate => {}
                }
            }
        }
        Self {
            scaled: if neg { -arredondado } else { arredondado },
            scale: para_escala,
        }
    }

    pub fn add(self, other: Self) -> Self {
        let sc = self.scale.max(other.scale);
        let a = self.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        let b = other.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        Self {
            scaled: a.saturating_add(b),
            scale: sc,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        let sc = self.scale.max(other.scale);
        let a = self.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        let b = other.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        Self {
            scaled: a.saturating_sub(b),
            scale: sc,
        }
    }

    pub fn mul(self, other: Self) -> Self {
        let sc_alvo = self.scale.max(other.scale);
        let prod_exato = self.scaled.saturating_mul(other.scaled);
        let sc_exata = self.scale + other.scale;
        Self {
            scaled: prod_exato,
            scale: sc_exata,
        }
        .rescale(sc_alvo, RoundingMode::BankersHalfEven)
    }

    pub fn div(self, other: Self) -> Result<Self, String> {
        if other.scaled == 0 {
            return Err("[Erro Decimal] Divisão por zero.".into());
        }
        let sc = self.scale.max(other.scale);
        let a = self.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        let b = other.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        let neg_res = (a < 0) ^ (b < 0);
        let num = a.abs().saturating_mul(pow10_i128(sc));
        let den = b.abs();
        let quoc = num / den;
        let resto = num % den;
        let mut final_mag = quoc;
        if resto != 0 {
            let twice = resto.saturating_mul(2);
            if twice > den || (twice == den && quoc % 2 != 0) {
                final_mag += 1;
            }
        }
        Ok(Self {
            scaled: if neg_res { -final_mag } else { final_mag },
            scale: sc,
        })
    }

    pub fn neg(self) -> Self {
        Self {
            scaled: -self.scaled,
            scale: self.scale,
        }
    }

    pub fn abs(self) -> Self {
        Self {
            scaled: self.scaled.abs(),
            scale: self.scale,
        }
    }

    pub fn cmp_math(self, other: Self) -> Ordering {
        let sc = self.scale.max(other.scale);
        let a = self.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        let b = other.rescale(sc, RoundingMode::BankersHalfEven).scaled;
        a.cmp(&b)
    }

    pub fn format_str(self) -> String {
        let div = pow10_i128(self.scale);
        let neg = self.scaled < 0;
        let abs = self.scaled.abs();
        let int_part = abs / div;
        let sign = if neg && abs != 0 { "-" } else { "" };
        if self.scale == 0 {
            return format!("{}{}", sign, int_part);
        }
        let frac_part = abs % div;
        let mut frac_str = format!("{}", frac_part);
        while frac_str.len() < self.scale as usize {
            frac_str.insert(0, '0');
        }
        format!("{}{}.{}", sign, int_part, frac_str)
    }
}

impl PartialEq for DecimalFixo {
    fn eq(&self, other: &Self) -> bool {
        self.cmp_math(*other) == Ordering::Equal
    }
}

impl Eq for DecimalFixo {}

impl PartialOrd for DecimalFixo {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp_math(*other))
    }
}

impl Ord for DecimalFixo {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_math(*other)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monetario {
    pub valor: DecimalFixo,
    pub moeda: String,
}

impl Monetario {
    pub fn new(valor: DecimalFixo, moeda: &str) -> Self {
        Self {
            valor: valor.rescale(2, RoundingMode::BankersHalfEven),
            moeda: moeda.to_string(),
        }
    }

    pub fn format_str(&self) -> String {
        if self.moeda.eq_ignore_ascii_case("BRL") {
            format!("R$ {}", self.valor.format_str())
        } else {
            format!("{} {}", self.moeda, self.valor.format_str())
        }
    }
}
