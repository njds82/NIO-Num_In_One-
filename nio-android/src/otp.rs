use rand::RngCore;

const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Section 6.3 — OTP توليد
/// يستخدم array مباشرة بدلاً من chars().nth() التي هي O(n)
pub fn generate_otp() -> String {
    let mut rng = rand::thread_rng();
    (0..5)
        .map(|_| {
            let idx = (rng.next_u32() as usize) % CHARSET.len();
            CHARSET[idx] as char
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn otp_length() {
        assert_eq!(generate_otp().len(), 5);
    }

    #[test]
    fn otp_charset() {
        let allowed: HashSet<char> = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".chars().collect();
        for _ in 0..100 {
            for c in generate_otp().chars() {
                assert!(allowed.contains(&c), "Invalid char: {}", c);
            }
        }
    }

    #[test]
    fn otp_randomness() {
        // احتمال تكرار نفس الـ OTP مرتين متتاليتين = (1/32)^5 ≈ 3×10⁻⁸
        let a = generate_otp();
        let b = generate_otp();
        assert_ne!(a, b, "OTP should not repeat (extremely unlikely)");
    }
}
