# Build stage for tf2-query Rust application
FROM rust:slim-bookworm AS builder

# Install build dependencies and update Rust to required version
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/* \
    && rustup update 1.91.1 \
    && rustup default 1.91.1

WORKDIR /app

# Copy cargo files first to cache dependencies
COPY Cargo.toml Cargo.lock ./

# Create dummy src to cache dependencies
RUN mkdir src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Copy actual source code
COPY src ./src

# Touch main.rs to ensure rebuild with actual code
RUN touch src/main.rs

# Build the actual application
RUN cargo build --release

# Runtime stage - minimal image
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies (SSL certificates for HTTPS)
RUN apt-get update && apt-get install -y \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user for security
RUN useradd -r -s /bin/false tf2query

WORKDIR /app

# Copy the binary from builder
COPY --from=builder /app/target/release/tf2-query /app/tf2-query

# Set ownership
RUN chown -R tf2query:tf2query /app

USER tf2query

# Set default environment variable
ENV RUST_LOG=tf2_query=info

ENTRYPOINT ["/app/tf2-query"]
CMD ["--valve", "--quiet"]
