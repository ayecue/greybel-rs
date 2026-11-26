# Built from the repository root, for the schema and the typedef/typecast crates its types are generated with:
# docker build -f apps/rs/greybel-editor-service/Dockerfile -t greybel-editor-service .
FROM rust:1.93-slim-bookworm AS build
WORKDIR /repository
COPY .cargo/config.toml .cargo/config.toml
COPY schemas schemas
COPY typedef/rs typedef/rs
COPY typecast/rs typecast/rs
COPY apps/rs/greybel-editor-service/Cargo.toml apps/rs/greybel-editor-service/Cargo.lock apps/rs/greybel-editor-service/
COPY apps/rs/greybel-editor-service/migrations apps/rs/greybel-editor-service/migrations
COPY apps/rs/greybel-editor-service/src apps/rs/greybel-editor-service/src
WORKDIR /repository/apps/rs/greybel-editor-service
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /repository/target/release/greybel-editor-service /usr/local/bin/greybel-editor-service
USER nobody
ENV PORT=8080
EXPOSE 8080
CMD ["greybel-editor-service"]
