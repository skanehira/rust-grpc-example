# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a Rust gRPC example project using Tonic and Protocol Buffers. The project demonstrates a simple greeter service with:

- **Server Implementation**: `src/main.rs` contains the gRPC server with a `GreeterService` 
- **Protocol Definition**: `proto/hello/hello.proto` defines the service interface
- **Code Generation**: Uses buf CLI for generating Rust code from protobuf definitions

## Development Commands

### Prerequisites
- Install buf CLI: `brew install bufbuild/buf/buf` (macOS) or see [buf.build](https://buf.build) for other platforms

### Code Generation
```bash
# Generate Rust code from protobuf definitions (required before building)
buf generate proto/hello

# Lint protobuf definitions
buf lint proto/hello
```

### Building and Running
```bash
# Build the project
cargo build

# Run the gRPC server (listens on 0.0.0.0:50051)
cargo run

# Run with debug logging
RUST_LOG=debug cargo run
```

### Testing
```bash
# Run tests
cargo test

# Test the running server with grpcurl (if installed)
grpcurl -plaintext -d '{"name": "World"}' localhost:50051 hello.GreeterService/SayHello
```

## Project Structure

The project follows a standard Rust gRPC layout:

- `proto/hello/hello.proto` - Protocol buffer definition for the GreeterService
- `proto/buf.gen.yaml` - Buf configuration for code generation (outputs to `../hello/src/_gen`)
- `src/main.rs` - Main server implementation with service logic
- `src/pb/` - Generated protobuf code (created by buf generate, referenced as `mod pb`)

## Architecture Notes

- Uses Tonic 0.12 for gRPC implementation with transport features
- Includes gzip compression support for requests/responses
- Structured logging with tracing and tracing-subscriber
- Async runtime provided by Tokio with multi-thread support

## Important Development Notes

- **Code Generation Required**: The `mod pb;` import in main.rs depends on generated code from `buf generate proto/hello`
- **Proto Changes**: After modifying `.proto` files, run `buf generate proto/hello` before building
- **Server Port**: Default server runs on port 50051, configurable in main.rs:29