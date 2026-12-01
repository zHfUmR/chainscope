use serde::{Deserialize, Serialize};

use crate::errors::{AppError, AppResult};

/// 监控地址。对应表 `watched_addresses`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WatchedAddress {
    pub id: i64,
    pub chain_id: u64,
    /// 已归一化：小写 + `0x` 前缀，便于做唯一约束比较。
    pub address: String,
    pub label: String,
    pub enabled: bool,
    pub created_at: i64,
}

/// 校验并归一化 EVM 地址。
///
/// R0 的边界（写进文档，避免以后误以为支持）：
/// - 只接受 `0x` + 40 位十六进制，不接受 ENS（`vitalik.eth`）和合约别名；
/// - 不强制 EIP-55 大小写校验和（大小写混写会被接受并统一转小写）；
/// - 拒绝零地址，因为监控它没有业务意义，且通常是"用户填错"的信号。
pub fn normalize_address(input: &str) -> AppResult<String> {
    let trimmed = input.trim();
    let body = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .ok_or_else(|| AppError::InvalidAddress("地址必须以 0x 开头".to_string()))?;

    if body.len() != 40 {
        return Err(AppError::InvalidAddress(format!(
            "地址应为 42 个字符（0x + 40 位十六进制），当前 {} 个",
            trimmed.len()
        )));
    }
    if !body.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::InvalidAddress(
            "地址包含非十六进制字符".to_string(),
        ));
    }

    let normalized = format!("0x{}", body.to_ascii_lowercase());
    if normalized == "0x0000000000000000000000000000000000000000" {
        return Err(AppError::InvalidAddress(
            "零地址不能作为监控目标".to_string(),
        ));
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_and_lowercases_valid_address() {
        let got = normalize_address("  0xA0b86991c6218B36c1d19D4a2e9Eb0cE3606eB48  ").unwrap();
        assert_eq!(got, "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48");
    }

    #[test]
    fn rejects_missing_prefix() {
        let err = normalize_address("a0b86991c6218b36c1d19d4a2e9eb0ce3606eb48").unwrap_err();
        assert!(matches!(err, AppError::InvalidAddress(_)));
    }

    #[test]
    fn rejects_wrong_length() {
        assert!(normalize_address("0x1234").is_err());
        assert!(normalize_address("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb4800").is_err());
    }

    #[test]
    fn rejects_non_hex() {
        assert!(normalize_address("0xzzb86991c6218b36c1d19d4a2e9eb0ce3606eb48").is_err());
    }

    #[test]
    fn rejects_zero_address() {
        assert!(normalize_address("0x0000000000000000000000000000000000000000").is_err());
    }

    #[test]
    fn empty_input_is_invalid() {
        assert!(normalize_address("   ").is_err());
        assert!(normalize_address("0x").is_err());
    }
}
