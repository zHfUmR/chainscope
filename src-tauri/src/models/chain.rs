use serde::{Deserialize, Serialize};

/// 预置链配置。R0 只是常量表，R1 落库后会变成 `chains` 表。
///
/// 注意：这里只放**无需 API Key 的公共 RPC**，方便零账号验证；
/// 生产环境应允许用户自己填节点，并把 token 放进系统钥匙串而不是配置文件。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChainPreset {
    pub chain_id: u64,
    pub name: String,
    pub native_symbol: String,
    pub rpc_http: String,
    pub explorer: String,
    pub is_testnet: bool,
}

pub fn chain_presets() -> Vec<ChainPreset> {
    vec![
        ChainPreset {
            chain_id: 1,
            name: "Ethereum Mainnet".to_string(),
            native_symbol: "ETH".to_string(),
            rpc_http: "https://ethereum-rpc.publicnode.com".to_string(),
            explorer: "https://etherscan.io".to_string(),
            is_testnet: false,
        },
        ChainPreset {
            chain_id: 11_155_111,
            name: "Sepolia Testnet".to_string(),
            native_symbol: "ETH".to_string(),
            rpc_http: "https://ethereum-sepolia-rpc.publicnode.com".to_string(),
            explorer: "https://sepolia.etherscan.io".to_string(),
            is_testnet: true,
        },
        ChainPreset {
            chain_id: 8453,
            name: "Base Mainnet".to_string(),
            native_symbol: "ETH".to_string(),
            rpc_http: "https://base-rpc.publicnode.com".to_string(),
            explorer: "https://basescan.org".to_string(),
            is_testnet: false,
        },
    ]
}

pub fn find_preset(chain_id: u64) -> Option<ChainPreset> {
    chain_presets().into_iter().find(|c| c.chain_id == chain_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_unique_and_addressable() {
        let presets = chain_presets();
        assert!(presets.iter().all(|p| find_preset(p.chain_id).is_some()));
        for (i, a) in presets.iter().enumerate() {
            for b in presets.iter().skip(i + 1) {
                assert_ne!(a.chain_id, b.chain_id);
            }
        }
    }

    #[test]
    fn preset_rpc_has_no_embedded_secret() {
        for preset in chain_presets() {
            assert!(preset.rpc_http.starts_with("https://"));
            assert!(!preset.rpc_http.contains("apikey"));
            assert!(!preset.rpc_http.contains("token="));
        }
    }
}
