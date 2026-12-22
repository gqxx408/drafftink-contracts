# drafftink-contracts

drafftink 产品线的跨产品契约 crate：稳定 DTO、事件信封、能力卡券声明与错误码。

## 硬性约束

- 零 I/O：不连库、不读写文件、不发网络请求、不取系统时间；
- 零 FFI / 零运行时：不依赖 tokio、tauri、uniffi、axum、sqlx、rusqlite；
- 不做密码学验签/加密：只描述声明结构，并提供**纯 DTO 校验 helper**（不取系统时间、不碰密钥）；JWT 签名/验签由 `drafftink-id` 与各产品实现；
- 事件正文只放 ID、哈希、版本号与时间，不放成绩、评语、公式全文、姓名、文件路径或凭据。

依赖只有 `serde`、`thiserror`、`chrono`（`default-features = false`，无 `clock` / 时区库），以及 `latex_norm` 模块所需的 `regex` / `once_cell`（纯字符串处理，无 IO/网络）。

## 提供的内容

| 模块 | 内容 |
|---|---|
| `identity` | `Actor`、`ActorRole`、`Scope`、`AccessClaims`（含 `validate_at`）、`CapabilityClaims`（含 `validate_at`）、`Capability`；数据域默认拒绝，时间由调用方注入 |
| `assets` | `FileRef`（网盘引用）、`LinkCard`（白板 / 试卷 / 文件卡）、`FormulaAsset`（人工校对后的公式） |
| `capture` | `CaptureRef`、`CaptureSource`、`safe_file_name`、handoff 版本/格式码/大小上限；展台拍照跨应用交接的 wire 契约 |
| `events` | `EventEnvelope`、`EventPayload`、`EventKind`、`SCHEMA_VERSION = 1`，含 topic 映射与校验 |
| `error` | `ContractError`、`ErrorPayload`、`ContractResult`，稳定码 `E_CONTRACT_*` |
| `latex_norm` | `norm_latex` / `strip_outer_braces`，PP-FormulaNet-S 配套 LaTeX 归一化的唯一 Rust 实现 |
| `answer_judge` | `judge_answer` / `AnswerVerdict` / `GradeSource`，数值、LaTeX、文本答案归一与客观判分 |

Wire 约定：结构体字段 `camelCase`，枚举值 `snake_case`，事件 topic 为 `domain.action`（如 `paper.published`）。

## 接入方式

五个产品各自是独立 workspace。在需要引用契约的 crate 的 `Cargo.toml` 中加入 path 依赖（按实际目录层级调整相对路径）：

```toml
[dependencies]
drafftink-contracts = { path = "../../../drafftink-contracts" }
```

建议接入点：

- `homework-ports` / `im-ports` / `mistaka-core` 等 ports 层直接依赖本 crate，内核只依赖 ports；
- axum 服务端在 API 层把 `EventEnvelope` 发布到事件总线，在 outbox 中按 `event_id` 幂等重放；
- 客户端把 `LinkCard` / `FileRef` 作为 IM 消息 payload 与 Tauri command 参数，不新增旁路通道。

> 加入 path 依赖后各产品 `Cargo.lock` 会更新，属于预期变更。

### 展台拍照交接（capture）

`capture` 模块定义 drafftink-camera → drafftink-notes 的交接 wire 格式：

- 共享目录：Windows `%LOCALAPPDATA%/drafftink-handoff`，Linux `~/.local/share/drafftink-handoff`；
- 文件：`<ticket>.jpg`（图片）+ `<ticket>.json`（`CaptureRef`），消费后写 `<ticket>.done`；
- 深链：`drafftink://notes/import?ticket=<uuid>`，只传 ticket，不传字节与路径；drn 桌面壳注册 `tauri-plugin-deep-link` + `single-instance`（deep-link feature），并在 `tauri.conf.json` 声明 `drafftink` scheme。注意协议注册只在打包安装后生效，`tauri dev` 开发态请用共享目录扫描兜底；
- 校验：版本、简单文件名（拒绝 `..` 与分隔符）、大小上限 8 MiB、SHA-256、MIME；
- camera 是 GPL-3.0、drn 是独立仓库，两者均**直接链接本 crate**（Apache-2.0 与 GPL-3.0 单向兼容），共用同一份 `CaptureRef` 字段定义；本模块是唯一口径真源。早期因本 crate 为 AGPL-3.0-only 而手写等价结构，已随许可证变更统一。

## 版本策略

- crate 语义版本：`0.1.0`。新增可选字段为 minor，破坏性变更为 major；
- `SCHEMA_VERSION` 独立于 crate 版本：改事件字段类型、删字段、改 serde tag 必须提升它，并保留旧版解析路径；
- `ContractError` 的变体与 `code()` 字符串**只增不改**，调用方按码分支且必须带 default 分支；
- `EventPayload`、`LinkCard`、`Capability`、`ActorRole` 均为 `#[non_exhaustive]`，外部 match 必须有通配臂。

## 验证命令

全部使用 release（项目规范）：

```bash
cargo fmt --manifest-path drafftink-contracts/Cargo.toml
cargo clippy --manifest-path drafftink-contracts/Cargo.toml --release --all-targets -- -D warnings
cargo test --manifest-path drafftink-contracts/Cargo.toml --release
cargo build --manifest-path drafftink-contracts/Cargo.toml --release
```

新增的稳定码：`E_CONTRACT_EXPIRED`、`E_CONTRACT_AUDIENCE_MISMATCH`、`E_CONTRACT_ISSUER_MISMATCH`。

当前状态：12 个单元测试全部通过，clippy 与 build 在 release 下无警告。

## 不做什么

- 不做身份签发与密码学验签（但提供 `validate_at` 这类纯口径校验 helper）；
- 不做事件总线、outbox 或对象存储客户端；
- 不做业务判定（预警、复习间隔、组卷算法等仍留在各产品内核）；
- 不做数据库迁移或表结构定义。
