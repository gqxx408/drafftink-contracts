# drafftink-contracts 贡献指南

本 crate 是 drafftink 产品线的跨产品契约：稳定 DTO、事件信封、能力卡券声明与错误码。所有改动都要先保证「契约稳定、零 I/O、零 FFI」，再谈功能增强。

## 硬性约束

- **零 I/O**：不连库、不读写文件、不发网络请求、不取系统时间；需要时间时由调用方注入（如 `validate_at(now, ...)`）。
- **零 FFI / 零运行时**：不依赖 `tokio`、`tauri`、`uniffi`、`axum`、`sqlx`、`rusqlite`。依赖仅 `serde`、`thiserror`、`chrono`（`default-features = false`，无 `clock` / 时区库）以及 `regex` / `once_cell`（纯字符串处理）。
- **不做密码学**：不实现签名、验签、加密；JWT 签名/验签留给 `drafftink-id` 与各产品。契约只描述声明结构并提供纯 DTO 校验 helper。
- **事件正文脱敏**：`EventPayload` 只放 ID、哈希、版本号与时间；不得放成绩、评语、公式全文、姓名、文件路径或凭据。
- Wire 约定：结构体字段 `camelCase`，枚举值 `snake_case`，事件 topic 为 `domain.action`（如 `paper.published`）。
- 稳定类型：`ContractError` 的变体与 `code()` 字符串只增不改；调用方按 `code` 分支且必须带 default 分支。`EventPayload`、`LinkCard`、`Capability`、`ActorRole` 均为 `#[non_exhaustive]`，外部 match 必须有通配臂。
- 事件结构变更（字段类型变化、删字段、改 serde tag）必须提升 `SCHEMA_VERSION`，并保留旧版解析路径；crate 语义版本另按 `0.1.0` 起算。

## 复用契约，不重复定义 wire 结构

五个产品各自是独立 workspace。在需要引用契约的 crate 的 `Cargo.toml` 中加入 path 依赖（按实际目录层级调整相对路径）：

```toml
[dependencies]
drafftink-contracts = { path = "../../../drafftink-contracts" }
```

- 直接复用 `EventEnvelope`、`EventPayload`、`AccessClaims`、`CapabilityClaims`、`FileRef`、`LinkCard`、`FormulaAsset` 等 DTO，不在产品侧手写等价 wire 结构；也不得把契约字段复制到私有 struct 后再 serde 转发。
- ports 层（如 `homework-ports` / `im-ports`）依赖本 crate，内核只依赖 ports；API 层发布 `EventEnvelope`，outbox 按 `event_id` 幂等重放。
- 展台拍照交接的 camera 与 drn 直接依赖本 crate 的 `capture` 模块（本 crate 为 Apache-2.0，与 GPL-3.0 单向兼容），共用一份字段定义。早期因本 crate 曾是 AGPL-3.0-only 而手写等价结构，许可证变更后已统一，勿再复制字段到私有 struct。
- 加入 path 依赖后各产品 `Cargo.lock` 会更新，属于预期变更。

## 稳定错误码

所有对外错误使用 `E_CONTRACT_*` 稳定码，禁止改写既有码的语义：

- `ContractError` / `ErrorPayload` 的 `code()` 只增不改；
- 新增错误码时同步补测试与文档，例如 `E_CONTRACT_EXPIRED`、`E_CONTRACT_AUDIENCE_MISMATCH`、`E_CONTRACT_ISSUER_MISMATCH`；
- 调用方必须按 code 分支并保留 default 分支，不得依赖 human-readable message 做判断。

## LaTeX 归一化唯一事实来源

`latex_norm` 模块中的 `norm_latex` / `strip_outer_braces` 是 PP-FormulaNet-S 配套 LaTeX 归一化的唯一 Rust 实现，对应 Python `latex_norm.norm_latex` v3 稳定版。

- 产品侧需要归一化时调用 `drafftink_contracts::norm_latex` / `strip_outer_braces`，不要复制正则、替换表或另写一份实现；
- 调整规则必须同时更新 v3 对照测试；输出变化属于 wire 行为变化，按语义版本策略评估。

## ts-rs 用法

`ts-rs` 只在测试编译期启用，生产构建不生成 TS 声明，也不额外扩大运行时行为：

```rust
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
```

- 不要把 `derive(ts_rs::TS)` 写成无条件 derive；
- 所有跨端 DTO 都要导出：`Scope` / `ActorRole` / `Actor` / `AccessClaims` / `Capability` / `CapabilityClaims` / `FileRef` / `LinkCard` / `FormulaAsset` / `EventKind` / `EventPayload` / `EventEnvelope` / `ErrorPayload` / `CaptureSource` / `CaptureRef`；新增 DTO 时同步加 derive；
- `cargo test --release` 会把 TS 声明写到 `packages/drafftink-ui/src/types/`；提交前检查生成结果；
- `chrono-impl` feature 让 `DateTime<Utc>` 映射为 TS `string`（ISO 8601）；`i64/u64` 默认映射为 `bigint`——前端比较时间戳时注意转换，不要用 `number` 直接接；
- `EventPayload` / `LinkCard` 内部字段是 snake_case（tag enum 的历史 wire），外层 DTO 是 camelCase；这是既有约定，不要"顺手统一"；
- 修改 DTO 字段时应确认 TS 声明随之更新，避免 Rust 与前端类型漂移；
- `events.rs` 的 `GOLDEN_V1_FILE_UPLOADED` 是 v1 wire 黄金样本；改字段名/类型/tag 会让它失败，此时必须显式评估是否提升 `SCHEMA_VERSION` 并保留旧版解析路径。

## 验证命令

在 `drafftink-contracts/` 目录执行。`cargo fmt` 是格式化工具，没有 release profile；其余验证命令必须使用 release（项目规范）：

```bash
cargo fmt
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release
```

当前状态：12 个单元测试全部通过，clippy 与 build 在 release 下无警告。新增或修改契约时，请保持该状态。

## 不做什么

- 不做身份签发与密码学验签（但提供 `validate_at` 这类纯口径校验 helper）；
- 不做事件总线、outbox 或对象存储客户端；
- 不做业务判定（预警、复习间隔、组卷算法仍留在各产品内核）；
- 不做数据库迁移或表结构定义；
- 不在事件正文或错误信息中夹带凭据、密钥、姓名、文件路径与公式全文。
