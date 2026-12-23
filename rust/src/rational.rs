// Exact rational numbers on i128.
use std::cmp::Ordering;

pub type I = i128;

pub fn gcd(mut a: I, mut b: I) -> I {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

pub fn pow10(n: u32) -> I {
    let mut r: I = 1;
    for _ in 0..n {
        r = r.saturating_mul(10);
    }
    r
}

#[derive(Clone, Copy, Debug)]
pub struct Q {
    pub n: I,
    pub d: I,
}

impl Q {
    pub fn new(n: I, d: I) -> Q {
        let (mut n, mut d) = (n, d);
        if d < 0 {
            n = -n;
            d = -d;
        }
        let g = gcd(n, d);
        if g > 1 {
            n /= g;
            d /= g;
        }
        Q { n, d }
    }
    pub fn int(n: I) -> Q {
        Q { n, d: 1 }
    }
    pub fn zero() -> Q {
        Q { n: 0, d: 1 }
    }
    pub fn is_zero(&self) -> bool {
        self.n == 0
    }
    pub fn sign(&self) -> i32 {
        if self.n > 0 {
            1
        } else if self.n < 0 {
            -1
        } else {
            0
        }
    }
    pub fn neg(&self) -> Q {
        Q { n: -self.n, d: self.d }
    }
    pub fn abs(&self) -> Q {
        Q { n: self.n.abs(), d: self.d }
    }
    pub fn add(&self, o: &Q) -> Q {
        if self.d == o.d {
            return Q::new(self.n + o.n, self.d);
        }
        let g = gcd(self.d, o.d);
        let l = self.d / g;
        Q::new(self.n * (o.d / g) + o.n * l, self.d * (o.d / g))
    }
    pub fn sub(&self, o: &Q) -> Q {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &Q) -> Q {
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        Q::new((self.n / g1) * (o.n / g2), (self.d / g2) * (o.d / g1))
    }
    pub fn div(&self, o: &Q) -> Q {
        self.mul(&Q::new(o.d, o.n))
    }
    pub fn inv(&self) -> Q {
        Q::new(self.d, self.n)
    }
    pub fn cmp(&self, o: &Q) -> Ordering {
        (self.n * o.d).cmp(&(o.n * self.d))
    }
    pub fn eq(&self, o: &Q) -> bool {
        self.n == o.n && self.d == o.d
    }
    pub fn floor(&self) -> I {
        self.n.div_euclid(self.d)
    }
    pub fn ceil(&self) -> I {
        -((-self.n).div_euclid(self.d))
    }
    pub fn trunc(&self) -> I {
        self.n / self.d
    }
    /// Round half away from zero to `places` decimals.
    pub fn roundto(&self, places: i32) -> Q {
        if places >= 0 {
            let s = pow10(places as u32);
            let num = self.n * s;
            let whole = num / self.d;
            let rem = (num % self.d).abs() * 2;
            let mut w = whole;
            if rem >= self.d {
                if self.n >= 0 {
                    w += 1
                } else {
                    w -= 1
                }
            }
            Q::new(w, s)
        } else {
            let s = pow10((-places) as u32);
            let den = self.d * s;
            let whole = self.n / den;
            let rem = (self.n % den).abs() * 2;
            let mut w = whole;
            if rem >= den {
                if self.n >= 0 {
                    w += 1
                } else {
                    w -= 1
                }
            }
            Q::new(w * s, 1)
        }
    }
    pub fn truncate_to(&self, places: i32) -> Q {
        if places >= 0 {
            let s = pow10(places as u32);
            Q::new((self.n * s) / self.d, s)
        } else {
            let s = pow10((-places) as u32);
            Q::new((self.n / (self.d * s)) * s, 1)
        }
    }
    /// Format with fixed decimals (value rounded to nearest, ties to even when exactly
    /// representable in binary, otherwise away from zero).
    pub fn to_fixed(&self, prec: u32) -> String {
        let s = pow10(prec);
        let num = self.n.abs() * s;
        let mut whole = num / self.d;
        let rem2 = (num % self.d) * 2;
        if rem2 > self.d {
            whole += 1;
        } else if rem2 == self.d {
            let dd = self.d;
            let pow2 = dd & (dd - 1) == 0;
            if pow2 {
                if whole % 2 == 1 {
                    whole += 1;
                }
            } else if float_rounds_up(self.n.abs(), dd) {
                whole += 1;
            }
        }
        let neg = self.n < 0 && whole != 0 || (self.n < 0 && whole == 0);
        let mut digits = whole.to_string();
        if prec > 0 {
            while digits.len() <= prec as usize {
                digits.insert(0, '0');
            }
            let p = digits.len() - prec as usize;
            digits.insert(p, '.');
        }
        if neg {
            digits.insert(0, '-');
        }
        digits
    }
    pub fn to_f64(&self) -> f64 {
        self.n as f64 / self.d as f64
    }
}

/// Whether the binary float nearest to n/d (with the precision the original uses for
/// formatting) lies above the exact value.
fn float_rounds_up(n: i128, d: i128) -> bool {
    let bits = |v: i128| 128 - (v as u128).leading_zeros() as i64;
    let p = bits(n) + bits(d) + 2 * 6 * 64;
    let n = n as u128;
    let d = d as u128;
    let q = n / d;
    let mut r = n % d;
    let mut have: i64 = if q > 0 { 128 - q.leading_zeros() as i64 } else { 0 };
    while have < p {
        r *= 2;
        let bit = if r >= d { r -= d; 1 } else { 0 };
        if have > 0 || bit == 1 {
            have += 1;
        }
    }
    r * 2 > d
}
