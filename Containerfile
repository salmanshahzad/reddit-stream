FROM docker.io/rust:1.92.0-alpine AS chef
WORKDIR /usr/src/app
RUN apk add build-base
RUN cargo install cargo-chef

FROM chef AS planner
WORKDIR /usr/src/app
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
WORKDIR /usr/src/app
COPY --from=planner /usr/src/app/recipe.json recipe.json
RUN cargo chef cook --recipe-path recipe.json --release
COPY . .
RUN cargo build --release

FROM scratch
WORKDIR /usr/src/app
COPY --from=builder /etc/ssl /etc/ssl
COPY --from=builder /usr/src/app/target/release/reddit-stream reddit-stream
CMD ["./reddit-stream"]
