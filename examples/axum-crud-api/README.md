# Rust Axum CRUD API + SQLxData

> This code is a modification of [FrancescoXX/axum-crud-api](https://github.com/FrancescoXX/axum-crud-api) adapted to use SQLx-Data.

A high-performance CRUD REST API built with **Rust**, **Axum**, **SQLx**, and **Postgres**.

## Architecture

The application consists of a Rust backend (Axum) communicating with a Postgres database, orchestrated via Docker Compose.

## 🚀 Tech Stack

- **Language:** Rust 🦀
- **Framework:** [Axum](https://github.com/tokio-rs/axum) (0.8)
- **Database:** PostgreSQL
- **ORM/Querying:** SQLx + SQLxData
- **Containerization:** Docker & Docker Compose
- **Rest Client:** VsCode Rest Client extension to run request.http


## 🛠️ Prerequisites

Before starting, ensure you have the following installed:
- [Docker Desktop](https://www.docker.com/products/docker-desktop/)
- [Rust & Cargo](https://www.rust-lang.org/tools/install) (optional if running fully in Docker)

## 🏁 Getting Started

From this example directory, prepare the database before compiling. SQLx checks the repository queries against its schema.

```sh
docker compose up -d --wait
export DATABASE_URL=postgres://user:password@localhost:5432/simple_api
docker compose exec -T db psql -v ON_ERROR_STOP=1 -U user -d simple_api < migrations/0001_users_table.sql
cargo run -p axumlive
```
