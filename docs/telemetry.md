# OpenTelemetry 統合ドキュメント

このドキュメントでは、プロジェクトにおけるOpenTelemetryの統合実装について説明します。

## 依存関係の役割

### Tracing関連パッケージ (`Cargo.toml#L13-18`)

#### 基本トレーシング
```toml
tracing = "0.1"                                              # 基本トレーシング機能
tracing-subscriber = { version = "0.3", features = ["fmt", "env-filter"] } # ログ出力とフィルタ
```

- **`tracing`**: 構造化ログとスパンベースのトレーシングのコア機能
  - `#[tracing::instrument]` マクロでメソッドの自動トレース
  - `tracing::info!()` 等の構造化ログ出力
- **`tracing-subscriber`**: トレースデータの収集と出力先の制御
  - `fmt`: 人間が読みやすいフォーマットでの出力
  - `env-filter`: 環境変数によるログレベル制御

#### OpenTelemetry統合
```toml
tracing-opentelemetry = "0.29"                              # tracing と OpenTelemetry の橋渡し
opentelemetry = "0.28"                                      # OpenTelemetry仕様の実装
opentelemetry-otlp = { version = "0.28", features = ["grpc-tonic"] } # OTLP プロトコル実装
opentelemetry_sdk = "0.28"                                  # OpenTelemetry SDK
```

- **`tracing-opentelemetry`**: `tracing` クレートとOpenTelemetryの統合
  - `tracing` のスパンをOpenTelemetryトレースに変換
- **`opentelemetry`**: OpenTelemetry仕様のRust実装
  - トレース、メトリクス、ログの共通インターフェース
- **`opentelemetry-otlp`**: OTLP (OpenTelemetry Protocol) 実装
  - `grpc-tonic`: gRPCを使ったデータ送信
  - OTEL Collectorへのデータエクスポート
- **`opentelemetry_sdk`**: OpenTelemetry SDK実装
  - トレーサープロバイダー、リソース管理、バッチ処理

## テレメトリ初期化処理 (`src/main.rs#L45-79`)

### 処理フロー概要

```rust
async fn init_telemetry() -> Result<(), Error>
```

この関数は以下のステップでテレメトリパイプラインを初期化します：

### 1. OTLP エンドポイント設定 (#L46-47)
```rust
let otlp_endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
    .unwrap_or_else(|_| "http://localhost:4317".to_string());
```
- OTEL Collectorへの送信先URLを環境変数から取得
- デフォルト: `http://localhost:4317` (OTLP gRPCポート)

### 2. OTLP エクスポーター作成 (#L49-52)
```rust
let otlp_exporter = opentelemetry_otlp::SpanExporter::builder()
    .with_tonic()
    .with_endpoint(otlp_endpoint)
    .build()?;
```
- **目的**: トレースデータをOTLP形式でOTEL Collectorに送信
- **`with_tonic()`**: gRPCクライアント（tonic）を使用
- **`with_endpoint()`**: 送信先エンドポイントを指定

### 3. トレーサープロバイダー構築 (#L54-61)
```rust
let tracer_provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
    .with_batch_exporter(otlp_exporter)
    .with_resource(
        Resource::builder()
            .with_service_name("rust-grpc-example")
            .build(),
    )
    .build();
```
- **`with_batch_exporter()`**: バッチ処理でパフォーマンス向上
- **`with_resource()`**: サービス識別情報を付与
  - Jaeger UIで `rust-grpc-example` として表示される

### 4. トレーサー取得 (#L63)
```rust
let tracer = tracer_provider.tracer("rust-grpc-example");
```
- アプリケーション固有のトレーサーインスタンスを作成

### 5. 統合レイヤー構築 (#L65-77)
```rust
tracing_subscriber::registry()
    .with(tracing_subscriber::fmt::layer().with_target(false).compact())
    .with(tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")))
    .with(tracing_opentelemetry::layer().with_tracer(tracer))
    .init();
```

#### レイヤー構成:
1. **`fmt::layer()`**: コンソール出力用フォーマッター
   - `with_target(false)`: ターゲット名を非表示
   - `compact()`: コンパクトな出力形式
2. **`EnvFilter`**: ログレベルフィルタ
   - `RUST_LOG` 環境変数でレベル制御
   - デフォルト: `info` レベル
3. **`tracing_opentelemetry::layer()`**: OpenTelemetry統合
   - `tracing` スパンをOpenTelemetryトレースに変換

## データフロー

```mermaid
graph LR
    A[Rust App] -->|tracing spans| B[tracing-opentelemetry]
    B -->|OTLP| C[OTEL Collector]
    C -->|OTLP| D[Jaeger]
    D --> E[Jaeger UI]
```

1. **Rust App**: `#[tracing::instrument]` でスパン生成
2. **tracing-opentelemetry**: スパンをOTLP形式に変換
3. **OTEL Collector**: データ中継・加工
4. **Jaeger**: トレース保存・表示

## 実際の使用例

### メソッドトレース
```rust
#[tracing::instrument(skip(self))]
async fn say_hello(&self, request: Request<SayHelloRequest>) -> Result<...> {
    tracing::info!(user_name = %name, db_version = %db_version, "Processing request");
    // ...
}
```

- `#[tracing::instrument]`: メソッド全体を自動トレース
- `skip(self)`: `self` パラメータをトレースから除外
- 構造化ログで追加コンテキスト情報を記録

### 環境変数設定
```bash
# .env ファイル
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317
RUST_LOG=info
```

## トラブルシューティング

### よくある問題
1. **OTEL Collectorに接続できない**
   - `docker compose up -d otel-collector` でサービス起動確認
   - `OTEL_EXPORTER_OTLP_ENDPOINT` の値を確認

2. **Jaeger UIにトレースが表示されない**
   - OTEL Collector設定の確認（`otel-collector-config.yaml`）
   - Jaegerサービスの起動確認

3. **パフォーマンスへの影響**
   - バッチエクスポートにより影響を最小化
   - `RUST_LOG=error` でログ量を削減可能