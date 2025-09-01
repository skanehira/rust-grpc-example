use sqlx::PgPool;
use std::net::SocketAddr;
use tonic::{Request, Response, Status, transport::Server};
use tonic_reflection::server::Builder;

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

        tracing::info!("Database version: {}", db_version);
        tracing::info!("Received request for: {}", name);

        let message = format!("Hello, {name}! Connected to: {db_version}");
        let response = SayHelloResponse { message };
        Ok(Response::new(response))
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Load environment variables from .env file
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()))
        .with_target(false)
        .compact()
        .init();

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
