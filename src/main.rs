use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::Resource;
use sqlx::PgPool;
use std::net::SocketAddr;
use tonic::{Request, Response, Status, transport::Server};
use tonic_reflection::server::Builder;
use tracing_subscriber::prelude::*;

type Error = Box<dyn std::error::Error + Send + Sync + 'static>;

use rust_grpc_example::hello::v1::{
    SayHelloRequest, SayHelloResponse,
    greeter_service_server::{GreeterService, GreeterServiceServer},
};

#[derive(Debug)]
pub struct MyGreeterService {
    db_pool: PgPool,
}

#[tonic::async_trait]
impl GreeterService for MyGreeterService {
    #[tracing::instrument(skip(self))]
    async fn say_hello(
        &self,
        request: Request<SayHelloRequest>,
    ) -> Result<Response<SayHelloResponse>, Status> {
        let name = request.into_inner().name;

        let row = sqlx::query!("SELECT version()")
            .fetch_one(&self.db_pool)
            .await
            .map_err(|e| Status::internal(format!("Database error: {e}")))?;
        let db_version = row.version.unwrap_or_default();

        tracing::info!(user_name = %name, db_version = %db_version, "Processing SayHello request");

        let message = format!("Hello, {name}! Connected to: {db_version}");
        let response = SayHelloResponse { message };
        Ok(Response::new(response))
    }
}

async fn init_telemetry() -> Result<(), Error> {
    let otlp_endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
        .unwrap_or_else(|_| "http://localhost:4317".to_string());

    let otlp_exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(otlp_endpoint)
        .build()?;

    let tracer_provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_batch_exporter(otlp_exporter)
        .with_resource(
            Resource::builder()
                .with_service_name("rust-grpc-example")
                .build(),
        )
        .build();

    let tracer = tracer_provider.tracer("rust-grpc-example");

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .compact(),
        )
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with(tracing_opentelemetry::layer().with_tracer(tracer))
        .init();

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Load environment variables from .env file
    dotenvy::dotenv().ok();

    // Initialize telemetry
    init_telemetry().await?;

    // Database connection
    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env file or environment variables");

    tracing::info!("Connecting to database: {}", database_url);
    let db_pool = PgPool::connect(&database_url).await?;

    // Test the connection
    let row = sqlx::query!("SELECT version()").fetch_one(&db_pool).await?;
    tracing::info!("Connected to database: {}", row.version.unwrap_or_default());

    let host = std::env::var("GRPC_SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("GRPC_SERVER_PORT").unwrap_or_else(|_| "50051".to_string());
    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    tracing::info!(%addr, "starting gRPC server");

    let greeter = MyGreeterService { db_pool };

    let reflection_service = Builder::configure()
        .register_encoded_file_descriptor_set(include_bytes!("hello_reflection.binpb"))
        .build_v1()?;

    Server::builder()
        .add_service(GreeterServiceServer::new(greeter))
        .add_service(reflection_service)
        .serve(addr)
        .await?;

    Ok(())
}
