use async_trait::async_trait;

use crate::errors::AppResult;
use crate::models::{DataSource, RawLog};

/// 链上数据源抽象。
///
/// 这是整个 R0 骨架最重要的一层：Mock 与 Live 都实现同一个 trait，
/// 上层（监听服务、命令层、UI）完全不关心数据从哪来。
/// 好处有三个：
/// 1. 断网/无账号时项目依然可运行、可演示、可测试；
/// 2. 真实接入时只改一个实现，不会牵连业务逻辑；
/// 3. 测试里可以塞入"会断线""会重复"的假实现，去验证补偿和幂等。
#[async_trait]
pub trait ChainSource: Send + Sync {
    fn kind(&self) -> DataSource;

    /// 读取节点报告的 chain_id，用于校验 RPC 是否指到预期的网络。
    async fn chain_id(&self) -> AppResult<u64>;

    /// 最新区块高度，是监听循环的驱动信号。
    async fn latest_block(&self) -> AppResult<u64>;

    /// 按区块范围读取某个地址产生的日志（`eth_getLogs` 语义）。
    async fn fetch_logs(
        &self,
        from_block: u64,
        to_block: u64,
        address: &str,
    ) -> AppResult<Vec<RawLog>>;
}
