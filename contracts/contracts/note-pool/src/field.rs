use soroban_sdk::{Bytes, Env, U256 as SdkU256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct U256(pub [u64; 4]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct U512(pub [u64; 8]);

const MODULUS: U256 = U256([
    0x43e1f593f0000001,
    0x2833e84879b97091,
    0xb85045b68181585d,
    0x30644e72e131a029,
]);

fn add_carry(a: u64, b: u64, carry: u64) -> (u64, u64) {
    let sum = (a as u128) + (b as u128) + (carry as u128);
    ((sum & 0xFFFF_FFFF_FFFF_FFFF) as u64, (sum >> 64) as u64)
}

fn sub_borrow(a: u64, b: u64, borrow: u64) -> (u64, u64) {
    let diff = (a as i128) - (b as i128) - (borrow as i128);
    if diff < 0 {
        ((diff + 18446744073709551616i128) as u64, 1)
    } else {
        (diff as u64, 0)
    }
}

impl U256 {
    pub fn add(&self, other: &Self) -> (Self, u64) {
        let mut res = [0u64; 4];
        let mut carry = 0u64;
        for i in 0..4 {
            let (sum, next_carry) = add_carry(self.0[i], other.0[i], carry);
            res[i] = sum;
            carry = next_carry;
        }
        (U256(res), carry)
    }

    pub fn sub(&self, other: &Self) -> (Self, u64) {
        let mut res = [0u64; 4];
        let mut borrow = 0u64;
        for i in 0..4 {
            let (diff, next_borrow) = sub_borrow(self.0[i], other.0[i], borrow);
            res[i] = diff;
            borrow = next_borrow;
        }
        (U256(res), borrow)
    }

    pub fn mul(&self, other: &Self) -> U512 {
        let mut res = [0u64; 8];
        for i in 0..4 {
            let mut carry = 0u64;
            for j in 0..4 {
                let prod = (self.0[i] as u128) * (other.0[j] as u128) + (res[i + j] as u128) + (carry as u128);
                res[i + j] = (prod & 0xFFFF_FFFF_FFFF_FFFF) as u64;
                carry = (prod >> 64) as u64;
            }
            res[i + 4] = carry as u64;
        }
        U512(res)
    }

    pub fn ge(&self, other: &Self) -> bool {
        for i in (0..4).rev() {
            if self.0[i] > other.0[i] {
                return true;
            }
            if self.0[i] < other.0[i] {
                return false;
            }
        }
        true
    }

    pub fn add_mod(&self, other: &Self, m: &Self) -> Self {
        let (sum, carry) = self.add(other);
        if carry > 0 || sum.ge(m) {
            let (diff, _) = sum.sub(m);
            diff
        } else {
            sum
        }
    }
}

impl U512 {
    fn shl1(&self) -> Self {
        let mut res = [0u64; 8];
        let mut carry = 0u64;
        for i in 0..8 {
            let next_carry = self.0[i] >> 63;
            res[i] = (self.0[i] << 1) | carry;
            carry = next_carry;
        }
        U512(res)
    }

    fn shr1(&self) -> Self {
        let mut res = [0u64; 8];
        let mut carry = 0u64;
        for i in (0..8).rev() {
            let next_carry = self.0[i] << 63;
            res[i] = (self.0[i] >> 1) | carry;
            carry = next_carry;
        }
        U512(res)
    }

    fn ge(&self, other: &Self) -> bool {
        for i in (0..8).rev() {
            if self.0[i] > other.0[i] {
                return true;
            }
            if self.0[i] < other.0[i] {
                return false;
            }
        }
        true
    }

    fn sub(&self, other: &Self) -> Self {
        let mut res = [0u64; 8];
        let mut borrow = 0u64;
        for i in 0..8 {
            let (diff, next_borrow) = sub_borrow(self.0[i], other.0[i], borrow);
            res[i] = diff;
            borrow = next_borrow;
        }
        U512(res)
    }

    pub fn rem_euclid(&self, m: &U256) -> U256 {
        let mut temp = *self;
        let mut divisor = U512([
            m.0[0], m.0[1], m.0[2], m.0[3], 0, 0, 0, 0
        ]);
        
        let mut shift = 0;
        while shift < 256 {
            divisor = divisor.shl1();
            shift += 1;
        }
        
        for _ in 0..=shift {
            if temp.ge(&divisor) {
                temp = temp.sub(&divisor);
            }
            divisor = divisor.shr1();
        }
        
        U256([temp.0[0], temp.0[1], temp.0[2], temp.0[3]])
    }
}

pub fn from_sdk(env: &Env, val: &SdkU256) -> U256 {
    let mut bytes = [0u8; 32];
    val.to_be_bytes().copy_into_slice(&mut bytes);
    let mut digits = [0u64; 4];
    for i in 0..4 {
        let offset = 24 - 8 * i;
        digits[i] = u64::from_be_bytes([
            bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3],
            bytes[offset + 4], bytes[offset + 5], bytes[offset + 6], bytes[offset + 7]
        ]);
    }
    U256(digits)
}

pub fn to_sdk(env: &Env, val: &U256) -> SdkU256 {
    let mut bytes = [0u8; 32];
    for i in 0..4 {
        let offset = 24 - 8 * i;
        let be_bytes = val.0[i].to_be_bytes();
        bytes[offset..offset + 8].copy_from_slice(&be_bytes);
    }
    SdkU256::from_be_bytes(env, &Bytes::from_slice(env, &bytes))
}

pub fn modulus(env: &Env) -> SdkU256 {
    to_sdk(env, &MODULUS)
}

pub fn add(env: &Env, a: &SdkU256, b: &SdkU256) -> SdkU256 {
    let a_val = from_sdk(env, a);
    let b_val = from_sdk(env, b);
    let sum_val = a_val.add_mod(&b_val, &MODULUS);
    to_sdk(env, &sum_val)
}

pub fn mul(env: &Env, a: &SdkU256, b: &SdkU256) -> SdkU256 {
    let a_val = from_sdk(env, a);
    let b_val = from_sdk(env, b);
    let prod_val = a_val.mul(&b_val).rem_euclid(&MODULUS);
    to_sdk(env, &prod_val)
}

pub fn pow5(env: &Env, a: &SdkU256) -> SdkU256 {
    let a_val = from_sdk(env, a);
    let a2 = a_val.mul(&a_val).rem_euclid(&MODULUS);
    let a4 = a2.mul(&a2).rem_euclid(&MODULUS);
    let a5 = a4.mul(&a_val).rem_euclid(&MODULUS);
    to_sdk(env, &a5)
}

